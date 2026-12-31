#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod event;
mod services;
mod storage;
mod system;
mod ui;

use gpui::{
    point, px, size, App, AppContext as _, Application, Bounds, Entity, WindowBounds,
    WindowHandle, WindowKind, WindowOptions,
};
use gpui_component::{Root, TitleBar};
use log::info;

use crate::config::ConfigStore;
use crate::event::{emit, init_event_bus, AppEvent};
use crate::storage::history::HistoryStore;
use crate::system::hotkey::HotkeyController;
use crate::system::tray::TrayController;
use crate::ui::apply_theme_preference;
use crate::ui::config_window::ConfigWindow;
use crate::ui::translate_window::TranslateWindow;

struct WindowRegistry {
    _tray: TrayController,
    config_window: Option<WindowHandle<Root>>,
    translate_window: Option<(WindowHandle<Root>, Entity<TranslateWindow>)>,
}

fn open_or_focus_config(
    registry: &mut WindowRegistry,
    config: ConfigStore,
    history: HistoryStore,
    cx: &mut App,
) {
    if let Some(handle) = registry.config_window {
        if handle
            .update(cx, |_, window, _| {
                window.activate_window();
            })
            .is_ok()
        {
            return;
        }
    }

    let bounds = Bounds::centered(None, size(px(940.0), px(680.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitleBar::title_bar_options()),
        ..Default::default()
    };

    if let Ok(handle) = cx.open_window(options, |window, cx| {
        system::set_window_icon(window);
        let view = cx.new(|cx| ConfigWindow::new(config, history, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    }) {
        registry.config_window = Some(handle);
    }
}

fn open_or_update_translate(
    registry: &mut WindowRegistry,
    config: ConfigStore,
    history: HistoryStore,
    initial_text: String,
    auto_translate: bool,
    cx: &mut App,
) {
    let cfg = config.get();

    if let Some((handle, view_entity)) = &registry.translate_window {
        let text_clone = initial_text.clone();
        let follow_mouse = cfg.follow_mouse;
        if handle
            .update(cx, |_, window, cx| {
                let pinned = view_entity.update(cx, |view, cx| {
                    view.set_text(text_clone, auto_translate, window, cx);
                    view.is_pinned()
                });
                if follow_mouse {
                    system::position_window_near_cursor(window);
                }
                system::bring_window_to_front(window, pinned);
                window.activate_window();
            })
            .is_ok()
        {
            return;
        }
    }

    let popup_size = size(px(500.0), px(580.0));
    let follow_mouse = cfg.follow_mouse;
    let always_on_top = cfg.always_on_top;
    let bounds = if cfg!(not(target_os = "windows")) && follow_mouse {
        if let Some((mx, my)) = system::cursor_position() {
            Bounds::new(
                point(px((mx + 12) as f32), px((my + 12) as f32)),
                popup_size,
            )
        } else {
            Bounds::centered(None, popup_size, cx)
        }
    } else {
        Bounds::centered(None, popup_size, cx)
    };

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        kind: WindowKind::PopUp,
        titlebar: Some(TitleBar::title_bar_options()),
        focus: true,
        ..Default::default()
    };

    let mut created_view: Option<Entity<TranslateWindow>> = None;
    if let Ok(handle) = cx.open_window(options, |window, cx| {
        system::set_window_icon(window);
        if follow_mouse {
            system::position_window_near_cursor(window);
        }
        let view = cx.new(|cx| {
            TranslateWindow::new(config, history, initial_text, auto_translate, window, cx)
        });
        created_view = Some(view.clone());
        cx.new(|cx| Root::new(view, window, cx))
    }) {
        let _ = handle.update(cx, |_, window, _| {
            if follow_mouse {
                system::position_window_near_cursor(window);
            }
            system::bring_window_to_front(window, always_on_top);
            window.activate_window();
        });
        if let Some(v) = created_view {
            registry.translate_window = Some((handle, v));
        }
    }
}

fn main() {
    env_logger::init();
    info!("Starting Pot GPUI...");

    let config_store = ConfigStore::load();
    let history_store = HistoryStore::open().expect("open history sqlite");
    let cfg_snapshot = config_store.get();

    system::lang_detect::warm_up();
    services::sync_http_proxy(&cfg_snapshot.proxy);

    // Start SnipDo / PopClip / Quicker HTTP server (default 127.0.0.1:60828)
    let event_rx = init_event_bus();
    system::server::start_http_server(cfg_snapshot.server_port);

    Application::new()
        .with_assets(gpui_component_assets::Assets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            apply_theme_preference(cfg_snapshot.theme, cfg_snapshot.theme_preset, cx);

            // Start native system tray on the GPUI UI thread so Win32 DPI & message pump are active
            let tray = TrayController::start();

            // Keep HotkeyController on the main UI thread so global hotkeys can hot-reload live
            let hotkeys = std::rc::Rc::new(std::cell::RefCell::new(HotkeyController::start(
                &cfg_snapshot.hotkeys,
            )));

            let registry = std::rc::Rc::new(std::cell::RefCell::new(WindowRegistry {
                _tray: tray,
                config_window: None,
                translate_window: None,
            }));

            // Open Settings window on startup
            open_or_focus_config(
                &mut registry.borrow_mut(),
                config_store.clone(),
                history_store.clone(),
                cx,
            );

            // Zero-polling async event dispatcher for SnipDo / Hotkey / Tray / OCR events
            let cfg_loop = config_store.clone();
            let hist_loop = history_store.clone();
            let reg_loop = registry.clone();
            let hk_loop = hotkeys.clone();
            cx.spawn(async move |cx| {
                while let Ok(ev) = event_rx.recv().await {
                    let _ = cx.update(|cx| match ev {
                        AppEvent::TranslateText(text) => {
                            open_or_update_translate(
                                &mut reg_loop.borrow_mut(),
                                cfg_loop.clone(),
                                hist_loop.clone(),
                                text,
                                true,
                                cx,
                            );
                        }
                        AppEvent::SelectionTranslate => {
                            let selected = system::grab_selection_text();
                            open_or_update_translate(
                                &mut reg_loop.borrow_mut(),
                                cfg_loop.clone(),
                                hist_loop.clone(),
                                selected,
                                true,
                                cx,
                            );
                        }
                        AppEvent::InputTranslate => {
                            open_or_update_translate(
                                &mut reg_loop.borrow_mut(),
                                cfg_loop.clone(),
                                hist_loop.clone(),
                                String::new(),
                                false,
                                cx,
                            );
                        }
                        AppEvent::OcrTranslate { translate_after } => {
                            let ocr_lang = cfg_loop.get().ocr_lang;
                            std::thread::spawn(move || match system::ocr::select_and_ocr(&ocr_lang)
                            {
                                Ok(Some(text)) => {
                                    emit(AppEvent::OcrResult {
                                        text,
                                        translate_after,
                                    });
                                }
                                Ok(None) => {
                                    // User cancelled region selection (ESC / right-click)
                                }
                                Err(e) => {
                                    emit(AppEvent::OcrResult {
                                        text: format!("OCR 识别失败: {}", e),
                                        translate_after: false,
                                    });
                                }
                            });
                        }
                        AppEvent::OcrResult {
                            text,
                            translate_after,
                        } => {
                            open_or_update_translate(
                                &mut reg_loop.borrow_mut(),
                                cfg_loop.clone(),
                                hist_loop.clone(),
                                text,
                                translate_after,
                                cx,
                            );
                        }
                        AppEvent::OpenConfig => {
                            open_or_focus_config(
                                &mut reg_loop.borrow_mut(),
                                cfg_loop.clone(),
                                hist_loop.clone(),
                                cx,
                            );
                        }
                        AppEvent::ConfigChanged => {
                            let current = cfg_loop.get();
                            apply_theme_preference(current.theme, current.theme_preset, cx);
                            services::sync_http_proxy(&current.proxy);
                            hk_loop.borrow_mut().reload(&current.hotkeys);
                        }
                        AppEvent::Quit => {
                            system::tts::stop();
                            cx.quit();
                        }
                    });
                }
            })
            .detach();
        });
}
