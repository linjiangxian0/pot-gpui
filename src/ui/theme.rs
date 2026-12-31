use gpui::{
    div, hsla, linear_color_stop, linear_gradient, point, prelude::*, px, App, BoxShadow, Div,
    Global, Hsla, Rgba, Styled, Window, WindowAppearance,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use crate::config::{ThemePreference, ThemePreset};

/// Exact low-saturation semantic palette adapted from Pebrel's `ReviewedPalette`.
#[derive(Clone, Copy, Debug)]
pub struct PebrelPalette {
    pub shell: [u8; 3],
    pub background: [u8; 3],
    pub foreground: [u8; 3],
    pub muted: [u8; 3],
    pub accent: [u8; 3],
    pub selected: [u8; 4],
    pub line: [u8; 4],
    pub red: [u8; 3],
    pub green: [u8; 3],
    pub yellow: [u8; 3],
    pub blue: [u8; 3],
    pub is_light: bool,
}

/// Global snapshot of the active Pebrel theme for fast, zero-I/O UI styling.
#[derive(Clone, Copy, Debug)]
pub struct ActivePebrelTheme {
    pub resolved_preset: ThemePreset,
    pub palette: PebrelPalette,
}

impl Global for ActivePebrelTheme {}

pub const fn palette_for(preset: ThemePreset) -> PebrelPalette {
    match preset {
        ThemePreset::Nord => PebrelPalette {
            shell: [0x2e, 0x34, 0x40],
            background: [0x2e, 0x34, 0x40],
            foreground: [0xe5, 0xe9, 0xf0],
            muted: [0xab, 0xb5, 0xc7],
            accent: [0x88, 0xc0, 0xd0],
            selected: [0x3b, 0x42, 0x52, 255],
            line: [0x43, 0x4c, 0x5e, 255],
            red: [0xbf, 0x61, 0x6a],
            green: [0xa3, 0xbe, 0x8c],
            yellow: [0xeb, 0xcb, 0x8b],
            blue: [0x81, 0xa1, 0xc1],
            is_light: false,
        },
        ThemePreset::NordLight => PebrelPalette {
            shell: [0xe5, 0xe9, 0xf0],
            background: [0xec, 0xef, 0xf4],
            foreground: [0x2e, 0x34, 0x40],
            muted: [0x59, 0x65, 0x79],
            accent: [0x4c, 0x6a, 0x87],
            selected: [0xd8, 0xde, 0xe9, 255],
            line: [0xcc, 0xd3, 0xdf, 255],
            red: [0xa3, 0x43, 0x4c],
            green: [0x50, 0x6b, 0x3e],
            yellow: [0x82, 0x63, 0x23],
            blue: [0x4c, 0x6a, 0x87],
            is_light: true,
        },
        ThemePreset::WarmSand => PebrelPalette {
            shell: [0xf5, 0xf4, 0xf2],
            background: [0xfd, 0xfd, 0xfc],
            foreground: [0x2f, 0x2e, 0x2b],
            muted: [0x73, 0x6e, 0x68],
            accent: [0xd9, 0x77, 0x06],
            selected: [0xd9, 0x77, 0x06, 28],
            line: [0xeb, 0xe9, 0xe6, 255],
            red: [0xa3, 0x47, 0x40],
            green: [0x57, 0x6d, 0x46],
            yellow: [0x89, 0x63, 0x27],
            blue: [0x50, 0x6d, 0x80],
            is_light: true,
        },
        ThemePreset::CatppuccinMocha => PebrelPalette {
            shell: [0x18, 0x18, 0x25],
            background: [0x1e, 0x1e, 0x2e],
            foreground: [0xcd, 0xd6, 0xf4],
            muted: [0xa6, 0xad, 0xc8],
            accent: [0xb4, 0xbe, 0xfe],
            selected: [0x31, 0x32, 0x44, 255],
            line: [0x45, 0x47, 0x5a, 255],
            red: [0xf3, 0x8b, 0xa8],
            green: [0xa6, 0xe3, 0xa1],
            yellow: [0xf9, 0xe2, 0xaf],
            blue: [0x89, 0xb4, 0xfa],
            is_light: false,
        },
        ThemePreset::CatppuccinLatte => PebrelPalette {
            shell: [0xe6, 0xe9, 0xef],
            background: [0xef, 0xf1, 0xf5],
            foreground: [0x4c, 0x4f, 0x69],
            muted: [0x5c, 0x5f, 0x77],
            accent: [0x72, 0x87, 0xfd],
            selected: [0xcc, 0xd0, 0xda, 255],
            line: [0xbc, 0xc0, 0xcc, 255],
            red: [0xd2, 0x0f, 0x39],
            green: [0x40, 0xa0, 0x2b],
            yellow: [0xdf, 0x8e, 0x1d],
            blue: [0x1e, 0x66, 0xf5],
            is_light: true,
        },
        ThemePreset::BreezeDark => PebrelPalette {
            shell: [0x18, 0x23, 0x2e],
            background: [0x20, 0x2e, 0x3b],
            foreground: [0xe0, 0xea, 0xf3],
            muted: [0xa5, 0xb6, 0xc7],
            accent: [0x91, 0xbc, 0xdf],
            selected: [0x2b, 0x3c, 0x4b, 255],
            line: [0x34, 0x46, 0x54, 255],
            red: [0xe4, 0x9a, 0x9d],
            green: [0x9b, 0xc5, 0xa6],
            yellow: [0xe0, 0xc3, 0x8b],
            blue: [0x91, 0xbc, 0xdf],
            is_light: false,
        },
        ThemePreset::BreezeLight => PebrelPalette {
            shell: [0xea, 0xf0, 0xf6],
            background: [0xf9, 0xfb, 0xff],
            foreground: [0x26, 0x38, 0x4a],
            muted: [0x57, 0x6c, 0x80],
            accent: [0x30, 0x65, 0x92],
            selected: [0xdf, 0xe9, 0xf2, 255],
            line: [0xd4, 0xdf, 0xe9, 255],
            red: [0xa3, 0x42, 0x48],
            green: [0x28, 0x74, 0x5e],
            yellow: [0x88, 0x62, 0x1f],
            blue: [0x30, 0x65, 0x92],
            is_light: true,
        },
        ThemePreset::MintDark => PebrelPalette {
            shell: [0x19, 0x2a, 0x26],
            background: [0x21, 0x37, 0x30],
            foreground: [0xdf, 0xee, 0xe7],
            muted: [0xa6, 0xbf, 0xb2],
            accent: [0x8b, 0xcb, 0xb3],
            selected: [0x2d, 0x44, 0x3b, 255],
            line: [0x3a, 0x50, 0x46, 255],
            red: [0xe4, 0x9a, 0x9d],
            green: [0x9b, 0xc5, 0xa6],
            yellow: [0xe0, 0xc3, 0x8b],
            blue: [0x91, 0xbc, 0xdf],
            is_light: false,
        },
        ThemePreset::MintLight => PebrelPalette {
            shell: [0xea, 0xf2, 0xee],
            background: [0xf8, 0xfc, 0xf9],
            foreground: [0x26, 0x3c, 0x33],
            muted: [0x58, 0x73, 0x65],
            accent: [0x28, 0x74, 0x5e],
            selected: [0xdc, 0xeb, 0xe2, 255],
            line: [0xd0, 0xe0, 0xd6, 255],
            red: [0xa3, 0x42, 0x48],
            green: [0x28, 0x74, 0x5e],
            yellow: [0x88, 0x62, 0x1f],
            blue: [0x30, 0x65, 0x92],
            is_light: true,
        },
        ThemePreset::SilverLight => PebrelPalette {
            shell: [0xf3, 0xf4, 0xf6],
            background: [0xff, 0xff, 0xff],
            foreground: [0x24, 0x29, 0x2f],
            muted: [0x60, 0x67, 0x71],
            accent: [0x49, 0x50, 0x57],
            selected: [0xe6, 0xe8, 0xec, 255],
            line: [0xdf, 0xe2, 0xe6, 255],
            red: [0xcf, 0x22, 0x2e],
            green: [0x1a, 0x7f, 0x37],
            yellow: [0x9a, 0x67, 0x00],
            blue: [0x09, 0x69, 0xda],
            is_light: true,
        },
        ThemePreset::SlateLight => PebrelPalette {
            shell: [0xf8, 0xfa, 0xfc],
            background: [0xff, 0xff, 0xff],
            foreground: [0x0f, 0x17, 0x2a],
            muted: [0x47, 0x55, 0x69],
            accent: [0x63, 0x66, 0xf1],
            selected: [0x63, 0x66, 0xf1, 26],
            line: [0xe2, 0xe8, 0xf0, 255],
            red: [0xb9, 0x1c, 0x1c],
            green: [0x15, 0x80, 0x3d],
            yellow: [0x92, 0x60, 0x0a],
            blue: [0x4f, 0x46, 0xe5],
            is_light: true,
        },
        ThemePreset::GlassDark => PebrelPalette {
            shell: [0x2f, 0x32, 0x3a],
            background: [0x37, 0x3b, 0x44],
            foreground: [0xf7, 0xf8, 0xff],
            muted: [0xc4, 0xca, 0xd6],
            accent: [0xbb, 0xc9, 0xed],
            selected: [0xff, 0xff, 0xff, 0x1c],
            line: [0x6b, 0x72, 0x86, 0x55],
            red: [0xff, 0x8a, 0x8a],
            green: [0xa8, 0xd4, 0x6f],
            yellow: [0xe8, 0xc7, 0x78],
            blue: [0x8d, 0xb7, 0xff],
            is_light: false,
        },
    }
}

pub fn rgb_hsla([r, g, b]: [u8; 3]) -> Hsla {
    Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    }
    .into()
}

