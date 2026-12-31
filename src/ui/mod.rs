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

/// Monospace keycap chip for interactive shortcut capture & keyboard hints.
pub fn kbd_chip(label: impl Into<SharedString>, active: bool, cx: &App) -> gpui::Div {
    let t = cx.theme();
    let border = if active {
        t.primary
    } else {
        theme::settings_hairline(cx)
    };
    let bg = if active {
        t.primary.opacity(if t.is_dark() { 0.20 } else { 0.12 })
    } else if t.is_dark() {
        gpui::white().opacity(0.07)
    } else {
        t.foreground.opacity(0.05)
    };
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .font_family(t.mono_font_family.clone())
        .text_size(px(theme::TEXT_META))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            theme::accent_text(cx)
        } else {
            t.foreground
        })
        .child(label.into())
}
