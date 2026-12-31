use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use log::{info, warn};
use std::collections::HashMap;
use std::thread;

use crate::config::HotkeyConfig;
use crate::event::{emit, AppEvent};

pub struct HotkeyController {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
}

impl HotkeyController {
    pub fn start(cfg: &HotkeyConfig) -> Self {
        let mut ctrl = Self {
            manager: GlobalHotKeyManager::new().ok(),
            registered: Vec::new(),
        };

        let mut id_map: HashMap<u32, AppEvent> = HashMap::new();
        ctrl.register_one(
            &cfg.selection_translate,
            AppEvent::SelectionTranslate,
            &mut id_map,
        );
        ctrl.register_one(&cfg.input_translate, AppEvent::InputTranslate, &mut id_map);
        ctrl.register_one(
            &cfg.ocr_translate,
            AppEvent::OcrTranslate {
                translate_after: true,
            },
            &mut id_map,
        );

        thread::spawn(move || {
            let rx = GlobalHotKeyEvent::receiver();
            while let Ok(ev) = rx.recv() {
                if ev.state == HotKeyState::Pressed {
                    if let Some(app_ev) = id_map.get(&ev.id) {
                        emit(app_ev.clone());
                    }
                }
            }
        });

        ctrl
    }

    fn register_one(
        &mut self,
        shortcut: &str,
        event: AppEvent,
        id_map: &mut HashMap<u32, AppEvent>,
    ) {
        let Some(manager) = &self.manager else {
            return;
        };
        let Some(hk) = parse_hotkey(shortcut) else {
            return;
        };
        match manager.register(hk) {
            Ok(_) => {
                info!("Registered global hotkey: {}", shortcut);
                id_map.insert(hk.id(), event);
                self.registered.push(hk);
            }
            Err(err) => {
                warn!("Failed to register hotkey {}: {}", shortcut, err);
            }
        }
    }
}

pub fn parse_hotkey(shortcut: &str) -> Option<HotKey> {
    let trimmed = shortcut.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut mods = Modifiers::empty();
    let mut key_code: Option<Code> = None;

    for part in trimmed.split('+').map(|s| s.trim()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" | "option" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "super" | "meta" | "cmd" | "command" | "win" => mods |= Modifiers::SUPER,
            other => {
                key_code = parse_code(other);
            }
        }
    }

    let code = key_code?;
    let mods_opt = if mods.is_empty() { None } else { Some(mods) };
    Some(HotKey::new(mods_opt, code))
}

fn parse_code(token: &str) -> Option<Code> {
    match token {
        "a" => Some(Code::KeyA),
        "b" => Some(Code::KeyB),
        "c" => Some(Code::KeyC),
        "d" => Some(Code::KeyD),
        "e" => Some(Code::KeyE),
        "f" => Some(Code::KeyF),
        "g" => Some(Code::KeyG),
        "h" => Some(Code::KeyH),
        "i" => Some(Code::KeyI),
        "j" => Some(Code::KeyJ),
        "k" => Some(Code::KeyK),
        "l" => Some(Code::KeyL),
        "m" => Some(Code::KeyM),
        "n" => Some(Code::KeyN),
        "o" => Some(Code::KeyO),
        "p" => Some(Code::KeyP),
        "q" => Some(Code::KeyQ),
        "r" => Some(Code::KeyR),
        "s" => Some(Code::KeyS),
        "t" => Some(Code::KeyT),
        "u" => Some(Code::KeyU),
        "v" => Some(Code::KeyV),
        "w" => Some(Code::KeyW),
        "x" => Some(Code::KeyX),
        "y" => Some(Code::KeyY),
        "z" => Some(Code::KeyZ),
        "0" => Some(Code::Digit0),
        "1" => Some(Code::Digit1),
        "2" => Some(Code::Digit2),
        "3" => Some(Code::Digit3),
        "4" => Some(Code::Digit4),
        "5" => Some(Code::Digit5),
        "6" => Some(Code::Digit6),
        "7" => Some(Code::Digit7),
        "8" => Some(Code::Digit8),
        "9" => Some(Code::Digit9),
        "f1" => Some(Code::F1),
        "f2" => Some(Code::F2),
        "f3" => Some(Code::F3),
        "f4" => Some(Code::F4),
        "f5" => Some(Code::F5),
        "f6" => Some(Code::F6),
        "f7" => Some(Code::F7),
        "f8" => Some(Code::F8),
        "f9" => Some(Code::F9),
        "f10" => Some(Code::F10),
        "f11" => Some(Code::F11),
        "f12" => Some(Code::F12),
        "space" => Some(Code::Space),
        _ => None,
    }
}
