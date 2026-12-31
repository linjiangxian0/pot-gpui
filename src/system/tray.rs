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

/// Generates a clean 32x32 rounded indigo badge icon in memory so the binary
/// stays completely self-contained with zero external icon files required.
fn build_default_tray_icon() -> Icon {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let idx = ((y * SIZE + x) * 4) as usize;
            let dx = (x as f32) - 15.5;
            let dy = (y as f32) - 15.5;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 14.5 {
                let t = (x as f32 + y as f32) / 64.0;
                rgba[idx] = (59.0 + t * 40.0) as u8;
                rgba[idx + 1] = (130.0 - t * 28.0) as u8;
                rgba[idx + 2] = 246;
                rgba[idx + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).expect("valid tray icon rgba")
}
