pub mod ai_setup_panel;
pub mod config_window;
pub mod theme;
pub mod translate_window;
pub mod widgets;

use gpui::{div, prelude::*, px, App, FontWeight, SharedString};
use gpui_component::ActiveTheme as _;

use crate::config::{ThemePreference, ThemePreset};

pub fn apply_theme_preference(pref: ThemePreference, preset: ThemePreset, cx: &mut App) {
    theme::apply_theme(pref, preset, None, cx);
}

/// Low-saturation semantic pill badge following Pebrel's visual restraint.
pub fn badge(label: impl Into<SharedString>, primary: bool, cx: &App) -> gpui::Div {
    let t = cx.theme();
    let (bg, fg) = if primary {
        (t.primary.opacity(if t.is_dark() { 0.16 } else { 0.12 }), t.primary)
    } else {
        (t.secondary, t.muted_foreground)
    };
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

/// Monospace keycap chip (for shortcuts like `Alt+D`, `Ctrl+Enter`).
pub fn kbd_chip(label: impl Into<SharedString>, active: bool, cx: &App) -> gpui::Div {
    let t = cx.theme();
    let border = if active {
        t.primary
    } else {
        theme::settings_hairline(cx)
    };
    let bg = if active {
        t.primary.opacity(0.14)
    } else if t.is_dark() {
        gpui::white().opacity(0.06)
    } else {
        t.foreground.opacity(0.045)
    };
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .font_family(t.mono_font_family.clone())
        .text_size(px(12.0))
        .text_color(if active { t.primary } else { t.foreground })
        .child(label.into())
}
