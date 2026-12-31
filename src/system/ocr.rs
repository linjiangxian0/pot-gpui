use anyhow::{anyhow, Context};
use std::path::PathBuf;

use crate::config::config_dir_path;

/// Captures the screen where the cursor currently resides and runs native OS OCR.
pub fn capture_and_ocr(lang: &str) -> anyhow::Result<String> {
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
