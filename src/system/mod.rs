pub mod hotkey;
pub mod lang_detect;
pub mod ocr;
pub mod region_selector;
pub mod server;
pub mod tray;
pub mod tts;

use std::sync::OnceLock;
use tokio::runtime::Runtime;

pub fn runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .expect("create tokio runtime")
    })
}

pub fn copy_to_clipboard(text: &str) -> anyhow::Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    clipboard.set_text(text.to_string())?;
    Ok(())
}

pub fn grab_selection_text() -> String {
    selection::get_text().trim().to_string()
}

pub fn cursor_position() -> Option<(i32, i32)> {
    match mouse_position::mouse_position::Mouse::get_mouse_position() {
        mouse_position::mouse_position::Mouse::Position { x, y } => Some((x, y)),
        mouse_position::mouse_position::Mouse::Error => None,
    }
}

/// Embedded SnipDo extension package (`pot-gpui.pbar`) compiled into the binary
/// so portable single-file builds can install or export it without external files.
pub const SNIPDO_PLUGIN_BYTES: &[u8] = include_bytes!("../../plugins/snipdo/pot-gpui.pbar");
pub const SNIPDO_PLUGIN_FILENAME: &str = "pot-gpui.pbar";

/// Exports the embedded `pot-gpui.pbar` package to the user's Desktop
/// (falling back to the app config directory) and returns the written path.
pub fn export_snipdo_plugin() -> anyhow::Result<std::path::PathBuf> {
    let dir = dirs::desktop_dir().unwrap_or_else(crate::config::config_dir_path);
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(SNIPDO_PLUGIN_FILENAME);
    std::fs::write(&dest, SNIPDO_PLUGIN_BYTES)?;
    Ok(dest)
}

/// Writes the embedded `pot-gpui.pbar` into the app config directory and invokes
/// the OS shell association so SnipDo prompts to install it directly.
pub fn install_snipdo_plugin() -> anyhow::Result<std::path::PathBuf> {
    let dir = crate::config::config_dir_path();
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(SNIPDO_PLUGIN_FILENAME);
    std::fs::write(&dest, SNIPDO_PLUGIN_BYTES)?;
    open_url(&dest.to_string_lossy());
    Ok(dest)
}

/// Reveals a file in the OS file manager (Windows Explorer `/select`).
pub fn reveal_in_file_manager(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .args(["-R", &path.to_string_lossy()])
            .spawn();
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(parent) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
        }
    }
}

/// Opens a URL or local folder path using the OS default browser / file manager.
pub fn open_url(url: &str) {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(trimmed).spawn();
    }

    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(trimmed).spawn();
    }
}

/// Applies or removes native always-on-top (`HWND_TOPMOST`) on a GPUI window.
#[cfg(target_os = "windows")]
pub fn set_window_always_on_top(window: &gpui::Window, topmost: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };

    if let Ok(handle) = HasWindowHandle::window_handle(window) {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = HWND(win32.hwnd.get() as *mut _);
            let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    insert_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_always_on_top(_window: &gpui::Window, _topmost: bool) {}

/// Applies the embedded multi-resolution app icon (resource ID 1) to a GPUI window's
/// taskbar button, Alt-Tab card, and window chrome (`WM_SETICON`).
#[cfg(target_os = "windows")]
pub fn set_window_icon(window: &gpui::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON,
        LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, WM_SETICON,
    };

    if let Ok(handle) = HasWindowHandle::window_handle(window) {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = HWND(win32.hwnd.get() as *mut _);
            unsafe {
                if let Ok(hmodule) = GetModuleHandleW(None) {
                    let hinst = HINSTANCE::from(hmodule);
                    let res_id = PCWSTR(1usize as *const u16);
                    let big_w = GetSystemMetrics(SM_CXICON).max(32);
                    let big_h = GetSystemMetrics(SM_CYICON).max(32);
                    let sm_w = GetSystemMetrics(SM_CXSMICON).max(16);
                    let sm_h = GetSystemMetrics(SM_CYSMICON).max(16);

                    if let Ok(big) = LoadImageW(
                        hinst,
                        res_id,
                        IMAGE_ICON,
                        big_w,
                        big_h,
                        LR_DEFAULTCOLOR,
                    ) {
                        let _ = SendMessageW(
                            hwnd,
                            WM_SETICON,
                            WPARAM(ICON_BIG as usize),
                            LPARAM(big.0 as isize),
                        );
                    }
                    if let Ok(small) = LoadImageW(
                        hinst,
                        res_id,
                        IMAGE_ICON,
                        sm_w,
                        sm_h,
                        LR_DEFAULTCOLOR,
                    ) {
                        let _ = SendMessageW(
                            hwnd,
                            WM_SETICON,
                            WPARAM(ICON_SMALL as usize),
                            LPARAM(small.0 as isize),
                        );
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_icon(_window: &gpui::Window) {}
