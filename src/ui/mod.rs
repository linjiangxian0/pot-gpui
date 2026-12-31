pub mod ai_setup_panel;
pub mod config_window;
pub mod translate_window;

use gpui::{div, prelude::*, px, App, SharedString};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use crate::config::ThemePreference;

pub fn apply_theme_preference(pref: ThemePreference, cx: &mut App) {
    match pref {
        ThemePreference::Light => Theme::change(ThemeMode::Light, None, cx),
        ThemePreference::Dark => Theme::change(ThemeMode::Dark, None, cx),
        ThemePreference::System => Theme::sync_system_appearance(None, cx),
    }
    cx.refresh_windows();
}

pub fn badge(label: impl Into<SharedString>, primary: bool, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let (bg, fg) = if primary {
        (theme.primary.opacity(0.14), theme.primary)
    } else {
        (theme.secondary, theme.muted_foreground)
    };
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .child(label.into())
}

pub fn section_card(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .rounded(px(12.0))
        .bg(theme.background)
        .border_1()
        .border_color(theme.border)
        .p(px(14.0))
        .gap(px(10.0))
}
