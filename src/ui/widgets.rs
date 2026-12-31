use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, font, hsla, point, px, relative, Animation, AnimationExt as _, AnyElement, App, BoxShadow,
    ClickEvent, Context, FontWeight, Global, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledText, Task, TextRun, Window, WindowId,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Root, WindowExt as _};

use crate::ui::theme;

/// Brisk ease-out curve `cubic-bezier(0.22, 1, 0.36, 1)` (`gemini-frontend-design` §3).
pub fn css_standard_ease(delta: f32) -> f32 {
    let delta = delta.clamp(0.0, 1.0);
    if delta == 0.0 || delta == 1.0 {
        return delta;
    }
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for _ in 0..16 {
        let t = (low + high) * 0.5;
        let u = 1.0 - t;
        // x(t) for P1=(0.22, 1.0), P2=(0.36, 1.0)
        let x = 3.0 * 0.22 * u * u * t + 3.0 * 0.36 * u * t * t + t * t * t;
        if x < delta {
            low = t;
        } else {
            high = t;
        }
    }
    let t = (low + high) * 0.5;
    let u = 1.0 - t;
    3.0 * 1.0 * u * u * t + 3.0 * 1.0 * u * t * t + t * t * t
}

// ── Pebrel Animated Pill Switch ───────────────────────────────────────────────

struct SwitchMotion {
    position: Rc<Cell<f32>>,
    from: f32,
    target: f32,
    epoch: u64,
}

#[derive(IntoElement)]
pub struct PebrelSwitch {
    key: SharedString,
    checked: bool,
    disabled: bool,
    small: bool,
    on_click: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

impl PebrelSwitch {
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            checked: false,
            disabled: false,
            small: false,
            on_click: None,
        }
    }

    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    #[allow(dead_code)]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click<F>(mut self, handler: F) -> Self
    where
        F: Fn(&bool, &mut Window, &mut App) + 'static,
    {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PebrelSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let target = if self.checked { 1.0 } else { 0.0 };
        let state = window.use_keyed_state(
            SharedString::from(format!("pebrel-switch-motion-{}", self.key)),
            cx,
            |_, _| SwitchMotion {
                position: Rc::new(Cell::new(target)),
                from: target,
                target,
                epoch: 0,
            },
        );
        let (from, position, epoch) = state.update(cx, |motion, _| {
            if motion.target != target {
                motion.from = motion.position.get();
                motion.target = target;
                motion.epoch = motion.epoch.wrapping_add(1);
            }
            if self.disabled {
                motion.from = target;
                motion.position.set(target);
            }
            (motion.from, motion.position.clone(), motion.epoch)
        });

        let on_track = theme::switch_on_color(cx);
        let off_track = cx.theme().switch;
        let knob_on = cx.theme().switch_thumb;
        let is_dark = cx.theme().is_dark();
        let checked = self.checked;
        let small = self.small;
        let group = SharedString::from(format!("pebrel-sw-grp-{}", self.key));

        let track_w = if small { 34.0 } else { 42.0 };
        let track_h = if small { 20.0 } else { 24.0 };
        let knob_d = if small { 16.0 } else { 20.0 };
        let knob_inset = 2.0_f32;
        let travel = track_w - knob_d - knob_inset * 2.0;

        let track = div()
            .w(px(track_w))
            .h(px(track_h))
            .relative()
            .flex_shrink_0()
            .rounded_full()
            .when(!self.disabled, |track| {
                track.group_hover(group.clone(), move |style| {
                    style.opacity(if checked { 0.92 } else { 0.88 })
                })
            });

        let knob_shadow = vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, if is_dark { 0.36 } else { 0.18 }),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(2.5),
            spread_radius: px(0.0),
        }];

        let paint = move |track: gpui::Div, t: f32| {
            let bg = off_track.blend(on_track.opacity(t));
            track.bg(bg).child(
                div()
                    .absolute()
                    .left(px(knob_inset + travel * t))
                    .top(px(knob_inset))
                    .size(px(knob_d))
                    .rounded_full()
                    .bg(knob_on)
                    .shadow(knob_shadow.clone()),
            )
        };

        let track = if from == target {
            paint(track, target).into_any_element()
        } else {
            let anim_id = SharedString::from(format!("pebrel-sw-anim-{}-{}", self.key, epoch));
            track
                .with_animation(
                    anim_id,
                    Animation::new(Duration::from_millis(180)).with_easing(css_standard_ease),
                    move |track, delta| {
                        let current = from + (target - from) * delta;
                        position.set(current);
                        paint(track, current)
                    },
                )
                .into_any_element()
        };

        // Ensure >= 28px macOS default hit target height (`accessibility.md › Mobility`)
        let btn_id = SharedString::from(format!("pebrel-sw-btn-{}", self.key));
        let button = Button::new(btn_id)
            .disabled(self.disabled)
            .custom(ButtonCustomVariant::new(cx))
            .w(px(if small { 38.0 } else { 46.0 }))
            .h(px(if small { 28.0 } else { 30.0 }))
            .px_0()
            .rounded(px(8.0))
            .cursor_pointer()
            .child(div().when(self.disabled, |d| d.opacity(0.45)).child(track))
            .when_some(self.on_click, |btn, on_click| {
                btn.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_click(&!checked, window, cx);
                })
            });

        div()
            .id(group.clone())
            .group(group)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button)
    }
}

