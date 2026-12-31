use gpui::{
    div, hsla, point, prelude::*, px, App, BoxShadow, Div, Global, Hsla, Rgba, Styled, Window,
    WindowAppearance,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use crate::config::{ThemePreference, ThemePreset};

// ── Strict Typography Scale (gemini-frontend-design 3-size body discipline) ───
/// Architectural display title for settings pane `<h1>` (exempt from 3-size body cap).
pub const TEXT_PANE_TITLE: f32 = 22.0;
/// Brand wordmark in window titlebar (stronger presence than nav links).
pub const TEXT_BRAND: f32 = 15.5;
/// Body step 1: primary reading output (translations) and section lead headings.
pub const TEXT_LEAD: f32 = 15.0;
/// Body step 2: default interactive controls, labels, navigation, and prose.
pub const TEXT_BODY: f32 = 13.5;
/// Body step 3: metadata, descriptions, group headers, and shortcut hints (>= 13px floor).
pub const TEXT_META: f32 = 13.0;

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
        ThemePreset::AppleLight => PebrelPalette {
            shell: [0xeb, 0xeb, 0xf0],
            background: [0xf2, 0xf2, 0xf7],
            foreground: [0x1c, 0x1c, 0x1e],
            muted: [0x59, 0x59, 0x5e],
            accent: [0x00, 0x71, 0xec],
            selected: [0x00, 0x71, 0xec, 24],
            line: [0x3c, 0x3c, 0x43, 38],
            red: [0xde, 0x33, 0x2a],
            green: [0x24, 0x8a, 0x3d],
            yellow: [0xa1, 0x6a, 0x00],
            blue: [0x00, 0x62, 0xce],
            is_light: true,
        },
        ThemePreset::AppleDark => PebrelPalette {
            shell: [0x14, 0x14, 0x16],
            background: [0x1c, 0x1c, 0x1e],
            foreground: [0xf5, 0xf5, 0xf7],
            muted: [0xae, 0xae, 0xb2],
            accent: [0x09, 0x74, 0xdf],
            selected: [0x0a, 0x84, 0xff, 44],
            line: [0x54, 0x54, 0x58, 120],
            red: [0xd8, 0x3b, 0x31],
            green: [0x30, 0xd1, 0x58],
            yellow: [0xff, 0xd6, 0x0a],
            blue: [0x3f, 0x9e, 0xff],
            is_light: false,
        },
        ThemePreset::EditorialStone => PebrelPalette {
            shell: [0xec, 0xec, 0xe8],
            background: [0xf4, 0xf4, 0xf1],
            foreground: [0x14, 0x17, 0x1f],
            muted: [0x52, 0x58, 0x66],
            accent: [0x1d, 0x4e, 0xd8],
            selected: [0x1d, 0x4e, 0xd8, 22],
            line: [0x14, 0x17, 0x1f, 30],
            red: [0xc8, 0x1e, 0x1e],
            green: [0x16, 0x65, 0x34],
            yellow: [0x9a, 0x5b, 0x00],
            blue: [0x1d, 0x4e, 0xd8],
            is_light: true,
        },
        ThemePreset::EditorialInk => PebrelPalette {
            shell: [0x0b, 0x0f, 0x18],
            background: [0x11, 0x16, 0x22],
            foreground: [0xee, 0xf2, 0xf7],
            muted: [0x9a, 0xa6, 0xb8],
            accent: [0x25, 0x63, 0xeb],
            selected: [0x3b, 0x82, 0xf6, 46],
            line: [0x9a, 0xa6, 0xb8, 48],
            red: [0xe0, 0x45, 0x45],
            green: [0x34, 0xd3, 0x99],
            yellow: [0xf5, 0xb9, 0x42],
            blue: [0x60, 0xa5, 0xfa],
            is_light: false,
        },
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

fn srgb_to_linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.x relative luminance in `[0.0, 1.0]`.
fn wcag_luminance([r, g, b]: [u8; 3]) -> f32 {
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

fn contrast_ratio(l1: f32, l2: f32) -> f32 {
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn luma([r, g, b]: [u8; 3]) -> f32 {
    0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)
}

fn shift([r, g, b]: [u8; 3], k: f32) -> Hsla {
    let target = if luma([r, g, b]) < 140.0 { 255.0 } else { 0.0 };
    let mix = |v: u8| (f32::from(v) + (target - f32::from(v)) * k).round().clamp(0.0, 255.0) as u8;
    rgb_hsla([mix(r), mix(g), mix(b)])
}

/// Picks crisp white or deep ink foreground that maximizes WCAG 2.x contrast on solid fills.
fn on_solid(rgb: [u8; 3]) -> Hsla {
    let bg_l = wcag_luminance(rgb);
    let white = [255, 255, 255];
    let ink = [20, 24, 34];
    let c_white = contrast_ratio(bg_l, wcag_luminance(white));
    let c_ink = contrast_ratio(bg_l, wcag_luminance(ink));
    if c_white >= c_ink {
        rgb_hsla(white)
    } else {
        rgb_hsla(ink)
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
            resolved_preset: ThemePreset::AppleLight,
            palette: palette_for(ThemePreset::AppleLight),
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

    // Switch & scrollbar (Apple HIG switch track colors)
    theme.switch = if p.is_light {
        rgb_hsla([0xe9, 0xe9, 0xeb])
    } else {
        rgb_hsla([0x39, 0x39, 0x3d])
    };
    theme.switch_thumb = rgb_hsla([255, 255, 255]);
    theme.scrollbar = transparent;
    theme.scrollbar_thumb = fg.opacity(if p.is_light { 0.18 } else { 0.22 });
    theme.scrollbar_thumb_hover = fg.opacity(if p.is_light { 0.34 } else { 0.36 });

    // Typography & Apple HIG concentric corner radius hierarchy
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
    theme.font_size = px(13.5);
    theme.mono_font_size = px(12.0);
    theme.radius = px(8.0);
    theme.radius_lg = px(12.0);

    cx.set_global(ActivePebrelTheme {
        resolved_preset: resolved,
        palette: p,
    });
    cx.refresh_windows();
}

// ── Apple HIG Surface & Contrast Hierarchy Helpers ────────────────────────────

/// WCAG AA (>= 4.5:1) secondary metadata ink for group headers, timestamps, and hints.
pub fn faint_ink(cx: &App) -> Hsla {
    let t = cx.theme();
    t.background.blend(t.foreground.opacity(if t.is_dark() { 0.64 } else { 0.66 }))
}

/// Accessible accent foreground color for text on tinted or card surfaces (>= 4.5:1).
pub fn accent_text(cx: &App) -> Hsla {
    let active = active_theme(cx);
    match active.resolved_preset {
        ThemePreset::AppleLight => rgb_hsla([0x00, 0x62, 0xce]),
        ThemePreset::AppleDark => rgb_hsla([0x3f, 0x9e, 0xff]),
        ThemePreset::EditorialStone => rgb_hsla([0x1d, 0x4e, 0xd8]),
        ThemePreset::EditorialInk => rgb_hsla([0x60, 0xa5, 0xfa]),
        _ => {
            let mut c = cx.theme().primary;
            if active.palette.is_light {
                c.l = c.l.min(0.42);
            } else {
                c.l = c.l.max(0.68);
            }
            c
        }
    }
}

/// Accessible destructive foreground color for text/icons on tinted or card surfaces (>= 4.5:1).
pub fn danger_text(cx: &App) -> Hsla {
    let active = active_theme(cx);
    match active.resolved_preset {
        ThemePreset::AppleLight | ThemePreset::EditorialStone => rgb_hsla([0xc9, 0x2a, 0x22]),
        ThemePreset::AppleDark | ThemePreset::EditorialInk => rgb_hsla([0xff, 0x69, 0x61]),
        _ => {
            let mut c = cx.theme().danger;
            if active.palette.is_light {
                c.l = c.l.min(0.44);
            } else {
                c.l = c.l.max(0.66);
            }
            c
        }
    }
}

/// Apple HIG switch active track color (system green on Apple themes, accent on custom palettes).
pub fn switch_on_color(cx: &App) -> Hsla {
    let active = active_theme(cx);
    match active.resolved_preset {
        ThemePreset::AppleLight => rgb_hsla([0x34, 0xc7, 0x59]),
        ThemePreset::AppleDark => rgb_hsla([0x30, 0xd1, 0x58]),
        _ => cx.theme().primary,
    }
}

/// Delicate 1px hairline separator matching Apple's translucent `separator` semantic role.
pub fn settings_hairline(cx: &App) -> Hsla {
    let fg = cx.theme().foreground;
    fg.opacity(if cx.theme().is_dark() { 0.11 } else { 0.09 })
}

/// Neutral hover wash for secondary rows & icons (accent is reserved for active/primary).
pub fn neutral_hover(cx: &App) -> Hsla {
    cx.theme().foreground.opacity(if cx.theme().is_dark() { 0.07 } else { 0.055 })
}

/// Returns `(sidebar_bg, content_bg)`: establishes macOS window chrome vs grouped canvas depth.
pub fn settings_surfaces(cx: &App) -> (Hsla, Hsla) {
    let active = active_theme(cx);
    if matches!(
        active.resolved_preset,
        ThemePreset::AppleLight
            | ThemePreset::AppleDark
            | ThemePreset::EditorialStone
            | ThemePreset::EditorialInk
    ) {
        return (
            rgb_hsla(active.palette.shell),
            rgb_hsla(active.palette.background),
        );
    }
    let mut content = rgb_hsla(active.palette.background);
    let is_light = active.palette.is_light;
    if is_light {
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

/// Elevated surface fill for grouped cards, active navigation pills, and segmented thumbs.
pub fn raised_fill(cx: &App) -> Hsla {
    let active = active_theme(cx);
    match active.resolved_preset {
        ThemePreset::AppleLight | ThemePreset::EditorialStone => return rgb_hsla([0xff, 0xff, 0xff]),
        ThemePreset::AppleDark => return rgb_hsla([0x2c, 0x2c, 0x2e]),
        ThemePreset::EditorialInk => return rgb_hsla([0x1d, 0x26, 0x3b]),
        _ => {}
    }
    let base = rgb_hsla(active.palette.background);
    if active.palette.is_light {
        base.blend(gpui::white().opacity(0.92))
    } else {
        base.blend(gpui::white().opacity(0.08))
    }
}

fn ring_and_drop(cx: &App, drop_alpha: f32, drop_y: f32, drop_blur: f32) -> Vec<BoxShadow> {
    if !cx.theme().is_dark() {
        vec![
            BoxShadow {
                color: hsla(220.0 / 360.0, 0.25, 0.14, 0.065),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(0.5),
            },
            BoxShadow {
                color: hsla(220.0 / 360.0, 0.25, 0.14, drop_alpha),
                offset: point(px(0.0), px(drop_y)),
                blur_radius: px(drop_blur),
                spread_radius: px(0.0),
            },
        ]
    } else {
        Vec::new()
    }
}

/// Soft shadow for active nav pill and segmented thumb on light themes.
pub fn raised_shadow(cx: &App) -> Vec<BoxShadow> {
    ring_and_drop(cx, 0.08, 1.0, 3.0)
}

/// Subtle elevation shadow for Apple grouped cards on light themes.
pub fn card_shadow(cx: &App) -> Vec<BoxShadow> {
    ring_and_drop(cx, 0.055, 2.0, 8.0)
}

/// Elevated dark-mode grouped surface fill (Apple `secondarySystemGroupedBackground`).
pub fn dark_card_fill(cx: &App) -> Hsla {
    let active = active_theme(cx);
    match active.resolved_preset {
        ThemePreset::AppleDark => return rgb_hsla([0x26, 0x26, 0x29]),
        ThemePreset::EditorialInk => return rgb_hsla([0x18, 0x20, 0x30]),
        _ => {}
    }
    let mut fill = rgb_hsla(active.palette.background);
    fill.l = (fill.l + (1.0 - fill.l) * 0.048).min(1.0);
    fill
}

/// Apple HIG grouped card container:
/// - Dark mode: lifted `secondarySystemGroupedBackground` surface + hairline border.
/// - Light mode: crisp `#FFFFFF` elevated card + whisper-soft hairline ring & drop shadow.
pub fn pebrel_card(cx: &App) -> Div {
    let t = cx.theme();
    if t.is_dark() {
        let fill = dark_card_fill(cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(12.0))
            .border_1()
            .border_color(gpui::white().opacity(0.09))
            .bg(fill)
    } else {
        div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(12.0))
            .bg(raised_fill(cx))
            .shadow(card_shadow(cx))
    }
}

/// Calm recessed workspace surface (used for secondary input zones so elevated
/// translation result cards clearly take visual priority).
pub fn recessed_surface(cx: &App) -> Div {
    let t = cx.theme();
    let fill = if t.is_dark() {
        gpui::black().opacity(0.22)
    } else {
        t.foreground.opacity(0.032)
    };
    div()
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(12.0))
        .border_1()
        .border_color(settings_hairline(cx))
        .bg(fill)
}

/// Applies Apple HIG active selection surface:
/// - Dark mode: calm translucent accent surface with crisp hairline border (no glossy sheen).
/// - Light mode: clean elevated pill (or accessible accent outline when `accent_ring`).
pub fn apply_selected_surface<E: Styled>(el: E, accent_ring: bool, cx: &App) -> E {
    let t = cx.theme();
    if t.is_dark() {
        el.border_1()
            .border_color(t.primary.opacity(0.45))
            .bg(t.primary.opacity(0.16))
    } else if accent_ring {
        el.border_1()
            .border_color(t.primary)
            .bg(raised_fill(cx))
            .shadow(vec![BoxShadow {
                color: t.primary.opacity(0.16),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(2.0),
            }])
    } else {
        el.bg(raised_fill(cx)).shadow(raised_shadow(cx))
    }
}

/// Authentic miniature split-workspace preview rendered in each theme's real palette
/// (sidebar shell + canvas + elevated card + accent primary CTA, zero synthetic dots).
pub fn theme_preview_swatch(preset: ThemePreset) -> Div {
    let p = palette_for(preset);
    let shell = rgb_hsla(p.shell);
    let bg = rgb_hsla(p.background);
    let fg = rgb_hsla(p.foreground);
    let muted = rgb_hsla(p.muted);
    let accent = rgb_hsla(p.accent);
    let line = rgba_hsla(p.line);
    let card = if p.is_light {
        rgb_hsla([0xff, 0xff, 0xff])
    } else {
        let mut c = bg;
        c.l = (c.l + (1.0 - c.l) * 0.06).min(1.0);
        c
    };

    div()
        .w_full()
        .h(px(64.0))
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(fg.opacity(0.10))
        .bg(bg)
        .flex()
        // Mini Sidebar Rail
        .child(
            div()
                .w(px(38.0))
                .h_full()
                .bg(shell)
                .border_r_1()
                .border_color(line.opacity(0.55))
                .p(px(6.0))
                .flex()
                .flex_col()
                .gap(px(4.5))
                .child(div().w(px(20.0)).h(px(3.5)).rounded_full().bg(fg.opacity(0.70)))
                .child(
                    div()
                        .mt(px(3.0))
                        .w_full()
                        .h(px(8.0))
                        .rounded(px(3.0))
                        .bg(accent.opacity(if p.is_light { 0.18 } else { 0.28 }))
                        .px(px(3.0))
                        .flex()
                        .items_center()
                        .child(div().w(px(14.0)).h(px(2.5)).rounded_full().bg(accent)),
                )
                .child(div().w(px(18.0)).h(px(2.5)).rounded_full().bg(muted.opacity(0.55)))
                .child(div().w(px(15.0)).h(px(2.5)).rounded_full().bg(muted.opacity(0.42))),
        )
        // Mini Canvas + Elevated Card
        .child(
            div()
                .flex_1()
                .h_full()
                .bg(bg)
                .p(px(7.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().w(px(32.0)).h(px(4.0)).rounded_full().bg(fg.opacity(0.75)))
                        .child(div().w(px(18.0)).h(px(7.0)).rounded(px(3.0)).bg(accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .rounded(px(5.0))
                        .bg(card)
                        .border_1()
                        .border_color(fg.opacity(if p.is_light { 0.06 } else { 0.09 }))
                        .p(px(6.0))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(div().w(px(68.0)).h(px(3.5)).rounded_full().bg(fg.opacity(0.68)))
                        .child(div().w(px(52.0)).h(px(3.0)).rounded_full().bg(muted.opacity(0.65)))
                        .child(div().w(px(38.0)).h(px(3.0)).rounded_full().bg(muted.opacity(0.45))),
                ),
        )
}
