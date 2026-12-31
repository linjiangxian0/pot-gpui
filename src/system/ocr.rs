use anyhow::{anyhow, Context};
use std::path::PathBuf;

use crate::config::config_dir_path;
use crate::system::region_selector::{select_screen_region, CaptureRegion};

/// Shows interactive region selection overlay (on Windows) and runs native OS OCR.
/// Returns `Ok(None)` when the user cancels selection with ESC or right-click.
pub fn select_and_ocr(lang: &str) -> anyhow::Result<Option<String>> {
    #[cfg(target_os = "windows")]
    {
        let Some(region) = select_screen_region() else {
            return Ok(None);
        };
        let text = capture_region_and_ocr(region, lang)?;
        Ok(Some(text))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let text = capture_fullscreen_and_ocr(lang)?;
        Ok(Some(text))
    }
}

/// Captures a specific physical screen rectangle and runs native OS OCR.
pub fn capture_region_and_ocr(region: CaptureRegion, lang: &str) -> anyhow::Result<String> {
    let cache_dir = config_dir_path().join("cache");
    std::fs::create_dir_all(&cache_dir)?;
    let img_path = cache_dir.join("ocr_capture.png");

    let screens = screenshots::Screen::all().context("获取屏幕列表失败")?;
    let center_x = region.x + (region.width as i32) / 2;
    let center_y = region.y + (region.height as i32) / 2;

    // Match the monitor containing the selection center using physical bounds
    let screen = screens
        .iter()
        .copied()
        .find(|s| {
            let sf = s.display_info.scale_factor.max(0.5);
            let px_x = (s.display_info.x as f32 * sf).round() as i32;
            let px_y = (s.display_info.y as f32 * sf).round() as i32;
            let px_w = (s.display_info.width as f32 * sf).round() as i32;
            let px_h = (s.display_info.height as f32 * sf).round() as i32;
            center_x >= px_x && center_x < px_x + px_w && center_y >= px_y && center_y < px_y + px_h
        })
        .or_else(|| screens.first().copied())
        .ok_or_else(|| anyhow!("未找到可用显示器"))?;

    let sf = screen.display_info.scale_factor.max(0.5);
    let logical_x = ((region.x as f32 / sf) - screen.display_info.x as f32).round() as i32;
    let logical_y = ((region.y as f32 / sf) - screen.display_info.y as f32).round() as i32;
    let logical_w = (region.width as f32 / sf).round().max(4.0) as u32;
    let logical_h = (region.height as f32 / sf).round().max(4.0) as u32;

    let image = screen
        .capture_area(logical_x, logical_y, logical_w, logical_h)
        .context("截取框选区域失败")?;
    let png = image
        .to_png(screenshots::Compression::Fast)
        .context("编码截图失败")?;
    std::fs::write(&img_path, png).context("保存截图失败")?;

    recognize_image_file(&img_path, lang)
}

/// Captures the primary screen and runs native OS OCR.
#[cfg(not(target_os = "windows"))]
pub fn capture_fullscreen_and_ocr(lang: &str) -> anyhow::Result<String> {
    let cache_dir = config_dir_path().join("cache");
    std::fs::create_dir_all(&cache_dir)?;
    let img_path = cache_dir.join("ocr_capture.png");

    let screens = screenshots::Screen::all().context("获取屏幕列表失败")?;
    let screen = screens
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("未找到可用显示器"))?;

    let image = screen.capture().context("截屏失败")?;
    let png = image
        .to_png(screenshots::Compression::Fast)
        .context("编码截图失败")?;
    std::fs::write(&img_path, png).context("保存截图失败")?;

    recognize_image_file(&img_path, lang)
}

#[cfg(target_os = "windows")]
pub fn recognize_image_file(img_path: &PathBuf, lang: &str) -> anyhow::Result<String> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};

    let normalized = img_path.to_string_lossy().replace("\\\\?\\", "");
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(normalized))?.get()?;
    let stream = file.OpenAsync(FileAccessMode::Read)?.get()?;
    let decoder = BitmapDecoder::CreateWithIdAsync(BitmapDecoder::PngDecoderId()?, &stream)?.get()?;
    let bitmap = decoder.GetSoftwareBitmapAsync()?.get()?;

    let engine = match lang {
        "auto" | "" => OcrEngine::TryCreateFromUserProfileLanguages(),
        code => {
            let win_lang = match code {
                "zh_cn" => "zh-Hans-CN",
                "zh_tw" => "zh-Hant-TW",
                "en" => "en-US",
                "ja" => "ja",
                "ko" => "ko",
                other => other,
            };
            let language = Language::CreateLanguage(&HSTRING::from(win_lang))?;
            OcrEngine::TryCreateFromLanguage(&language)
        }
    }
    .map_err(|e| anyhow!("Windows OCR 初始化失败（请确认已安装对应语言包）: {}", e))?;

    let result = engine.RecognizeAsync(&bitmap)?.get()?;
    Ok(result.Text()?.to_string_lossy().trim().to_string())
}

#[cfg(target_os = "linux")]
pub fn recognize_image_file(img_path: &PathBuf, lang: &str) -> anyhow::Result<String> {
    let mut cmd = std::process::Command::new("tesseract");
    cmd.arg(img_path).arg("stdout");
    if lang != "auto" && !lang.is_empty() {
        cmd.arg("-l").arg(lang);
    }
    let output = cmd.output().context("未安装 tesseract")?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(anyhow!(
            "Tesseract OCR 失败: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

#[cfg(target_os = "macos")]
pub fn recognize_image_file(img_path: &PathBuf, lang: &str) -> anyhow::Result<String> {
    let mut cmd = std::process::Command::new("tesseract");
    cmd.arg(img_path).arg("stdout");
    if lang != "auto" && !lang.is_empty() {
        cmd.arg("-l").arg(lang);
    }
    let output = cmd.output().context("macOS OCR 请安装 tesseract 或配置 Vision CLI")?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(anyhow!(
            "OCR 失败: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}
