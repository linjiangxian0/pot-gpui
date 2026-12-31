use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use log::{info, warn};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::thread;

use crate::config::HotkeyConfig;
use crate::event::{emit, AppEvent};

pub struct HotkeyController {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    active_config: HotkeyConfig,
    id_map: Arc<RwLock<HashMap<u32, AppEvent>>>,
}

impl HotkeyController {
    pub fn start(cfg: &HotkeyConfig) -> Self {
        let id_map = Arc::new(RwLock::new(HashMap::new()));
        let mut ctrl = Self {
            manager: GlobalHotKeyManager::new().ok(),
            registered: Vec::new(),
            active_config: HotkeyConfig {
                selection_translate: String::new(),
                input_translate: String::new(),
                ocr_translate: String::new(),
            },
            id_map: id_map.clone(),
        };

        ctrl.apply_config(cfg);

        thread::spawn(move || {
            let rx = GlobalHotKeyEvent::receiver();
            while let Ok(ev) = rx.recv() {
                if ev.state == HotKeyState::Pressed {
                    let event = id_map
                        .read()
                        .ok()
                        .and_then(|map| map.get(&ev.id).cloned());
                    if let Some(app_ev) = event {
                        emit(app_ev);
                    }
                }
            }
        });

        ctrl
    }

    /// Hot-reloads global shortcuts on the main thread when config changes,
    /// avoiding an application restart.
    pub fn reload(&mut self, cfg: &HotkeyConfig) -> bool {
        if &self.active_config == cfg {
            return false;
        }
        self.apply_config(cfg);
        true
    }

    fn apply_config(&mut self, cfg: &HotkeyConfig) {
        if let Some(manager) = &self.manager {
            if !self.registered.is_empty() {
                let _ = manager.unregister_all(&self.registered);
                self.registered.clear();
            }
        }

        let mut next_map = HashMap::new();
        self.register_one(
            &cfg.selection_translate,
            AppEvent::SelectionTranslate,
            &mut next_map,
        );
        self.register_one(&cfg.input_translate, AppEvent::InputTranslate, &mut next_map);
        self.register_one(
            &cfg.ocr_translate,
            AppEvent::OcrTranslate {
                translate_after: true,
            },
            &mut next_map,
        );

        if let Ok(mut guard) = self.id_map.write() {
            *guard = next_map;
        }
        self.active_config = cfg.clone();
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

/// Formats a GPUI `Keystroke` captured in the interactive hotkey recorder into
/// a canonical shortcut string (e.g., `Alt+D`, `Ctrl+Shift+T`).
pub fn format_gpui_keystroke(ks: &gpui::Keystroke) -> Option<String> {
    let key_lower = ks.key.trim().to_ascii_lowercase();
    // Ignore lone modifier keys
    if matches!(
        key_lower.as_str(),
        "" | "control" | "ctrl" | "alt" | "option" | "shift" | "meta" | "super" | "command" | "win"
    ) {
        return None;
    }
    // Validate that our global-hotkey parser supports this key
    parse_code(&key_lower)?;

    let mut parts: Vec<String> = Vec::new();
    if ks.modifiers.control {
        parts.push("Ctrl".to_string());
    }
    if ks.modifiers.alt {
        parts.push("Alt".to_string());
    }
    if ks.modifiers.shift {
        parts.push("Shift".to_string());
    }
    if ks.modifiers.platform {
        #[cfg(target_os = "macos")]
        parts.push("Cmd".to_string());
        #[cfg(not(target_os = "macos"))]
        parts.push("Win".to_string());
    }
    // Require at least one modifier unless it's a function key (F1..F12)
    let is_fn_key = key_lower.starts_with('f') && key_lower.len() >= 2 && key_lower[1..].chars().all(|c| c.is_ascii_digit());
    if parts.is_empty() && !is_fn_key {
        return None;
    }

    let key_display = if key_lower == "space" {
        "Space".to_string()
    } else {
        key_lower.to_ascii_uppercase()
    };
    parts.push(key_display);
    Some(parts.join("+"))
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