// ── Pebrel Animated Pill Segmented Control ────────────────────────────────────

struct SegmentMotion {
    position: f32,
    from: f32,
    target: f32,
    started_at: Instant,
}

impl SegmentMotion {
    fn sample(&mut self, now: Instant, target: f32) -> (f32, bool) {
        const DURATION: Duration = Duration::from_millis(180);
        if (self.target - target).abs() > f32::EPSILON {
            self.from = self.position;
            self.target = target;
            self.started_at = now;
        }
        let elapsed = now.saturating_duration_since(self.started_at);
        let finished = (self.from - target).abs() <= f32::EPSILON || elapsed >= DURATION;
        if finished {
            self.position = target;
            (target, false)
        } else {
            let p = css_standard_ease(elapsed.as_secs_f32() / DURATION.as_secs_f32());
            self.position = self.from + (target - self.from) * p;
            (self.position, true)
        }
    }
}

#[derive(IntoElement)]
pub struct SegmentedControl {
    id: SharedString,
    labels: Vec<SharedString>,
    selected: usize,
    compact: bool,
    on_select: Rc<dyn Fn(usize, &mut Window, &mut App)>,
}

impl SegmentedControl {
    pub fn new<F>(
        id: impl Into<SharedString>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
        on_select: F,
    ) -> Self
    where
        F: Fn(usize, &mut Window, &mut App) + 'static,
    {
        Self {
            id: id.into(),
            labels: labels.into_iter().map(Into::into).collect(),
            selected,
            compact: false,
            on_select: Rc::new(on_select),
        }
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.labels.len().max(1);
        let selected = self.selected.min(count - 1);
        let target = selected as f32 / count as f32;
        let now = cx.background_executor().now();

        let motion = window.use_keyed_state(
            SharedString::from(format!("seg-motion-{}", self.id)),
            cx,
            |_, _| SegmentMotion {
                position: target,
                from: target,
                target,
                started_at: now,
            },
        );

        let (pos, animating) = motion.update(cx, |m, _| m.sample(now, target));
        if animating {
            window.request_animation_frame();
        }

        let t = cx.theme();
        // Meet macOS >= 28pt default control height (`accessibility.md › Mobility`)
        let height = px(if self.compact { 28.0 } else { 30.0 });
        let radius = px(7.0);
        let pad_x = if self.compact { 22.0 } else { 28.0 };
        let min_seg = if self.compact { 58.0 } else { 68.0 };

        // Strictly equal segment widths (`segmented-controls.md › Best practices`)
        let seg_w = self
            .labels
            .iter()
            .map(|lbl| {
                let text_w: f32 = lbl
                    .chars()
                    .map(|ch| {
                        if ch.is_ascii() {
                            theme::TEXT_META * 0.58
                        } else {
                            theme::TEXT_META * 1.06
                        }
                    })
                    .sum();
                (text_w + pad_x).ceil()
            })
            .fold(min_seg, f32::max);
        let inner_w = seg_w * count as f32;

        let track_bg = if t.is_dark() {
            theme::rgba_hsla([118, 118, 128, 61])
        } else {
            theme::rgba_hsla([118, 118, 128, 31])
        };
        let thumb_bg = if t.is_dark() {
            theme::rgb_hsla([0x63, 0x63, 0x66])
        } else {
            theme::rgb_hsla([0xff, 0xff, 0xff])
        };
        let thumb_border = if t.is_dark() {
            gpui::white().opacity(0.10)
        } else {
            gpui::black().opacity(0.05)
        };

        let indicator = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(pos))
            .w(relative(1.0 / count as f32))
            .rounded(radius)
            .border_1()
            .border_color(thumb_border)
            .bg(thumb_bg)
            .when(!t.is_dark(), |el| el.shadow(theme::raised_shadow(cx)));