pub fn rgba_hsla([r, g, b, a]: [u8; 4]) -> Hsla {
    Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: f32::from(a) / 255.0,
    }
    .into()
}

fn luma([r, g, b]: [u8; 3]) -> f32 {
    0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)
}

fn shift([r, g, b]: [u8; 3], k: f32) -> Hsla {
    let target = if luma([r, g, b]) < 140.0 { 255.0 } else { 0.0 };
    let mix = |v: u8| (f32::from(v) + (target - f32::from(v)) * k).round().clamp(0.0, 255.0) as u8;
    rgb_hsla([mix(r), mix(g), mix(b)])
}

fn on_solid(rgb: [u8; 3]) -> Hsla {
    if luma(rgb) < 150.0 {
        rgb_hsla([248, 250, 252])
    } else {
        rgb_hsla([24, 30, 42])
    }
}

pub fn system_is_light(window: Option<&Window>, cx: &App) -> bool {
    let appearance = window
        .map(|w| w.appearance())
        .unwrap_or_else(|| cx.window_appearance());
    matches!(
        appearance,
        WindowAppearance::Light | WindowAppearance::VibrantLight
    )
}

pub fn resolve_preset(
    pref: ThemePreference,
    preset: ThemePreset,
    window: Option<&Window>,
    cx: &App,
) -> ThemePreset {
    match pref {
        ThemePreference::System => preset.for_system_appearance(system_is_light(window, cx)),
        ThemePreference::Light => preset.for_system_appearance(true),
        ThemePreference::Dark => preset.for_system_appearance(false),
    }
}

