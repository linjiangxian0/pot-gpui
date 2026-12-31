use async_channel::{Receiver, Sender};
use std::sync::OnceLock;

/// Global event bus bridging background threads (SnipDo HTTP server,
/// global hotkeys, system tray, region OCR) into GPUI's main UI loop with zero polling.
#[derive(Debug, Clone)]
pub enum AppEvent {
    /// Open/focus translation popup with the provided text (e.g. from SnipDo `/translate` or `/`)
    TranslateText(String),
    /// Grab current OS selection and open translation popup
    SelectionTranslate,
    /// Open translation popup with empty input ready to type
    InputTranslate,
    /// Show region selection overlay + run system OCR
    OcrTranslate { translate_after: bool },
    /// Delivers OCR recognized text back onto the UI thread
    OcrResult { text: String, translate_after: bool },
    /// Open/focus main Settings window
    OpenConfig,
    /// Config updated on disk/memory; active windows should refresh
    ConfigChanged,
    /// Quit the application cleanly
    Quit,
}

static EVENT_TX: OnceLock<Sender<AppEvent>> = OnceLock::new();
static EVENT_RX: OnceLock<Receiver<AppEvent>> = OnceLock::new();

pub fn init_event_bus() -> Receiver<AppEvent> {
    let (tx, rx) = async_channel::unbounded();
    let _ = EVENT_TX.set(tx);
    let _ = EVENT_RX.set(rx.clone());
    rx
}

pub fn emit(event: AppEvent) {
    if let Some(tx) = EVENT_TX.get() {
        let _ = tx.try_send(event);
    }
}