        let on_select = self.on_select.clone();
        let buttons = self.labels.into_iter().enumerate().map(|(ix, label)| {
            let active = ix == selected;
            let on_select = on_select.clone();
            let item_id = SharedString::from(format!("seg-{}-{}", self.id, ix));
            let hover_bg = if active {
                t.transparent
            } else {
                theme::neutral_hover(cx)
            };
            div()
                .id(item_id)
                .w(px(seg_w))
                .flex_shrink_0()
                .h(height)
                .rounded(radius)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(theme::TEXT_META))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    t.foreground
                } else {
                    t.muted_foreground
                })
                .hover(move |s| s.bg(hover_bg))
                .on_click(move |_, window, cx| {
                    if !active {
                        on_select(ix, window, cx);
                    }
                })
                .child(label)
        });

        div()
            .id(SharedString::from(format!("seg-track-{}", self.id)))
            .flex_shrink_0()
            .p(px(2.5))
            .rounded(radius + px(2.5))
            .bg(track_bg)
            .child(
                div()
                    .relative()
                    .w(px(inner_w))
                    .flex()
                    .items_center()
                    .h(height)
                    .child(indicator)
                    .children(buttons),
            )
    }
}

// ── Unified macOS Push Button (`buttons.md` + `gemini-frontend-design`) ──────

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum UiButtonVariant {
    Primary,
    #[default]
    Secondary,
    Subtle,
    Ghost,
    Danger,
    DangerSubtle,
    DangerGhost,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum UiButtonSize {
    #[default]
    Md,
    Sm,
    InlineIcon,
}

#[derive(IntoElement)]
pub struct UiButton {
    id: SharedString,
    variant: UiButtonVariant,
    size: UiButtonSize,
    label: Option<SharedString>,
    icon: Option<Icon>,
    icon_color: Option<Hsla>,
    selected: bool,
    in_titlebar: bool,
    tooltip: Option<SharedString>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl UiButton {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            variant: UiButtonVariant::Secondary,
            size: UiButtonSize::Md,
            label: None,
            icon: None,
            icon_color: None,
            selected: false,
            in_titlebar: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.variant = UiButtonVariant::Primary;
        self
    }

    pub fn secondary(mut self) -> Self {
        self.variant = UiButtonVariant::Secondary;
        self
    }

    pub fn subtle(mut self) -> Self {
        self.variant = UiButtonVariant::Subtle;
        self
    }

    pub fn ghost(mut self) -> Self {
        self.variant = UiButtonVariant::Ghost;
        self
    }

    pub fn danger(mut self) -> Self {
        self.variant = UiButtonVariant::Danger;
        self
    }

    pub fn danger_subtle(mut self) -> Self {
        self.variant = UiButtonVariant::DangerSubtle;
        self
    }

    pub fn danger_ghost(mut self) -> Self {
        self.variant = UiButtonVariant::DangerGhost;
        self
    }

    pub fn md(mut self) -> Self {
        self.size = UiButtonSize::Md;
        self
    }

    pub fn sm(mut self) -> Self {
        self.size = UiButtonSize::Sm;
        self
    }

    pub fn inline_icon(mut self) -> Self {
        self.size = UiButtonSize::InlineIcon;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn icon_color(mut self, color: Hsla) -> Self {
        self.icon_color = Some(color);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Marks the button as hosted inside a draggable `TitleBar` so Windows
    /// `WM_NCHITTEST` treats it as client area (`HTCLIENT`) instead of `HTCAPTION`.
    pub fn in_titlebar(mut self) -> Self {
        self.in_titlebar = true;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn on_click<F>(mut self, handler: F) -> Self
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for UiButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let is_dark = t.is_dark();
        let icon_only = self.label.is_none();
        let has_icon = self.icon.is_some();

        let (height, pad_x, radius, font_size, icon_px, gap) = match self.size {
            UiButtonSize::Md => (
                32.0,
                if has_icon { 12.0 } else { 14.0 },
                8.0,
                theme::TEXT_BODY,
                if icon_only { 15.5 } else { 14.5 },
                6.0,
            ),
            UiButtonSize::Sm => (
                28.0,
                if has_icon { 10.0 } else { 12.0 },
                7.0,
                theme::TEXT_META,
                if icon_only { 15.0 } else { 13.5 },
                5.0,
            ),
            UiButtonSize::InlineIcon => (24.0, 0.0, 6.0, theme::TEXT_META, 13.0, 0.0),
        };

        let (bg, border, fg, hover_bg, hover_border, hover_fg, active_bg, use_shadow) =
            if self.selected && matches!(self.variant, UiButtonVariant::Ghost | UiButtonVariant::Subtle)
            {
                let accent_fg = theme::accent_text(cx);
                let sel_bg = t.primary.opacity(if is_dark { 0.22 } else { 0.13 });
                let sel_bd = t.primary.opacity(if is_dark { 0.36 } else { 0.24 });
                let sel_hover = t.primary.opacity(if is_dark { 0.28 } else { 0.18 });
                let sel_active = t.primary.opacity(if is_dark { 0.34 } else { 0.24 });
                (
                    sel_bg, sel_bd, accent_fg, sel_hover, sel_bd, accent_fg, sel_active, false,
                )
            } else {
                match self.variant {
                    UiButtonVariant::Primary => (
                        t.primary,
                        t.primary,
                        t.primary_foreground,
                        t.primary_hover,
                        t.primary_hover,
                        t.primary_foreground,
                        t.primary_active,
                        !is_dark,
                    ),
                    UiButtonVariant::Secondary => {
                        if is_dark {
                            (
                                gpui::white().opacity(0.095),
                                gpui::white().opacity(0.13),
                                t.foreground,
                                gpui::white().opacity(0.145),
                                gpui::white().opacity(0.18),
                                t.foreground,
                                gpui::white().opacity(0.20),
                                false,
                            )
                        } else {
                            let base = theme::raised_fill(cx);
                            (
                                base,
                                gpui::black().opacity(0.11),
                                t.foreground,
                                base.blend(t.foreground.opacity(0.04)),
                                gpui::black().opacity(0.16),
                                t.foreground,
                                base.blend(t.foreground.opacity(0.09)),
                                true,
                            )
                        }
                    }
                    UiButtonVariant::Subtle => {
                        if is_dark {
                            (
                                gpui::white().opacity(0.055),
                                gpui::white().opacity(0.085),
                                t.foreground.opacity(0.92),
                                gpui::white().opacity(0.105),
                                gpui::white().opacity(0.14),
                                t.foreground,
                                gpui::white().opacity(0.155),
                                false,
                            )
                        } else {
                            (
                                t.foreground.opacity(0.05),
                                t.foreground.opacity(0.09),
                                t.foreground,
                                t.foreground.opacity(0.09),
                                t.foreground.opacity(0.14),
                                t.foreground,
                                t.foreground.opacity(0.14),
                                false,
                            )
                        }
                    }
                    UiButtonVariant::Ghost => (
                        t.transparent,
                        t.transparent,
                        if icon_only {
                            t.muted_foreground
                        } else {
                            t.foreground.opacity(0.88)
                        },
                        theme::neutral_hover(cx),
                        t.transparent,
                        t.foreground,
                        t.foreground.opacity(if is_dark { 0.13 } else { 0.10 }),
                        false,
                    ),
                    UiButtonVariant::Danger => (
                        t.danger,
                        t.danger,
                        t.danger_foreground,
                        t.danger_hover,
                        t.danger_hover,
                        t.danger_foreground,
                        t.danger_active,
                        !is_dark,
                    ),
                    UiButtonVariant::DangerSubtle => {
                        let dfg = theme::danger_text(cx);
                        (
                            t.danger.opacity(if is_dark { 0.14 } else { 0.09 }),
                            t.danger.opacity(if is_dark { 0.30 } else { 0.24 }),
                            dfg,
                            t.danger.opacity(if is_dark { 0.22 } else { 0.15 }),
                            t.danger.opacity(if is_dark { 0.44 } else { 0.36 }),
                            dfg,
                            t.danger.opacity(if is_dark { 0.30 } else { 0.22 }),
                            false,
                        )
                    }
                    UiButtonVariant::DangerGhost => {
                        let dfg = theme::danger_text(cx);
                        (
                            t.transparent,
                            t.transparent,
                            dfg,
                            t.danger.opacity(if is_dark { 0.15 } else { 0.10 }),
                            t.transparent,
                            dfg,
                            t.danger.opacity(if is_dark { 0.24 } else { 0.17 }),
                            false,
                        )
                    }
                }
            };

        let icon_fg = self.icon_color.unwrap_or(fg);

        div()
            .id(self.id)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(gap))
            .h(px(height))
            .when(icon_only, |el| el.w(px(height)))
            .when(!icon_only, |el| el.px(px(pad_x)))
            .rounded(px(radius))
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_size(px(font_size))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .cursor_pointer()
            .when(self.in_titlebar, |el| el.occlude())
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .when(use_shadow, |el| el.shadow(theme::raised_shadow(cx)))
            .hover(move |s| s.bg(hover_bg).border_color(hover_border).text_color(hover_fg))
            .active(move |s| s.bg(active_bg))
            .when_some(self.icon, |el, icon| {
                el.child(icon.size(px(icon_px)).text_color(icon_fg))
            })
            .when_some(self.label, |el, label| {
                el.child(div().flex_none().line_height(relative(1.0)).child(label))
            })
            .when_some(self.tooltip, |el, tip| {
                el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .when_some(self.on_click, |el, on_click| {
                el.on_click(move |ev, window, cx| on_click(ev, window, cx))
            })
    }
}

// ── Pebrel Animated Focus Underline (for frameless search inputs) ─────────────

#[derive(Default)]
pub struct FocusUnderline {
    focused: bool,
    generation: usize,
    from: f32,
    progress: Rc<Cell<f32>>,
}

impl FocusUnderline {
    pub fn set_focused(&mut self, focused: bool) {
        if self.focused != focused {
            self.from = self.progress.get();
            self.focused = focused;
            self.generation = self.generation.wrapping_add(1);
        }
    }

    pub fn render_line(&self, color: Hsla) -> AnyElement {
        let target = if self.focused { 1.0 } else { 0.0 };
        let line = div().absolute().bottom_0().h(px(1.5)).bg(color);
        if (self.from - target).abs() <= f32::EPSILON {
            self.progress.set(target);
            return line
                .left(relative((1.0 - target) * 0.5))
                .w(relative(target))
                .into_any_element();
        }
        let from = self.from;
        let progress = self.progress.clone();
        let anim_id = SharedString::from(format!("focus-underline-{}", self.generation));
        line.with_animation(
            anim_id,
            Animation::new(Duration::from_millis(160)).with_easing(css_standard_ease),
            move |line, delta| {
                let value = from + (target - from) * delta;
                progress.set(value);
                line.left(relative((1.0 - value) * 0.5)).w(relative(value))
            },
        )
        .into_any_element()
    }
}

// ── Pebrel Local CopyFeedback (`Copy → Check` 1.5s auto-reset) ───────────────

pub const COPY_FEEDBACK_TTL: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct CopyFeedback {
    copied: bool,
    generation: u64,
    expiry: Option<Task<()>>,
}

impl CopyFeedback {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_copied(&self) -> bool {
        self.copied
    }

    pub fn mark_copied(&mut self, cx: &mut Context<Self>) {
        self.expiry = None;
        self.copied = true;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.expiry = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPY_FEEDBACK_TTL).await;
            let _ = this.update(cx, |feedback, cx| {
                if feedback.generation == generation {
                    feedback.copied = false;
                    feedback.expiry = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}

// ── Backtick-aware Inline Monospace Description Text ──────────────────────────

/// Renders description prose where `` `backtick` `` spans use monospace + brighter ink
/// (adapted from Pebrel `settings_pane/design.rs`).
pub fn desc_styled_text(desc: &str, cx: &App) -> AnyElement {
    if !desc.contains('`') {
        return desc.to_string().into_any_element();
    }
    let t = cx.theme();
    let sans = font(t.font_family.clone());
    let mono = font(t.mono_font_family.clone());
    let dim = t.muted_foreground;
    let ink = t.foreground;

    let mut text = String::with_capacity(desc.len());
    let mut runs = Vec::new();
    for (ix, piece) in desc.split('`').enumerate() {
        if piece.is_empty() {
            continue;
        }
        let literal = ix % 2 == 1;
        text.push_str(piece);
        runs.push(TextRun {
            len: piece.len(),
            font: if literal { mono.clone() } else { sans.clone() },
            color: if literal { ink } else { dim },
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    StyledText::new(text).with_runs(runs).into_any_element()
}

// ── Pebrel Bottom-Right Deduplicated Toast Layer ──────────────────────────────

const TOAST_COOLDOWN: Duration = Duration::from_millis(600);
const MAX_VISIBLE_TOASTS: usize = 3;

struct ToastGate {
    recent: HashMap<WindowId, (String, Instant)>,
}

impl Global for ToastGate {}

fn accept_toast(window: &Window, cx: &mut App, text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    if !cx.has_global::<ToastGate>() {
        cx.set_global(ToastGate {
            recent: HashMap::new(),
        });
    }
    let now = Instant::now();
    let wid = window.window_handle().window_id();
    let gate = cx.global_mut::<ToastGate>();
    let duplicate = gate.recent.get(&wid).is_some_and(|(prev, born)| {
        prev == text && now.saturating_duration_since(*born) < TOAST_COOLDOWN
    });
    if !duplicate {
        gate.recent.insert(wid, (text.to_owned(), now));
    }
    !duplicate
}

fn push_styled_toast(window: &mut Window, cx: &mut App, note: Notification) {
    let styled = note
        .w_auto()
        .min_w(px(210.0))
        .max_w(px(380.0))
        .cursor_pointer()
        .on_click(|_, _, _| {});
    window.push_notification(styled, cx);
}

pub fn toast_info(window: &mut Window, cx: &mut App, text: impl Into<String>) {
    let msg = text.into();
    if accept_toast(window, cx, &msg) {
        push_styled_toast(window, cx, Notification::info(msg));
    }
}

pub fn toast_success(window: &mut Window, cx: &mut App, text: impl Into<String>) {
    let msg = text.into();
    if accept_toast(window, cx, &msg) {
        push_styled_toast(window, cx, Notification::success(msg));
    }
}

pub fn toast_warning(window: &mut Window, cx: &mut App, text: impl Into<String>) {
    let msg = text.into();
    if accept_toast(window, cx, &msg) {
        push_styled_toast(window, cx, Notification::warning(msg));
    }
}

pub fn toast_error(window: &mut Window, cx: &mut App, text: impl Into<String>) {
    let msg = text.into();
    if accept_toast(window, cx, &msg) {
        push_styled_toast(window, cx, Notification::error(msg));
    }
}

/// Renders Pebrel-style bottom-right floating toast stack (20px safe inset, newest at bottom,
/// max 3 concurrent cards) backed by `gpui-component`'s `Root` notification queue.
pub fn render_toast_layer(window: &Window, cx: &App) -> Option<AnyElement> {
    let root = window.root::<Root>()??;
    let list = root.read(cx).notification.clone();
    let mut items = list.read(cx).notifications();
    if items.len() > MAX_VISIBLE_TOASTS {
        items.drain(..items.len() - MAX_VISIBLE_TOASTS);
    }
    if items.is_empty() {
        return None;
    }
    Some(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_end()
            .justify_end()
            .p(px(16.0))
            .overflow_hidden()
            .child(div().flex().flex_col().items_end().gap(px(8.0)).children(items))
            .into_any_element(),
    )
}
