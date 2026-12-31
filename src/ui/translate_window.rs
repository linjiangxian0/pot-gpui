use gpui::{div, prelude::*, px, Context, Entity, SharedString, Subscription, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Sizable as _};

use crate::config::{AutoCopyMode, ConfigStore, ServiceInstance};
use crate::event::{emit, AppEvent};
use crate::services::{
    language_display_name, translate_stream, StreamUpdate, SUPPORTED_LANGUAGES,
};
use crate::storage::history::HistoryStore;
use crate::system::{copy_to_clipboard, lang_detect, runtime, set_window_always_on_top, tts};
use crate::ui::badge;

#[derive(Debug, Clone)]
struct EngineResultCard {
    service: ServiceInstance,
    output: String,
    error: Option<String>,
    loading: bool,
    collapsed: bool,
}

pub struct TranslateWindow {
    config: ConfigStore,
    history: HistoryStore,
    source_input: Entity<InputState>,
    source_lang: String,
    target_lang: String,
    effective_target: String,
    detected_lang: String,
    cards: Vec<EngineResultCard>,
    generation: u64,
    copied_hint: Option<String>,
    pinned: bool,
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
                .placeholder("输入要翻译的内容（Ctrl+Enter 快捷翻译）…")
                .default_value(cleaned.clone())
        });

        let pinned = cfg.always_on_top;
        set_window_always_on_top(window, pinned);

        // Subscribe to Enter / Ctrl+Enter inside source_input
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

        // Enforce real `close_on_blur` when not pinned
        let activation_sub = cx.observe_window_activation(window, |this, window, _cx| {
            if window.is_window_active() {
                this.has_been_active = true;
            } else if this.has_been_active && !this.pinned && this.config.get().close_on_blur {
                tts::stop();
                window.remove_window();
            }
        });

        let mut this = Self {
            config,
            history,
            source_input,
            source_lang: cfg.source_lang,
            target_lang: cfg.target_lang.clone(),
            effective_target: cfg.target_lang,
            detected_lang: String::new(),
            cards: Vec::new(),
            generation: 0,
            copied_hint: None,
            pinned,
            has_been_active: window.is_window_active(),
            is_speaking: false,
            _subscriptions: vec![input_sub, activation_sub],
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
            .map(|service| EngineResultCard {
                service,
                output: String::new(),
                error: None,
                loading: true,
                collapsed: false,
            })
            .collect();
        cx.notify();

        for (idx, service) in enabled_services.into_iter().enumerate() {
            let (tx, rx) = async_channel::unbounded();
            let text_clone = trimmed.clone();
            let from_clone = self.source_lang.clone();
            let to_clone = effective_target.clone();
            let detected_clone = detected.clone();
            let service_clone = service.clone();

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
            let save_history = cfg.history_enabled;
            let auto_copy = cfg.auto_copy;
            let source_for_hist = trimmed.clone();
            let detected_for_hist = detected.clone();
            let target_for_hist = effective_target.clone();
            let service_name = service.name.clone();

            cx.spawn(async move |this, cx| {
                while let Ok(update) = rx.recv().await {
                    let should_stop = matches!(update, StreamUpdate::Done(_) | StreamUpdate::Error(_));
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
                                    if save_history && !final_text.is_empty() {
                                        let _ = history.insert(
                                            &source_for_hist,
                                            final_text,
                                            &detected_for_hist,
                                            &target_for_hist,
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
                                                    source_for_hist, final_text
                                                ));
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                StreamUpdate::Error(err) => {
                                    card.loading = false;
                                    card.error = Some(err.clone());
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let detected_label = if self.detected_lang.is_empty() {
            None
        } else {
            Some(language_display_name(&self.detected_lang))
        };
        let target_tts_lang = self.effective_target.clone();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.foreground)
            .p(px(12.0))
            .gap(px(10.0))
            // Compact Top Bar
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().text_sm().child("Pot GPUI"))
                            .when_some(self.copied_hint.clone(), |el, hint| {
                                el.child(badge(hint, true, cx))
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
                                        .small()
                                        .ghost()
                                        .label("停止朗读")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            tts::stop();
                                            this.is_speaking = false;
                                            this.copied_hint = None;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("quick-ocr-btn")
                                    .small()
                                    .ghost()
                                    .label("框选 OCR")
                                    .on_click(|_, _, _| {
                                        emit(AppEvent::OcrTranslate {
                                            translate_after: true,
                                        });
                                    }),
                            )
                            .child(
                                Button::new("pin-window-btn")
                                    .small()
                                    .when(self.pinned, |b| b.primary())
                                    .when(!self.pinned, |b| b.ghost())
                                    .label(if self.pinned { "已置顶" } else { "置顶" })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.pinned = !this.pinned;
                                        set_window_always_on_top(window, this.pinned);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("open-settings-btn")
                                    .small()
                                    .ghost()
                                    .label("设置")
                                    .on_click(|_, _, _| emit(AppEvent::OpenConfig)),
                            ),
                    ),
            )
            // Source Input Card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(px(12.0))
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .child(div().p(px(10.0)).child(Input::new(&self.source_input).appearance(false)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(10.0))
                            .py(px(6.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        Button::new("src-speak")
                                            .small()
                                            .ghost()
                                            .label("朗读")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let txt = this.source_input.read(cx).value().to_string();
                                                if !txt.trim().is_empty() {
                                                    let lang = if this.source_lang != "auto" {
                                                        this.source_lang.clone()
                                                    } else if !this.detected_lang.is_empty() {
                                                        this.detected_lang.clone()
                                                    } else {
                                                        lang_detect::detect_language(&txt).to_string()
                                                    };
                                                    tts::speak(&txt, &lang);
                                                    this.is_speaking = true;
                                                    this.copied_hint = Some("正在朗读原文".to_string());
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new("src-copy")
                                            .small()
                                            .ghost()
                                            .label("复制")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let txt = this.source_input.read(cx).value().to_string();
                                                let _ = copy_to_clipboard(&txt);
                                                this.copied_hint = Some("已复制原文".to_string());
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("src-newline")
                                            .small()
                                            .ghost()
                                            .label("去换行")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                let txt = this.source_input.read(cx).value().to_string();
                                                let cleaned = clean_newlines(&txt);
                                                this.source_input.update(cx, |s, cx| {
                                                    s.set_value(cleaned.clone(), window, cx);
                                                });
                                                this.run_translation(cleaned, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("src-clear")
                                            .small()
                                            .ghost()
                                            .label("清空")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                tts::stop();
                                                this.is_speaking = false;
                                                this.source_input.update(cx, |s, cx| {
                                                    s.set_value("", window, cx);
                                                });
                                                this.cards.clear();
                                                this.detected_lang.clear();
                                                cx.notify();
                                            })),
                                    )
                                    .when_some(detected_label, |el, lang| {
                                        el.child(badge(lang, true, cx))
                                    }),
                            )
                            .child(
                                Button::new("do-translate")
                                    .small()
                                    .primary()
                                    .label("翻译")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let txt = this.source_input.read(cx).value().to_string();
                                        this.run_translation(txt, cx);
                                    })),
                            ),
                    ),
            )
            // Language Bar
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(10.0))
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        Button::new("src-lang-btn")
                            .small()
                            .ghost()
                            .label(language_display_name(&self.source_lang))
                            .on_click(cx.listener(|this, _, _, cx| this.cycle_source_lang(cx))),
                    )
                    .child(
                        Button::new("swap-lang-btn")
                            .small()
                            .ghost()
                            .label("⇄")
                            .on_click(cx.listener(|this, _, _, cx| this.swap_languages(cx))),
                    )
                    .child(
                        Button::new("tgt-lang-btn")
                            .small()
                            .ghost()
                            .label(language_display_name(&self.target_lang))
                            .on_click(cx.listener(|this, _, _, cx| this.cycle_target_lang(cx))),
                    ),
            )
            // Concurrent Streaming Result Cards
            .child(
                div()
                    .id("results-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(self.cards.iter().enumerate().map(|(idx, card)| {
                        let out_for_copy = card.output.clone();
                        let out_for_tts = card.output.clone();
                        let tts_lang = target_tts_lang.clone();
                        let model_tag = if card.service.kind.is_ai() && !card.service.model.is_empty()
                        {
                            Some(card.service.model.clone())
                        } else {
                            None
                        };

                        div()
                            .flex()
                            .flex_col()
                            .rounded(px(12.0))
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .overflow_hidden()
                            // Card header
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .bg(theme.secondary.opacity(0.6))
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .child(card.service.name.clone()),
                                            )
                                            .when(card.service.kind.is_ai(), |el| {
                                                el.child(badge("AI", true, cx))
                                            })
                                            .when_some(model_tag, |el, m| {
                                                el.child(badge(m, false, cx))
                                            })
                                            .when(card.loading, |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.primary)
                                                        .child("生成中…"),
                                                )
                                            }),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("collapse-{}", idx)))
                                            .small()
                                            .ghost()
                                            .label(if card.collapsed { "展开" } else { "收起" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(c) = this.cards.get_mut(idx) {
                                                    c.collapsed = !c.collapsed;
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            )
                            // Card body
                            .when(!card.collapsed, |el| {
                                el.child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(10.0))
                                        .text_sm()
                                        .child(if let Some(err) = &card.error {
                                            div()
                                                .p(px(8.0))
                                                .rounded(px(8.0))
                                                .bg(theme.danger.opacity(0.1))
                                                .border_1()
                                                .border_color(theme.danger.opacity(0.3))
                                                .text_color(theme.danger)
                                                .text_xs()
                                                .child(err.clone())
                                        } else if card.output.is_empty() && card.loading {
                                            div()
                                                .text_color(theme.muted_foreground)
                                                .child("正在请求翻译…")
                                        } else {
                                            div().child(card.output.clone())
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .border_t_1()
                                        .border_color(theme.border)
                                        .child(
                                            Button::new(SharedString::from(format!("tts-res-{}", idx)))
                                                .small()
                                                .ghost()
                                                .label("朗读")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if !out_for_tts.is_empty() {
                                                        tts::speak(&out_for_tts, &tts_lang);
                                                        this.is_speaking = true;
                                                        this.copied_hint = Some("正在朗读译文".to_string());
                                                        cx.notify();
                                                    }
                                                })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!("copy-res-{}", idx)))
                                                .small()
                                                .ghost()
                                                .label("复制译文")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if !out_for_copy.is_empty() {
                                                        let _ = copy_to_clipboard(&out_for_copy);
                                                        this.copied_hint = Some("已复制译文".to_string());
                                                        cx.notify();
                                                    }
                                                })),
                                        ),
                                )
                            })
                    })),
            )
    }
}