pub fn active_theme(cx: &App) -> ActivePebrelTheme {
    cx.try_global::<ActivePebrelTheme>()
        .copied()
        .unwrap_or(ActivePebrelTheme {
            resolved_preset: ThemePreset::Nord,
            palette: palette_for(ThemePreset::Nord),
        })
}

/// Applies Pebrel's theme tokens globally to `gpui-component`'s `Theme` so all built-in
/// inputs, popovers, notifications, scrollbars, and custom cards share one coherent skin.
pub fn apply_theme(
    pref: ThemePreference,
    preset: ThemePreset,
    window: Option<&Window>,
    cx: &mut App,
) {
    let resolved = resolve_preset(pref, preset, window, cx);
    let p = palette_for(resolved);

    let mode = if p.is_light {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    Theme::change(mode, None, cx);

    let bg = rgb_hsla(p.background);
    let shell = rgb_hsla(p.shell);
    let fg = rgb_hsla(p.foreground);
    let muted_fg = rgb_hsla(p.muted);
    let accent = rgb_hsla(p.accent);
    let selected = rgba_hsla(p.selected);
    let line = rgba_hsla(p.line);
    let transparent = hsla(0.0, 0.0, 0.0, 0.0);

    let theme = Theme::global_mut(cx);

    // Core surfaces & unified frameless chrome
    theme.background = bg;
    theme.foreground = fg;
    theme.muted_foreground = muted_fg;
    theme.border = line;
    theme.input = line;
    theme.muted = if p.is_light {
        fg.opacity(0.055)
    } else {
        fg.opacity(0.065)
    };
    theme.group_box = selected;
    theme.group_box_foreground = fg;
    theme.popover = bg;
    theme.popover_foreground = fg;
    theme.overlay = if p.is_light {
        hsla(220.0 / 360.0, 0.4, 0.12, 0.22)
    } else {
        hsla(220.0 / 360.0, 0.5, 0.04, 0.42)
    };

    // Sidebar & integrated title bar
    theme.sidebar = shell;
    theme.sidebar_foreground = fg;
    theme.sidebar_border = line;
    theme.sidebar_accent = selected;
    theme.sidebar_accent_foreground = fg;
    theme.sidebar_primary = accent;
    theme.sidebar_primary_foreground = on_solid(p.accent);
    theme.title_bar = shell;
    theme.title_bar_border = transparent;

    // Hover / selection / list states
    let hover = fg.opacity(if p.is_light { 0.055 } else { 0.075 });
    theme.accent = hover;
    theme.accent_foreground = fg;
    theme.list = bg;
    theme.list_hover = hover;
    theme.list_active = if p.is_light {
        accent.opacity(0.10)
    } else {
        accent.opacity(0.16)
    };
    theme.list_active_border = if p.is_light {
        transparent
    } else {
        accent.opacity(0.38)
    };

    // Primary & secondary actions (single accent voice per theme)
    theme.primary = accent;
    theme.primary_hover = shift(p.accent, 0.10);
    theme.primary_active = shift(p.accent, 0.18);
    theme.primary_foreground = on_solid(p.accent);

    theme.secondary = if p.is_light {
        fg.opacity(0.055)
    } else {
        fg.opacity(0.08)
    };
    theme.secondary_hover = if p.is_light {
        fg.opacity(0.095)
    } else {
        fg.opacity(0.13)
    };
    theme.secondary_active = selected;
    theme.secondary_foreground = fg;

    // Semantic status voices (never shift with brand accent)
    theme.danger = rgb_hsla(p.red);
    theme.danger_hover = shift(p.red, 0.10);
    theme.danger_active = shift(p.red, 0.18);
    theme.danger_foreground = on_solid(p.red);

    theme.success = rgb_hsla(p.green);
    theme.success_hover = shift(p.green, 0.10);
    theme.success_active = shift(p.green, 0.18);
    theme.success_foreground = on_solid(p.green);

    theme.warning = rgb_hsla(p.yellow);
    theme.warning_hover = shift(p.yellow, 0.10);
    theme.warning_active = shift(p.yellow, 0.18);
    theme.warning_foreground = on_solid(p.yellow);

    theme.info = rgb_hsla(p.blue);
    theme.info_hover = shift(p.blue, 0.10);
    theme.info_active = shift(p.blue, 0.18);
    theme.info_foreground = on_solid(p.blue);

    // Focus / caret / links / selection
    theme.ring = accent;
    theme.caret = accent;
    theme.link = accent;
    theme.link_hover = shift(p.accent, 0.10);
    theme.link_active = shift(p.accent, 0.18);
    theme.selection = accent.opacity(0.28);

    // Switch & scrollbar
    theme.switch = fg.opacity(if p.is_light { 0.18 } else { 0.22 });
    theme.switch_thumb = rgb_hsla([248, 250, 252]);
    theme.scrollbar = transparent;
    theme.scrollbar_thumb = fg.opacity(if p.is_light { 0.16 } else { 0.18 });
    theme.scrollbar_thumb_hover = fg.opacity(if p.is_light { 0.30 } else { 0.32 });

    // Typography & corner radius hierarchy (Pebrel: 14px crisp sans UI font + system mono)
    #[cfg(target_os = "windows")]
    {
        theme.font_family = "Microsoft YaHei UI".into();
        theme.mono_font_family = "Consolas".into();
    }
    #[cfg(target_os = "macos")]
    {
        theme.font_family = ".SystemUIFont".into();
        theme.mono_font_family = "Menlo".into();
    }
    #[cfg(target_os = "linux")]
    {
        theme.font_family = "sans-serif".into();
        theme.mono_font_family = "DejaVu Sans Mono".into();
    }
    theme.font_size = px(14.0);
    theme.mono_font_size = px(12.5);
    theme.radius = px(7.0);
    theme.radius_lg = px(12.0);

    cx.set_global(ActivePebrelTheme {
        resolved_preset: resolved,
        palette: p,
    });
    cx.refresh_windows();
}

// ── Pebrel Surface Hierarchy Helpers ──────────────────────────────────────────

/// Weakest ink tier for group headers, metadata, and subtle labels.
pub fn faint_ink(cx: &App) -> Hsla {
    let t = cx.theme();
    t.background.blend(t.foreground.opacity(if t.is_dark() { 0.42 } else { 0.46 }))
}

/// Delicate 1px hairline separator (lower alpha on light surfaces so it never looks heavy).
pub fn settings_hairline(cx: &App) -> Hsla {
    let fg = cx.theme().foreground;
    fg.opacity(if cx.theme().is_dark() { 0.085 } else { 0.08 })
}

/// Neutral hover wash for secondary rows & icons (accent is reserved for active/primary).
pub fn neutral_hover(cx: &App) -> Hsla {
    cx.theme().foreground.opacity(if cx.theme().is_dark() { 0.06 } else { 0.05 })
}

/// Returns `(sidebar_bg, content_bg)`: sidebar is subtly darker than content canvas
/// to establish Pebrel's "window frame vs content board" depth without harsh borders.
pub fn settings_surfaces(cx: &App) -> (Hsla, Hsla) {
    let active = active_theme(cx);
    let mut content = rgb_hsla(active.palette.background);
    let is_light = active.palette.is_light;
    if is_light {
        // Slightly recessed warm/cool canvas so elevated white cards pop cleanly
        content.l = (content.l * 0.982).clamp(0.0, 1.0);
        let mut sidebar = rgb_hsla(active.palette.shell);
        sidebar.l = (sidebar.l * 0.975).clamp(0.0, 1.0);
        (sidebar, content)
    } else {
        content.l = content.l.max(0.04);
        let mut sidebar = content;
        sidebar.l *= 0.84;
        (sidebar, content)
    }
}

/// Elevated small pill fill for active navigation rows & segmented thumbs.
pub fn raised_fill(cx: &App) -> Hsla {
    let active = active_theme(cx);
    let base = rgb_hsla(active.palette.background);
    if active.palette.is_light {
        base.blend(gpui::white().opacity(0.90))
    } else {
        base.blend(gpui::white().opacity(0.07))
    }
}

fn ring_and_drop(cx: &App, drop_alpha: f32, drop_y: f32, drop_blur: f32) -> Vec<BoxShadow> {
    if !cx.theme().is_dark() {
        vec![
            BoxShadow {
                color: hsla(220.0 / 360.0, 0.35, 0.14, 0.06),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(1.0),
            },
            BoxShadow {
                color: hsla(220.0 / 360.0, 0.35, 0.14, drop_alpha),
                offset: point(px(0.0), px(drop_y)),
                blur_radius: px(drop_blur),
                spread_radius: px(0.0),
            },
        ]
    } else {
        Vec::new()
    }
}

/// Soft shadow for active nav pill on light themes.
pub fn raised_shadow(cx: &App) -> Vec<BoxShadow> {
    ring_and_drop(cx, 0.07, 1.0, 2.5)
}

/// Soft elevation shadow for settings group cards and translation cards on light themes.
pub fn card_shadow(cx: &App) -> Vec<BoxShadow> {
    ring_and_drop(cx, 0.075, 3.0, 10.0)
}

/// Elevated dark-mode glass surface fill (slightly brighter than canvas).
pub fn dark_card_fill(cx: &App) -> Hsla {
    let active = active_theme(cx);
    let mut fill = rgb_hsla(active.palette.background);
    fill.l = (fill.l + (1.0 - fill.l) * 0.042).min(1.0);
    fill
}

/// Pebrel-style group card container:
/// - Dark mode: lifted surface + subtle 10% white border + delicate 1px top accent sheen.
/// - Light mode: crisp elevated white surface + ring & drop shadow (hierarchy by light, not heavy borders).
pub fn pebrel_card(cx: &App) -> Div {
    let t = cx.theme();
    if t.is_dark() {
        let fill = dark_card_fill(cx);
        let sheen = t.primary.blend(gpui::white().opacity(0.70)).opacity(0.14);
        div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(11.0))
            .border_1()
            .border_color(gpui::white().opacity(0.09))
            .bg(fill)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(12.0))
                    .right(px(12.0))
                    .h(px(1.0))
                    .bg(sheen),
            )
    } else {
        div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(10.0))
            .bg(raised_fill(cx))
            .shadow(card_shadow(cx))
    }
}

