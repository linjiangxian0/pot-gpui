use log::warn;
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use std::thread;
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::event::{emit, AppEvent};

pub struct TrayController {
    _tray: Option<TrayIcon>,
}

impl TrayController {
    pub fn start() -> Self {
        let menu = Menu::new();
        let item_translate = MenuItem::with_id("translate", "打开翻译窗口", true, None);
        let item_ocr = MenuItem::with_id("ocr", "截图 OCR 翻译", true, None);
        let item_config = MenuItem::with_id("config", "偏好设置", true, None);
        let item_quit = MenuItem::with_id("quit", "退出 Pot GPUI", true, None);

        let _ = menu.append_items(&[
            &item_translate,
            &item_ocr,
            &PredefinedMenuItem::separator(),
            &item_config,
            &PredefinedMenuItem::separator(),
            &item_quit,
        ]);

        let icon = build_default_tray_icon();
        let tray = TrayIconBuilder::new()
            .with_tooltip("Pot GPUI - 极速划词翻译")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .build()
            .map_err(|e| warn!("Failed to create tray icon: {}", e))
            .ok();

        thread::spawn(|| {
            let menu_rx = MenuEvent::receiver();
            while let Ok(ev) = menu_rx.recv() {
                match ev.id.0.as_str() {
                    "translate" => emit(AppEvent::InputTranslate),
                    "ocr" => emit(AppEvent::OcrTranslate {
                        translate_after: true,
                    }),
                    "config" => emit(AppEvent::OpenConfig),
                    "quit" => emit(AppEvent::Quit),
                    _ => {}
                }
            }
        });

        thread::spawn(|| {
            let tray_rx = TrayIconEvent::receiver();
            while let Ok(ev) = tray_rx.recv() {
                if let TrayIconEvent::DoubleClick { .. } = ev {
                    emit(AppEvent::OpenConfig);
                }
            }
        });

        Self { _tray: tray }
    }
}

/// Embedded 32x32 RGBA fallback of the Apple-style squircle app icon.
const TRAY_ICON_RGBA: &[u8] = include_bytes!("../../assets/tray_icon_32.rgba");

/// Loads the DPI-matched multi-resolution icon from the Windows EXE resource (ID 1),
/// falling back to the embedded 32x32 RGBA squircle icon on all platforms.
fn build_default_tray_icon() -> Icon {
    #[cfg(target_os = "windows")]
    if let Ok(icon) = Icon::from_resource(1, None) {
        return icon;
    }

    Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), 32, 32).expect("valid tray icon rgba")
}
