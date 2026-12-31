use std::time::Instant;

use gpui::{
    div, prelude::*, px, relative, Context, Entity, FontWeight, KeyDownEvent, SharedString,
    Subscription, Window,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, TitleBar};

use crate::config::{AutoCopyMode, ConfigStore, ServiceInstance, ThemePreference};
use crate::event::{emit, AppEvent};
use crate::services::{
    language_display_name, translate_stream, StreamUpdate, SUPPORTED_LANGUAGES,
};
use crate::storage::history::HistoryStore;
use crate::system::{copy_to_clipboard, lang_detect, runtime, set_window_always_on_top, tts};
use crate::ui::theme::{
    accent_text, apply_theme, faint_ink, neutral_hover, pebrel_card, raised_fill, raised_shadow,
    recessed_surface, rgba_hsla, settings_hairline, settings_surfaces, TEXT_BODY, TEXT_BRAND,
    TEXT_LEAD, TEXT_META,
};
use crate::ui::widgets::{
    render_toast_layer, toast_info, toast_success, CopyFeedback,
};
use crate::ui::kbd_chip;

struct EngineResultCard {
    service: ServiceInstance,
    output: String,
    error: Option<String>,
    loading: bool,
    collapsed: bool,
    latency_ms: Option<u128>,
    copy_feedback: Entity<CopyFeedback>,
}

pub struct TranslateWindow {
    config: ConfigStore,
    history: HistoryStore,
    source_input: Entity<InputState>,
    source_copy: Entity<CopyFeedback>,
    source_lang: String,
    target_lang: String,
    effective_target: String,
    detected_lang: String,
    cards: Vec<EngineResultCard>,
    generation: u64,
    pinned: bool,
    render_markdown: bool,
    has_been_active: bool,
    is_speaking: bool,
    _subscriptions: Vec<Subscription>,
}

impl TranslateWindow {
    pub fn new(
        config: ConfigStore,
        history: HistoryStore,
        initial_text: String,
        auto_translate: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cfg = config.get();
        let cleaned = if cfg.delete_newline {
            clean_newlines(&initial_text)
        } else {
            initial_text
        };

        let source_input = cx.new(|cx| {
            InputState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder("输入要翻译的内容（Ctrl+Enter 翻译 · Esc 关闭）…")
                .default_value(cleaned.clone())
        });
        let source_copy = cx.new(|_| CopyFeedback::new());
        let source_copy_obs = cx.observe(&source_copy, |_, _, cx| cx.notify());

        let pinned = cfg.always_on_top;
        set_window_always_on_top(window, pinned);

        let input_sub = cx.subscribe_in(
            &source_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { secondary } = event {
                    if *secondary || this.config.get().enter_to_translate {
                        let txt = this.source_input.read(cx).value().to_string();
                        this.run_translation(txt, cx);
                    }
                }
            },
        );

        let activation_sub = cx.observe_window_activation(window, |this, window, _cx| {
            if window.is_window_active() {
                this.has_been_active = true;
            } else if this.has_been_active && !this.pinned && this.config.get().close_on_blur {
                tts::stop();
                window.remove_window();
            }
        });

        let cfg_for_appearance = config.clone();
        let appearance_sub = window.observe_window_appearance(move |window, cx| {
            let current = cfg_for_appearance.get();
            if current.theme == ThemePreference::System {
                apply_theme(current.theme, current.theme_preset, Some(window), cx);
            }
        });

        let mut this = Self {
            config,
            history,
            source_input,
            source_copy,
            source_lang: cfg.source_lang,
            target_lang: cfg.target_lang.clone(),
            effective_target: cfg.target_lang,
            detected_lang: String::new(),
            cards: Vec::new(),
            generation: 0,
            pinned,
            render_markdown: cfg.render_markdown,
            has_been_active: window.is_window_active(),
            is_speaking: false,
            _subscriptions: vec![input_sub, activation_sub, appearance_sub, source_copy_obs],
        };

