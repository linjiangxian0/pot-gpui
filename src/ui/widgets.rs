use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, font, px, relative, Animation, AnimationExt as _, AnyElement, App, Context, FontWeight,
    Global, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Task,
    TextRun, Window, WindowId,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Disableable as _, Root, WindowExt as _};

use crate::ui::theme;

/// CSS `cubic-bezier(0.85, 0, 0.15, 1)` easing curve adapted from Pebrel's `motion.rs`.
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
        let x = 3.0 * 0.85 * u * u * t + 3.0 * 0.15 * u * t * t + t * t * t;
        if x < delta {
            low = t;
        } else {
            high = t;
        }
    }
    let t = (low + high) * 0.5;
    t * t * (3.0 - 2.0 * t)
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

        let primary = cx.theme().primary;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let off_track = cx.theme().switch;
        let knob_on = cx.theme().switch_thumb;
        let checked = self.checked;
        let small = self.small;
        let group = SharedString::from(format!("pebrel-sw-grp-{}", self.key));

        let track = div()
            .w(px(if small { 30.0 } else { 40.0 }))
            .h(px(if small { 17.0 } else { 22.0 }))
            .relative()
            .flex_shrink_0()
            .rounded(px(11.0))
            .border_1()
            .when(!self.disabled, |track| {
                track.group_hover(group.clone(), move |style| {
                    style.border_color(if checked { primary } else { muted })
                })
            });

        let paint = move |track: gpui::Div, t: f32| {
            let bg = off_track.blend(primary.opacity(t));
            let bd = border.blend(primary.opacity(t));
            track.bg(bg).border_color(bd).child(
                div()
                    .absolute()
                    .left(px(if small { 2.5 + 13.0 * t } else { 3.5 + 17.0 * t }))
                    .top(px(if small { 2.5 } else { 3.5 - 1.5 * t }))
                    .size(px(if small { 10.0 } else { 13.0 + 3.0 * t }))
                    .rounded_full()
                    .bg(muted.blend(knob_on.opacity(0.35 + 0.65 * t))),
            )
        };

        let track = if from == target {
            paint(track, target).into_any_element()
        } else {
            let anim_id = SharedString::from(format!("pebrel-sw-anim-{}-{}", self.key, epoch));
            track
                .with_animation(
                    anim_id,
                    Animation::new(Duration::from_millis(240)).with_easing(css_standard_ease),
                    move |track, delta| {
                        let current = from + (target - from) * delta;
                        position.set(current);
                        paint(track, current)
                    },
                )
                .into_any_element()
        };

        let btn_id = SharedString::from(format!("pebrel-sw-btn-{}", self.key));
        let button = Button::new(btn_id)
            .disabled(self.disabled)
            .custom(ButtonCustomVariant::new(cx))
            .w(px(if small { 34.0 } else { 44.0 }))
            .h(px(if small { 26.0 } else { 30.0 }))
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
        const DURATION: Duration = Duration::from_millis(240);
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
        let height = px(if self.compact { 26.0 } else { 30.0 });
        let radius = height / 2.0;
        let track_bg = if t.is_dark() {
            gpui::black().opacity(0.22)
        } else {
            t.foreground.opacity(0.055)
        };
        let thumb_bg = if t.is_dark() {
            gpui::white().opacity(0.12)
        } else {
            theme::raised_fill(cx)
        };
        let thumb_border = if t.is_dark() {
            gpui::white().opacity(0.12)
        } else {
            t.border.opacity(0.6)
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
                .flex_1()
                .min_w(px(46.0))
                .h(height)
                .px(px(if self.compact { 9.0 } else { 12.0 }))
                .rounded(radius)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(if self.compact { 12.0 } else { 12.5 }))
                .font_weight(if active {
                    FontWeight::MEDIUM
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
            .p(px(2.0))
            .rounded(radius + px(2.0))
            .border_1()
            .border_color(theme::settings_hairline(cx))
            .bg(track_bg)
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .h(height)
                    .child(indicator)
                    .children(buttons),
            )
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
            Animation::new(Duration::from_millis(180)).with_easing(css_standard_ease),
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