/// Applies Pebrel's active selection surface:
/// - Dark mode: translucent accent glass with top sheen gradient + accent border.
/// - Light mode: crisp elevated pill with soft shadow (or accent border + halo when `accent_ring`).
pub fn apply_selected_surface<E: Styled>(el: E, accent_ring: bool, cx: &App) -> E {
    let t = cx.theme();
    if t.is_dark() {
        let fill = t.primary.opacity(0.16);
        let top = fill.blend(gpui::white().opacity(0.12));
        el.border_1()
            .border_color(t.primary.opacity(0.42))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(top, 0.0),
                linear_color_stop(fill, 0.25),
            ))
    } else if accent_ring {
        el.border_1()
            .border_color(t.primary)
            .bg(raised_fill(cx))
            .shadow(vec![BoxShadow {
                color: t.primary.opacity(0.18),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(2.5),
            }])
    } else {
        el.bg(raised_fill(cx)).shadow(raised_shadow(cx))
    }
}

/// Miniature visual preview tile rendered in each theme's own palette
/// (inspired by Pebrel's `theme_picker.rs`).
pub fn theme_preview_swatch(preset: ThemePreset) -> Div {
    let p = palette_for(preset);
    let shell = rgb_hsla(p.shell);
    let bg = rgb_hsla(p.background);
    let fg = rgb_hsla(p.foreground);
    let muted = rgb_hsla(p.muted);
    let accent = rgb_hsla(p.accent);
    let line = rgba_hsla(p.line);

    div()
        .w_full()
        .h(px(62.0))
        .rounded(px(7.0))
        .overflow_hidden()
        .border_1()
        .border_color(fg.opacity(0.10))
        .bg(shell)
        .flex()
        .flex_col()
        // Mini titlebar strip
        .child(
            div()
                .h(px(14.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(line.opacity(0.6))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .child(div().size(px(4.5)).rounded_full().bg(accent))
                        .child(div().w(px(24.0)).h(px(3.0)).rounded_full().bg(fg.opacity(0.55))),
                )
                .child(div().w(px(10.0)).h(px(3.0)).rounded_full().bg(muted.opacity(0.5))),
        )
        // Mini translation cards area
        .child(
            div()
                .flex_1()
                .bg(bg)
                .p(px(7.0))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(div().w(px(14.0)).h(px(4.0)).rounded_full().bg(accent))
                        .child(div().w(px(42.0)).h(px(3.5)).rounded_full().bg(fg.opacity(0.75))),
                )
                .child(div().w(px(64.0)).h(px(3.5)).rounded_full().bg(muted.opacity(0.6)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().w(px(34.0)).h(px(3.5)).rounded_full().bg(fg.opacity(0.45)))
                        .child(div().w(px(14.0)).h(px(6.0)).rounded(px(3.0)).bg(accent.opacity(0.85))),
                ),
        )
}