        if auto_translate && !cleaned.trim().is_empty() {
            this.run_translation(cleaned, cx);
        }
        this
    }

    pub fn set_text(
        &mut self,
        text: String,
        auto_translate: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cfg = self.config.get();
        self.render_markdown = cfg.render_markdown;
        let cleaned = if cfg.delete_newline {
            clean_newlines(&text)
        } else {
            text
        };
        self.source_input.update(cx, |s, cx| {
            s.set_value(cleaned.clone(), window, cx);
        });
        if auto_translate && !cleaned.trim().is_empty() {
            self.run_translation(cleaned, cx);
        } else {
            self.cards.clear();
            self.detected_lang = if cleaned.trim().is_empty() {
                String::new()
            } else {
                lang_detect::detect_language(&cleaned).to_string()
            };
            cx.notify();
        }
    }

    fn run_translation(&mut self, text: String, cx: &mut Context<Self>) {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let cfg = self.config.get();
        self.generation = self.generation.wrapping_add(1);
        let current_gen = self.generation;

        let detected = lang_detect::detect_language(&trimmed).to_string();
        self.detected_lang = detected.clone();

        let effective_target = if self.source_lang == "auto" && self.target_lang == detected {
            cfg.second_lang.clone()
        } else {
            self.target_lang.clone()
        };
        self.effective_target = effective_target.clone();

        if cfg.auto_copy == AutoCopyMode::Source {
            let _ = copy_to_clipboard(&trimmed);
        }

        let enabled_services: Vec<ServiceInstance> = cfg
            .services
            .into_iter()
            .filter(|s| s.enabled)
            .collect();

        self.cards = enabled_services
            .iter()
            .cloned()
            .map(|service| {
                let copy_feedback = cx.new(|_| CopyFeedback::new());
                cx.observe(&copy_feedback, |_, _, cx| cx.notify()).detach();
                EngineResultCard {
                    service,
                    output: String::new(),
                    error: None,
                    loading: true,
                    collapsed: false,
                    latency_ms: None,
                    copy_feedback,
                }
            })
            .collect();
        cx.notify();

        for (idx, service) in enabled_services.into_iter().enumerate() {
            self.spawn_engine_task(
                idx,
                service,
                trimmed.clone(),
                self.source_lang.clone(),
                effective_target.clone(),
                detected.clone(),
                current_gen,
                cfg.history_enabled,
                cfg.auto_copy,
                cx,
            );
        }
    }

    fn retry_card(&mut self, idx: usize, cx: &mut Context<Self>) {
        let text = self.source_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(card) = self.cards.get_mut(idx) else {
            return;
        };
        let service = card.service.clone();
        card.loading = true;
        card.error = None;
        card.output.clear();
        card.latency_ms = None;
        cx.notify();

        let cfg = self.config.get();
        let current_gen = self.generation;
        self.spawn_engine_task(
            idx,
            service,
            text,
            self.source_lang.clone(),
            self.effective_target.clone(),
            self.detected_lang.clone(),
            current_gen,
            cfg.history_enabled,
            cfg.auto_copy,
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_engine_task(
        &self,
        idx: usize,
        service: ServiceInstance,
        source_text: String,
        from_lang: String,
        to_lang: String,
        detected_lang: String,
        current_gen: u64,
        save_history: bool,
        auto_copy: AutoCopyMode,
        cx: &mut Context<Self>,
    ) {
        let (tx, rx) = async_channel::unbounded();
        let service_clone = service.clone();
        let text_clone = source_text.clone();
        let from_clone = from_lang.clone();
        let to_clone = to_lang.clone();
        let detected_clone = detected_lang.clone();
        let started = Instant::now();

        runtime().spawn(async move {
            translate_stream(
                service_clone,
                text_clone,
                from_clone,
                to_clone,
                detected_clone,
                tx,
            )
            .await;
        });

        let history = self.history.clone();
        let service_name = service.name.clone();

        cx.spawn(async move |this, cx| {
            while let Ok(update) = rx.recv().await {
                let should_stop = matches!(update, StreamUpdate::Done(_) | StreamUpdate::Error(_));
                let elapsed = started.elapsed().as_millis();
                let _ = this.update(cx, |this, cx| {
                    if this.generation != current_gen {
                        return;
                    }
                    if let Some(card) = this.cards.get_mut(idx) {
                        match &update {
                            StreamUpdate::Chunk(partial) => {
                                card.output = partial.clone();
                                card.error = None;
                            }
                            StreamUpdate::Done(final_text) => {
                                card.output = final_text.clone();
                                card.loading = false;
                                card.error = None;
                                card.latency_ms = Some(elapsed);
                                if save_history && !final_text.is_empty() {
                                    let _ = history.insert(
                                        &source_text,
                                        final_text,
                                        &detected_lang,
                                        &to_lang,
                                        &service_name,
                                    );
                                }
                                if idx == 0 {
                                    match auto_copy {
                                        AutoCopyMode::Target => {
                                            let _ = copy_to_clipboard(final_text);
                                        }
                                        AutoCopyMode::SourceAndTarget => {
                                            let _ = copy_to_clipboard(&format!(
                                                "{}\n\n{}",
                                                source_text, final_text
                                            ));
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            StreamUpdate::Error(err) => {
                                card.loading = false;
                                card.error = Some(err.clone());
                                card.latency_ms = Some(elapsed);
                            }
                        }
                    }
                    cx.notify();
                });
                if should_stop {
                    break;
                }
            }
            Ok::<_, anyhow::Error>(())
        })
        .detach();
    }

    fn copy_card_result(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(card) = self.cards.get(idx) {
            if !card.output.is_empty() {
                let text = card.output.clone();
                let svc_name = card.service.name.clone();
                let feedback = card.copy_feedback.clone();
                if copy_to_clipboard(&text).is_ok() {
                    feedback.update(cx, |fb, cx| fb.mark_copied(cx));
                    toast_success(window, cx, format!("已复制「{}」译文", svc_name));
                }
            }
        }
    }

    fn cycle_source_lang(&mut self, cx: &mut Context<Self>) {
        let pos = SUPPORTED_LANGUAGES
            .iter()
            .position(|(c, _)| *c == self.source_lang)
            .unwrap_or(0);
        let next = (pos + 1) % SUPPORTED_LANGUAGES.len();
        self.source_lang = SUPPORTED_LANGUAGES[next].0.to_string();
        let text = self.source_input.read(cx).value().to_string();
        if !text.trim().is_empty() {
            self.run_translation(text, cx);
        } else {
            cx.notify();
        }
    }

    fn cycle_target_lang(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<&str> = SUPPORTED_LANGUAGES
            .iter()
            .map(|(c, _)| *c)
            .filter(|c| *c != "auto")
            .collect();
        let pos = targets
            .iter()
            .position(|c| *c == self.target_lang)
            .unwrap_or(0);
        let next = (pos + 1) % targets.len();
        self.target_lang = targets[next].to_string();
        let text = self.source_input.read(cx).value().to_string();
        if !text.trim().is_empty() {
            self.run_translation(text, cx);
        } else {
            cx.notify();
        }
    }

    fn swap_languages(&mut self, cx: &mut Context<Self>) {
        if self.source_lang != "auto" {
            std::mem::swap(&mut self.source_lang, &mut self.target_lang);
        } else if !self.detected_lang.is_empty() && self.detected_lang != self.target_lang {
            self.target_lang = self.detected_lang.clone();
        } else {
            let cfg = self.config.get();
            self.target_lang = if self.target_lang == cfg.target_lang {
                cfg.second_lang
            } else {
                cfg.target_lang
            };
        }
        let text = self.source_input.read(cx).value().to_string();
        if !text.trim().is_empty() {
            self.run_translation(text, cx);
        } else {
            cx.notify();
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;

        // Esc closes unpinned popup immediately
        if key == "escape" && !self.pinned {
            tts::stop();
            window.remove_window();
            return;
        }

        // Ctrl+, / Cmd+, opens Settings (`settings.md › Best practices`)
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key == "," {
            emit(AppEvent::OpenConfig);
            return;
        }

        // Ctrl+Shift+S swaps languages
        if (mods.control || mods.platform) && mods.shift && key.eq_ignore_ascii_case("s") {
            self.swap_languages(cx);
            toast_info(window, cx, "已互换源语言与目标语言");
            return;
        }

        // Ctrl+Shift+C copies primary (first) translation result
        if (mods.control || mods.platform) && mods.shift && key.eq_ignore_ascii_case("c") {
            if !self.cards.is_empty() {
                self.copy_card_result(0, window, cx);
            }
            return;
        }

        // Ctrl+L clears source & results and focuses input for immediate typing
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key.eq_ignore_ascii_case("l") {
            tts::stop();
            self.is_speaking = false;
            self.source_input.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.focus(window, cx);
            });
            self.cards.clear();
            self.detected_lang.clear();
            cx.notify();
            return;
        }

        // Ctrl+P toggles window always-on-top pin
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key.eq_ignore_ascii_case("p") {
            self.pinned = !self.pinned;
            set_window_always_on_top(window, self.pinned);
            toast_info(
                window,
                cx,
                if self.pinned {
                    "浮窗已置顶"
                } else {
                    "已取消置顶"
                },
            );
            cx.notify();
            return;
        }

        // Ctrl+1..9 copies the N-th translation result directly
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key.len() == 1 {
            if let Some(digit) = key.chars().next().and_then(|c| c.to_digit(10)) {
                if (1..=9).contains(&digit) {
                    let idx = (digit - 1) as usize;
                    if idx < self.cards.len() {
                        self.copy_card_result(idx, window, cx);
                    }
                }
            }
        }
    }
}

fn clean_newlines(s: &str) -> String {
    s.replace("-\r\n", "")
        .replace("-\n", "")
        .replace("\r\n", " ")
        .replace('\n', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Render for TranslateWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (_sidebar_bg, canvas_bg) = settings_surfaces(cx);
        let hairline = settings_hairline(cx);
        let faint = faint_ink(cx);
        let hover_bg = neutral_hover(cx);
        let accent_fg = accent_text(cx);
        let is_dark = cx.theme().is_dark();
        let active_pill_bg = colors.primary.opacity(if is_dark { 0.20 } else { 0.12 });
        let lang_strip_bg = if is_dark {
            rgba_hsla([118, 118, 128, 56])
        } else {
            rgba_hsla([118, 118, 128, 28])
        };

        let detected_label = if self.detected_lang.is_empty() {
            None
        } else {
            Some(language_display_name(&self.detected_lang))
        };
        let target_tts_lang = self.effective_target.clone();
        let auto_switched_target = self.source_lang == "auto"
            && !self.detected_lang.is_empty()
            && self.effective_target != self.target_lang;

        let source_copied = self.source_copy.read(cx).is_copied();
        let render_md = self.render_markdown;
        let source_val = self.source_input.read(cx).value();
        let source_chars = source_val.trim().chars().count();
        let has_source = source_chars > 0;
        let tile_bg = raised_fill(cx);
        let tile_shadow = raised_shadow(cx);

        // Pre-build result cards with `window` so native Markdown TextView can initialize cleanly
        let mut result_cards = Vec::with_capacity(self.cards.len());
        for (idx, card) in self.cards.iter().enumerate() {
            let out_for_tts = card.output.clone();
            let tts_lang = target_tts_lang.clone();
            let is_copied = card.copy_feedback.read(cx).is_copied();
            let char_count = card.output.chars().count();
            let model_tag = if card.service.kind.is_ai() && !card.service.model.is_empty() {
                Some(card.service.model.clone())
            } else {
                None
            };

            let meta_line = {
                let mut parts: Vec<String> = Vec::new();
                if card.service.kind.is_ai() {
                    if let Some(m) = &model_tag {
                        parts.push(m.clone());
                    } else {
                        parts.push("AI".to_string());
                    }
                }
                if !card.loading {
                    if let Some(ms) = card.latency_ms {
                        parts.push(format!("{}ms", ms));
                    }
                }
                parts.join(" · ")
            };

            let body_el = if let Some(err) = &card.error {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(colors.danger.opacity(0.10))
                    .border_1()
                    .border_color(colors.danger.opacity(0.28))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(
                                Icon::new(IconName::CircleX)
                                    .size(px(14.0))
                                    .text_color(colors.danger),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(TEXT_META))
                                    .text_color(colors.danger)
                                    .child(err.clone()),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("retry-card-{}", idx)))
                            .xsmall()
                            .ghost()
                            .icon(IconName::Redo2)
                            .label("重试")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.retry_card(idx, cx);
                            })),
                    )
                    .into_any_element()
            } else if card.output.is_empty() && card.loading {
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .py(px(4.0))
                    .text_size(px(TEXT_BODY))
                    .text_color(colors.muted_foreground)
                    .child(
                        Icon::new(IconName::LoaderCircle)
                            .size(px(14.0))
                            .text_color(accent_fg),
                    )
                    .child("正在请求翻译…")
                    .into_any_element()
            } else if render_md {
                let md_id = SharedString::from(format!("tr-md-{}-{}", self.generation, idx));
                div()
                    .w_full()
                    .text_size(px(TEXT_LEAD))
                    .line_height(relative(1.65))
                    .child(
                        TextView::markdown(md_id, card.output.clone(), window, cx)
                            .selectable(true),
                    )
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .text_size(px(TEXT_LEAD))
                    .line_height(relative(1.65))
                    .text_color(colors.foreground)
                    .child(card.output.clone())
                    .into_any_element()
            };

            let is_primary_card = idx == 0 && card.error.is_none() && !card.output.is_empty();
            let card_el = pebrel_card(cx)
                .overflow_hidden()
                // Subtle leading accent marker on the primary result card (signature focal cue)
                .when(is_primary_card, |el| {
                    el.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(10.0))
                            .bottom(px(10.0))
                            .w(px(2.5))
                            .rounded_full()
                            .bg(colors.primary),
                    )
                })
                // Clean Typographic Card Header (zero decorative pills or static dots)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(16.0))
                        .py(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .when(card.error.is_some(), |el| {
                                    el.child(
                                        Icon::new(IconName::CircleX)
                                            .size(px(14.0))
                                            .text_color(colors.danger),
                                    )
                                })
                                .when(card.loading && card.error.is_none(), |el| {
                                    el.child(
                                        Icon::new(IconName::LoaderCircle)
                                            .size(px(14.0))
                                            .text_color(accent_fg),
                                    )
                                })
                                .child(
                                    div()
                                        .text_size(px(TEXT_BODY))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(colors.foreground)
                                        .child(card.service.name.clone()),
                                )
                                .when(!meta_line.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_size(px(TEXT_META))
                                            .text_color(faint)
                                            .child(meta_line),
                                    )
                                })
                                .when(card.loading, |el| {
                                    el.child(
                                        div()
                                            .text_size(px(TEXT_META))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(accent_fg)
                                            .child("生成中…"),
                                    )
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("collapse-{}", idx)))
                                .xsmall()
                                .ghost()
                                .icon(if card.collapsed {
                                    IconName::ChevronRight
                                } else {
                                    IconName::ChevronDown
                                })
                                .tooltip(if card.collapsed { "展开结果" } else { "收起结果" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(c) = this.cards.get_mut(idx) {
                                        c.collapsed = !c.collapsed;
                                        cx.notify();
                                    }
                                })),
                        ),
                )
                // Card Body + Clean Airy Action Bar (single hairline)
                .when(!card.collapsed, |el| {
                    el.child(div().h(px(1.0)).mx(px(16.0)).bg(hairline))
                        .child(div().px(px(16.0)).pt(px(12.0)).pb(px(10.0)).child(body_el))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(12.0))
                                .pb(px(8.0))
                                .pt(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "tts-res-{}",
                                                idx
                                            )))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Bell)
                                            .label("朗读")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                if !out_for_tts.is_empty() {
                                                    tts::speak(&out_for_tts, &tts_lang);
                                                    this.is_speaking = true;
                                                    toast_info(window, cx, "正在朗读译文");
                                                    cx.notify();
                                                }
                                            })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "copy-res-{}",
                                                idx
                                            )))
                                            .xsmall()
                                            .ghost()
                                            .icon(
                                                Icon::new(if is_copied {
                                                    IconName::Check
                                                } else {
                                                    IconName::Copy
                                                })
                                                .text_color(if is_copied {
                                                    colors.success
                                                } else {
                                                    colors.muted_foreground
                                                }),
                                            )
                                            .label(if is_copied { "已复制" } else { "复制" })
                                            .tooltip(format!("复制译文 (Ctrl+{})", idx + 1))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.copy_card_result(idx, window, cx);
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .when(char_count > 0, |el| {
                                            el.child(
                                                div()
                                                    .text_size(px(TEXT_META))
                                                    .text_color(faint)
                                                    .child(format!("{} 字", char_count)),
                                            )
                                        })
                                        .when(idx < 9, |el| {
                                            el.child(kbd_chip(
                                                format!("Ctrl+{}", idx + 1),
                                                false,
                                                cx,
                                            ))
                                        }),
                                ),
                        )
                });
            result_cards.push(card_el);
        }

        div()
            .id("translate-window-root")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(canvas_bg)
            .text_color(colors.foreground)
            .on_key_down(cx.listener(Self::handle_key_down))
            // Apple HIG Integrated Frameless Title Bar
            .child(
                TitleBar::new()
                    .h(px(40.0))
                    .bg(canvas_bg)
                    .border_b_1()
                    .border_color(hairline)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .pr(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(TEXT_BRAND))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(colors.foreground)
                                            .child("Pot GPUI"),
                                    )
                                    .when_some(detected_label, |el, lang| {
                                        el.child(
                                            div()
                                                .text_size(px(TEXT_META))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(accent_fg)
                                                .child(format!("· {}", lang)),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .when(self.is_speaking, |el| {
                                        el.child(
                                            Button::new("stop-tts-btn")
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Close)
                                                .label("停止朗读")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    tts::stop();
                                                    this.is_speaking = false;
                                                    toast_info(window, cx, "已停止朗读");
                                                    cx.notify();
                                                })),
                                        )
                                    })
                                    .child(
                                        div()
                                            .rounded(px(7.0))
                                            .when(render_md, |d| d.bg(active_pill_bg))
                                            .child(
                                                Button::new("toggle-md-btn")
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(
                                                        Icon::new(if render_md {
                                                            IconName::BookOpen
                                                        } else {
                                                            IconName::File
                                                        })
                                                        .text_color(if render_md {
                                                            accent_fg
                                                        } else {
                                                            colors.muted_foreground
                                                        }),
                                                    )
                                                    .tooltip(if render_md {
                                                        "当前：Markdown 原生渲染（点击切换纯文本）"
                                                    } else {
                                                        "当前：纯文本视图（点击切换 Markdown 渲染）"
                                                    })
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.render_markdown = !this.render_markdown;
                                                        let md = this.render_markdown;
                                                        this.config.update(|c| c.render_markdown = md);
                                                        toast_info(
                                                            window,
                                                            cx,
                                                            if md {
                                                                "已切换为原生 Markdown 渲染"
                                                            } else {
                                                                "已切换为纯文本显示"
                                                            },
                                                        );
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .child(
                                        Button::new("quick-ocr-btn")
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Frame)
                                            .tooltip("框选截图 OCR 翻译")
                                            .on_click(|_, _, _| {
                                                emit(AppEvent::OcrTranslate {
                                                    translate_after: true,
                                                });
                                            }),
                                    )
                                    .child(
                                        div()
                                            .rounded(px(7.0))
                                            .when(self.pinned, |d| d.bg(active_pill_bg))
                                            .child(
                                                Button::new("pin-window-btn")
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(
                                                        Icon::new(if self.pinned {
                                                            IconName::Star
                                                        } else {
                                                            IconName::StarOff
                                                        })
                                                        .text_color(if self.pinned {
                                                            accent_fg
                                                        } else {
                                                            colors.muted_foreground
                                                        }),
                                                    )
                                                    .tooltip(if self.pinned {
                                                        "已置顶 (Ctrl+P 取消)"
                                                    } else {
                                                        "置顶窗口 (Ctrl+P)"
                                                    })
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.pinned = !this.pinned;
                                                        set_window_always_on_top(window, this.pinned);
                                                        toast_info(
                                                            window,
                                                            cx,
                                                            if this.pinned {
                                                                "浮窗已置顶"
                                                            } else {
                                                                "已取消置顶"
                                                            },
                                                        );
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .child(
                                        Button::new("open-settings-btn")
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Settings)
                                            .tooltip("偏好设置 (Ctrl+,)")
                                            .on_click(|_, _, _| emit(AppEvent::OpenConfig)),
                                    ),
                            ),
                    ),
            )
            // Body Content
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .p(px(14.0))
                    .gap(px(10.0))
                    // Quiet Recessed Source Workspace (lets elevated translation cards lead visually)
                    .child(
                        recessed_surface(cx)
                            .overflow_hidden()
                            .child(
                                div()
                                    .px(px(12.0))
                                    .pt(px(10.0))
                                    .pb(px(6.0))
                                    .child(
                                        Input::new(&self.source_input)
                                            .appearance(false)
                                            .focus_bordered(false),
                                    ),
                            )
                            .child(div().h(px(1.0)).mx(px(12.0)).bg(hairline))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .when(has_source, |el| {
                                                el.child(
                                                    Button::new("src-speak")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(IconName::Bell)
                                                        .tooltip("朗读原文")
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            let txt = this
                                                                .source_input
                                                                .read(cx)
                                                                .value()
                                                                .to_string();
                                                            if !txt.trim().is_empty() {
                                                                let lang = if this.source_lang != "auto"
                                                                {
                                                                    this.source_lang.clone()
                                                                } else if !this.detected_lang.is_empty()
                                                                {
                                                                    this.detected_lang.clone()
                                                                } else {
                                                                    lang_detect::detect_language(&txt)
                                                                        .to_string()
                                                                };
                                                                tts::speak(&txt, &lang);
                                                                this.is_speaking = true;
                                                                toast_info(window, cx, "正在朗读原文");
                                                                cx.notify();
                                                            }
                                                        })),
                                                )
                                                .child(
                                                    Button::new("src-copy")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(
                                                            Icon::new(if source_copied {
                                                                IconName::Check
                                                            } else {
                                                                IconName::Copy
                                                            })
                                                            .text_color(if source_copied {
                                                                colors.success
                                                            } else {
                                                                colors.muted_foreground
                                                            }),
                                                        )
                                                        .tooltip("复制原文")
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            let txt = this
                                                                .source_input
                                                                .read(cx)
                                                                .value()
                                                                .to_string();
                                                            if !txt.trim().is_empty()
                                                                && copy_to_clipboard(&txt).is_ok()
                                                            {
                                                                this.source_copy
                                                                    .update(cx, |fb, cx| fb.mark_copied(cx));
                                                                toast_success(window, cx, "已复制原文");
                                                            }
                                                        })),
                                                )
                                                .child(
                                                    Button::new("src-newline")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(IconName::Replace)
                                                        .label("去换行")
                                                        .tooltip("移除 PDF 断行与连字符并重新翻译")
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            let txt = this
                                                                .source_input
                                                                .read(cx)
                                                                .value()
                                                                .to_string();
                                                            let cleaned = clean_newlines(&txt);
                                                            this.source_input.update(cx, |s, cx| {
                                                                s.set_value(
                                                                    cleaned.clone(),
                                                                    window,
                                                                    cx,
                                                                );
                                                            });
                                                            this.run_translation(cleaned, cx);
                                                        })),
                                                )
                                                .child(
                                                    Button::new("src-clear")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(IconName::Delete)
                                                        .tooltip("清空 (Ctrl+L)")
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            tts::stop();
                                                            this.is_speaking = false;
                                                            this.source_input.update(cx, |s, cx| {
                                                                s.set_value("", window, cx);
                                                                s.focus(window, cx);
                                                            });
                                                            this.cards.clear();
                                                            this.detected_lang.clear();
                                                            cx.notify();
                                                        })),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .when(has_source, |el| {
                                                el.child(
                                                    div()
                                                        .text_size(px(TEXT_META))
                                                        .text_color(faint)
                                                        .child(format!("{} 字", source_chars)),
                                                )
                                            })
                                            .child(
                                                Button::new("do-translate")
                                                    .small()
                                                    .primary()
                                                    .label("翻译")
                                                    .tooltip("翻译 (Ctrl+Enter)")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let txt = this
                                                            .source_input
                                                            .read(cx)
                                                            .value()
                                                            .to_string();
                                                        this.run_translation(txt, cx);
                                                    })),
                                            ),
                                    ),
                            ),
                    )
                    // Signature Tactile Language Switcher (elevated Apple-style selector tiles + circular swap)
                    .child(
                        div()
                            .w_full()
                            .p(px(3.5))
                            .rounded(px(11.0))
                            .bg(lang_strip_bg)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("src-lang-pill")
                                            .flex_1()
                                            .h(px(30.0))
                                            .px(px(10.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(5.0))
                                            .rounded(px(8.0))
                                            .bg(tile_bg)
                                            .when(!is_dark, |el| el.shadow(tile_shadow.clone()))
                                            .when(is_dark, |el| {
                                                el.border_1().border_color(gpui::white().opacity(0.08))
                                            })
                                            .cursor_pointer()
                                            .text_size(px(TEXT_BODY))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(colors.foreground)
                                            .hover(move |s| s.bg(tile_bg.blend(hover_bg)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cycle_source_lang(cx);
                                            }))
                                            .child(language_display_name(&self.source_lang))
                                            .child(
                                                Icon::new(IconName::ChevronsUpDown)
                                                    .size(px(12.0))
                                                    .text_color(faint),
                                            ),
                                    )
                                    .child(
                                        Button::new("swap-lang-btn")
                                            .small()
                                            .ghost()
                                            .label("⇄")
                                            .tooltip("互换语言 (Ctrl+Shift+S)")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.swap_languages(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("tgt-lang-pill")
                                            .flex_1()
                                            .h(px(30.0))
                                            .px(px(10.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(5.0))
                                            .rounded(px(8.0))
                                            .bg(tile_bg)
                                            .when(!is_dark, |el| el.shadow(tile_shadow))
                                            .when(is_dark, |el| {
                                                el.border_1().border_color(gpui::white().opacity(0.08))
                                            })
                                            .cursor_pointer()
                                            .text_size(px(TEXT_BODY))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(colors.foreground)
                                            .hover(move |s| s.bg(tile_bg.blend(hover_bg)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cycle_target_lang(cx);
                                            }))
                                            .child(language_display_name(&self.target_lang))
                                            .when(auto_switched_target, |el| {
                                                el.child(
                                                    div()
                                                        .text_size(px(TEXT_META))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(accent_fg)
                                                        .child(format!(
                                                            "→ {}",
                                                            language_display_name(
                                                                &self.effective_target
                                                            )
                                                        )),
                                                )
                                            })
                                            .child(
                                                Icon::new(IconName::ChevronsUpDown)
                                                    .size(px(12.0))
                                                    .text_color(faint),
                                            ),
                                    ),
                            ),
                    )
                    // Scrollable Streaming Results Area
                    .child(
                        div()
                            .id("results-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .pb(px(10.0))
                            .when(result_cards.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .justify_center()
                                        .py(px(44.0))
                                        .gap(px(12.0))
                                        .child(
                                            Icon::new(IconName::Globe)
                                                .size(px(24.0))
                                                .text_color(faint),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(TEXT_BODY))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(colors.foreground)
                                                .child("输入任意文本，即刻获得多引擎流式译文"),
                                        )
                                        .child(
                                            Button::new("empty-ocr-btn")
                                                .small()
                                                .ghost()
                                                .icon(IconName::Frame)
                                                .label("截图 OCR 翻译")
                                                .on_click(|_, _, _| {
                                                    emit(AppEvent::OcrTranslate {
                                                        translate_after: true,
                                                    });
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(TEXT_META))
                                                .text_color(faint)
                                                .child("Ctrl+Enter 翻译 · Ctrl+Shift+C 复制首译 · Esc 关闭"),
                                        ),
                                )
                            })
                            .children(result_cards),
                    ),
            )
            // Pebrel Bottom-Right Floating Toast Layer
            .children(render_toast_layer(window, cx))
    }
}
