use gpui::{div, prelude::*, px, Context, Entity, FontWeight, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _};

use crate::config::presets::{
    build_prompt_pair, AiProviderPreset, GEMINI_SUGGESTED_MODELS, OLLAMA_SUGGESTED_MODELS,
    OPENAI_PRESETS, PROMPT_STYLES,
};
use crate::config::{ConfigStore, ServiceInstance, ServiceKind};
use crate::services::{fetch_models, test_service_connection};
use crate::system::{open_url, runtime};
use crate::ui::theme::{
    accent_text, apply_selected_surface, faint_ink, neutral_hover, pebrel_card, recessed_surface,
    settings_hairline, TEXT_BODY, TEXT_LEAD, TEXT_META,
};
use crate::ui::widgets::{PebrelSwitch, SegmentedControl, UiButton};

#[derive(Debug, Clone)]
enum TestStatus {
    Idle,
    Testing,
    Success { preview: String, latency_ms: u128 },
    Failed(String),
}

pub struct AiSetupPanel {
    config: ConfigStore,
    editing_id: Option<String>,
    kind: ServiceKind,
    provider_id: String,
    stream: bool,
    prompt_style: String,
    show_advanced: bool,

    name_input: Entity<InputState>,
    api_key_input: Entity<InputState>,
    endpoint_input: Entity<InputState>,
    model_input: Entity<InputState>,
    model_filter_input: Entity<InputState>,

    fetched_models: Vec<String>,
    is_fetching_models: bool,
    fetch_notice: Option<String>,
    test_status: TestStatus,
    _subscriptions: Vec<Subscription>,
}

impl AiSetupPanel {
    pub fn new(
        config: ConfigStore,
        existing: Option<ServiceInstance>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editing_id = existing.as_ref().map(|s| s.id.clone());
        let initial = existing.unwrap_or_else(|| ServiceInstance::new_from_openai_preset("deepseek"));

        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("配置名称（如 DeepSeek）")
                .default_value(initial.name.clone())
        });
        let api_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("输入 API Key (sk-...)")
                .masked(true)
                .default_value(initial.api_key.clone())
        });
        let endpoint_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://api.deepseek.com/v1/chat/completions")
                .default_value(initial.endpoint.clone())
        });
        let model_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("输入自定义模型名或从下方列表选择")
                .default_value(initial.model.clone())
        });
        let model_filter_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("按关键词筛选模型（如 flash、claude、gpt）…")
        });

        let model_sub = cx.subscribe_in(
            &model_input,
            window,
            |_this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );
        let filter_sub = cx.subscribe_in(
            &model_filter_input,
            window,
            |_this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );

        Self {
            config,
            editing_id,
            kind: initial.kind,
            provider_id: initial.provider_id,
            stream: initial.stream,
            prompt_style: if initial.prompt_style.is_empty() {
                "general".to_string()
            } else {
                initial.prompt_style
            },
            show_advanced: false,
            name_input,
            api_key_input,
            endpoint_input,
            model_input,
            model_filter_input,
            fetched_models: Vec::new(),
            is_fetching_models: false,
            fetch_notice: None,
            test_status: TestStatus::Idle,
            _subscriptions: vec![model_sub, filter_sub],
        }
    }

    fn apply_preset(
        &mut self,
        provider_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fetched_models.clear();
        self.fetch_notice = None;
        self.test_status = TestStatus::Idle;
        self.provider_id = provider_id.to_string();

        let (kind, name, endpoint, model) = match provider_id {
            "gemini" => (
                ServiceKind::Gemini,
                "Google Gemini",
                "https://generativelanguage.googleapis.com",
                "gemini-2.5-flash",
            ),
            "ollama" => (
                ServiceKind::Ollama,
                "Ollama 本地",
                "http://localhost:11434",
                "qwen2.5:7b",
            ),
            other => {
                let preset = OPENAI_PRESETS
                    .iter()
                    .find(|p| p.id == other)
                    .unwrap_or(&OPENAI_PRESETS[0]);
                (
                    ServiceKind::OpenAiCompat,
                    preset.name,
                    preset.endpoint,
                    preset.default_model,
                )
            }
        };

        self.kind = kind;
        self.name_input
            .update(cx, |s, cx| s.set_value(name, window, cx));
        self.endpoint_input
            .update(cx, |s, cx| s.set_value(endpoint, window, cx));
        self.model_input
            .update(cx, |s, cx| s.set_value(model, window, cx));
        self.model_filter_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    fn build_instance(&self, cx: &Context<Self>) -> ServiceInstance {
        let (sys, usr) = build_prompt_pair(&self.prompt_style);
        let name = self.name_input.read(cx).value().to_string();
        let api_key = self.api_key_input.read(cx).value().to_string();
        let endpoint = self.endpoint_input.read(cx).value().to_string();
        let model = self.model_input.read(cx).value().to_string();

        ServiceInstance {
            id: self
                .editing_id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            name: if name.trim().is_empty() {
                self.kind.label().to_string()
            } else {
                name.trim().to_string()
            },
            kind: self.kind,
            enabled: true,
            provider_id: self.provider_id.clone(),
            endpoint: endpoint.trim().to_string(),
            api_key: api_key.trim().to_string(),
            model: model.trim().to_string(),
            stream: self.stream,
            prompt_style: self.prompt_style.clone(),
            system_prompt: sys,
            user_prompt: usr,
            temperature: 0.1,
        }
    }

    fn trigger_fetch_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let instance = self.build_instance(cx);
        self.is_fetching_models = true;
        self.fetch_notice = Some("正在拉取可用模型列表…".to_string());
        cx.notify();

        let (tx, rx) = async_channel::bounded(1);
        runtime().spawn(async move {
            let res = fetch_models(&instance).await;
            let _ = tx.send(res).await;
        });

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.is_fetching_models = false;
                    match res {
                        Ok(models) => {
                            let count = models.len();
                            let first = models.first().cloned();
                            let _ = window_handle.update(cx, |_, window, cx| {
                                this.model_filter_input
                                    .update(cx, |s, cx| s.set_value("", window, cx));
                                if let Some(first) = first {
                                    if this.model_input.read(cx).value().trim().is_empty() {
                                        this.model_input.update(cx, |s, cx| {
                                            s.set_value(first, window, cx);
                                        });
                                    }
                                }
                            });
                            this.fetched_models = models;
                            this.fetch_notice = Some(format!("已获取 {} 个可用模型", count));
                        }
                        Err(err) => {
                            this.fetch_notice = Some(format!("获取失败: {}", err));
                        }
                    }
                    cx.notify();
                });
            }
            Ok::<_, anyhow::Error>(())
        })
        .detach();
    }

    fn trigger_test(&mut self, cx: &mut Context<Self>) {
        let instance = self.build_instance(cx);
        self.test_status = TestStatus::Testing;
        cx.notify();

        let (tx, rx) = async_channel::bounded(1);
        runtime().spawn(async move {
            let res = test_service_connection(instance).await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.test_status = match res {
                        Ok((preview, latency_ms)) => TestStatus::Success {
                            preview,
                            latency_ms,
                        },
                        Err(err) => TestStatus::Failed(err.to_string()),
                    };
                    cx.notify();
                });
            }
            Ok::<_, anyhow::Error>(())
        })
        .detach();
    }

    pub fn save_current(&self, cx: &Context<Self>) {
        let instance = self.build_instance(cx);
        self.config.update(|cfg| {
            if let Some(existing) = cfg.services.iter_mut().find(|s| s.id == instance.id) {
                *existing = instance;
            } else {
                cfg.services.insert(0, instance);
            }
        });
    }

    fn current_openai_preset(&self) -> Option<&'static AiProviderPreset> {
        if self.kind == ServiceKind::OpenAiCompat {
            OPENAI_PRESETS
                .iter()
                .find(|p| p.id == self.provider_id)
                .or_else(|| OPENAI_PRESETS.first())
        } else {
            None
        }
    }

    fn current_key_url(&self) -> &'static str {
        match self.kind {
            ServiceKind::Gemini => "https://aistudio.google.com/apikey",
            ServiceKind::OpenAiCompat => self
                .current_openai_preset()
                .map(|p| p.key_url)
                .unwrap_or(""),
            _ => "",
        }
    }

    fn current_key_placeholder(&self) -> &'static str {
        match self.kind {
            ServiceKind::Gemini => "AIza...",
            ServiceKind::OpenAiCompat => self
                .current_openai_preset()
                .map(|p| p.placeholder)
                .unwrap_or("sk-..."),
            _ => "",
        }
    }

    fn candidate_models(&self) -> Vec<String> {
        if !self.fetched_models.is_empty() {
            return self.fetched_models.clone();
        }
        match self.kind {
            ServiceKind::Gemini => GEMINI_SUGGESTED_MODELS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            ServiceKind::Ollama => OLLAMA_SUGGESTED_MODELS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            ServiceKind::OpenAiCompat => OPENAI_PRESETS
                .iter()
                .find(|p| p.id == self.provider_id)
                .unwrap_or(&OPENAI_PRESETS[0])
                .suggested_models
                .iter()
                .map(|s| s.to_string())
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl Render for AiSetupPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let is_dark = cx.theme().is_dark();
        let mono_font = cx.theme().mono_font_family.clone();
        let hairline = settings_hairline(cx);
        let faint = faint_ink(cx);
        let hover_bg = neutral_hover(cx);
        let accent_fg = accent_text(cx);
        let selected_row_bg = colors.primary.opacity(if is_dark { 0.16 } else { 0.10 });
        let current_model = self.model_input.read(cx).value().trim().to_string();
        let all_models = self.candidate_models();
        let total_models = all_models.len();
        let filter_query = self.model_filter_input.read(cx).value().trim().to_lowercase();
        let has_filter = !filter_query.is_empty();
        let filtered_models: Vec<String> = if !has_filter {
            all_models
        } else {
            let filter_tokens: Vec<&str> = filter_query.split_whitespace().collect();
            all_models
                .into_iter()
                .filter(|m| {
                    let lower = m.to_lowercase();
                    filter_tokens.iter().all(|tok| lower.contains(tok))
                })
                .collect()
        };
        let show_filter_bar = total_models > 6 || has_filter;
        let filtered_count = filtered_models.len();

        let mut provider_cards = Vec::new();
        for p in OPENAI_PRESETS {
            provider_cards.push((p.id, p.name, p.badge));
        }
        provider_cards.push(("gemini", "Google Gemini", "免费额度"));
        provider_cards.push(("ollama", "Ollama 本地", "离线免费"));

        let prompt_idx = PROMPT_STYLES
            .iter()
            .position(|p| p.id == self.prompt_style)
            .unwrap_or(0);
        let prompt_labels: Vec<&'static str> = PROMPT_STYLES.iter().map(|p| p.label).collect();
        let view = cx.entity().clone();

        pebrel_card(cx)
            .p(px(18.0))
            .gap(px(16.0))
            // Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                Icon::new(IconName::Bot)
                                    .size(px(16.0))
                                    .text_color(accent_fg),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXT_LEAD))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.foreground)
                                    .child(if self.editing_id.is_some() {
                                        "编辑 AI 翻译引擎"
                                    } else {
                                        "添加 AI 翻译引擎"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .text_color(faint)
                            .child("OpenAI 兼容 · Gemini · Ollama"),
                    ),
            )
            .child(div().h(px(1.0)).w_full().bg(hairline))
            // Step 1: Provider presets
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(TEXT_BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.foreground)
                                    .child("厂商预设"),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXT_META))
                                    .text_color(faint)
                                    .child("选择后自动填入端点与默认模型"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(7.0))
                            .children(provider_cards.into_iter().map(|(id, name, badge_txt)| {
                                let active = self.provider_id == id;
                                let id_str = id.to_string();
                                div()
                                    .id(SharedString::from(format!("preset-{}", id)))
                                    .cursor_pointer()
                                    .px(px(11.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .when(active, |el| apply_selected_surface(el, true, cx))
                                    .when(!active, |el| {
                                        el.border_1()
                                            .border_color(hairline)
                                            .hover(move |s| s.bg(hover_bg))
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.apply_preset(&id_str, window, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_size(px(TEXT_BODY))
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if active {
                                                colors.foreground
                                            } else {
                                                colors.muted_foreground
                                            })
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(TEXT_META))
                                            .text_color(if active { accent_fg } else { faint })
                                            .child(badge_txt),
                                    )
                            })),
                    ),
            )
            // Step 2: API Key (hidden for local Ollama)
            .when(self.kind != ServiceKind::Ollama, |this| {
                let key_url = self.current_key_url();
                let key_hint = self.current_key_placeholder();
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(TEXT_BODY))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(colors.foreground)
                                                .child("API Key"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(TEXT_META))
                                                .text_color(faint)
                                                .child(format!("格式如 {}", key_hint)),
                                        ),
                                )
                                .when(!key_url.is_empty(), |el| {
                                    el.child(
                                        UiButton::new("open-key-url-btn")
                                            .sm()
                                            .subtle()
                                            .icon(IconName::ExternalLink)
                                            .label("获取 API Key")
                                            .on_click(move |_, _, _| {
                                                open_url(key_url);
                                            }),
                                    )
                                }),
                        )
                        .child(Input::new(&self.api_key_input).mask_toggle()),
                )
            })
            // Step 3: Model + live fetch + clickable chips
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(TEXT_BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.foreground)
                                    .child("模型"),
                            )
                            .child(
                                UiButton::new("fetch-models-btn")
                                    .sm()
                                    .subtle()
                                    .icon(IconName::Search)
                                    .label(if self.is_fetching_models {
                                        "拉取中…"
                                    } else {
                                        "拉取可用模型"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.trigger_fetch_models(window, cx);
                                    })),
                            ),
                    )
                    .child(Input::new(&self.model_input))
                    .when_some(self.fetch_notice.clone(), |el, note| {
                        el.child(
                            div()
                                .text_size(px(TEXT_META))
                                .text_color(colors.muted_foreground)
                                .child(note),
                        )
                    })
                    // Apple HIG searchable scrollable selection list (`lists-and-tables.md` + `gemini-frontend-design` §4)
                    .when(total_models > 0, |el| {
                        let mut list_scroll = div()
                            .id("ai-model-list-scroll")
                            .w_full()
                            .max_h(px(224.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col();

                        if filtered_models.is_empty() {
                            list_scroll = list_scroll.child(
                                div()
                                    .w_full()
                                    .px(px(12.0))
                                    .py(px(18.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(TEXT_META))
                                    .text_color(faint)
                                    .child("未找到匹配的模型，可直接在上方输入自定义模型名"),
                            );
                        } else {
                            for (ix, m) in filtered_models.into_iter().enumerate() {
                                if ix > 0 {
                                    list_scroll = list_scroll.child(
                                        div()
                                            .h(px(1.0))
                                            .mx(px(12.0))
                                            .flex_shrink_0()
                                            .bg(hairline),
                                    );
                                }
                                let active = current_model == m;
                                let m_clone = m.clone();
                                list_scroll = list_scroll.child(
                                    div()
                                        .id(SharedString::from(format!("model-row-{}-{}", ix, m)))
                                        .relative()
                                        .w_full()
                                        .min_h(px(34.0))
                                        .flex_shrink_0()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.0))
                                        .cursor_pointer()
                                        .when(active, |row| row.bg(selected_row_bg))
                                        .when(!active, |row| row.hover(move |s| s.bg(hover_bg)))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.model_input.update(cx, |s, cx| {
                                                s.set_value(m_clone.clone(), window, cx);
                                            });
                                            cx.notify();
                                        }))
                                        .when(active, |row| {
                                            row.child(
                                                div()
                                                    .absolute()
                                                    .left(px(2.5))
                                                    .top(px(7.0))
                                                    .bottom(px(7.0))
                                                    .w(px(2.5))
                                                    .rounded_full()
                                                    .bg(colors.primary),
                                            )
                                        })
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .pl(px(if active { 4.0 } else { 0.0 }))
                                                .font_family(mono_font.clone())
                                                .text_size(px(TEXT_META))
                                                .font_weight(if active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if active {
                                                    colors.foreground
                                                } else {
                                                    colors.muted_foreground
                                                })
                                                .child(m),
                                        )
                                        .when(active, |row| {
                                            row.child(
                                                Icon::new(IconName::Check)
                                                    .size(px(14.0))
                                                    .text_color(accent_fg),
                                            )
                                        }),
                                );
                            }
                        }

                        el.child(
                            recessed_surface(cx)
                                .rounded(px(10.0))
                                .overflow_hidden()
                                .when(show_filter_bar, |box_el| {
                                    box_el
                                        .child(
                                            div()
                                                .w_full()
                                                .px(px(10.0))
                                                .py(px(4.0))
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div().flex_1().min_w_0().child(
                                                        Input::new(&self.model_filter_input)
                                                            .appearance(false)
                                                            .focus_bordered(false)
                                                            .small()
                                                            .cleanable(true)
                                                            .prefix(
                                                                Icon::new(IconName::Search)
                                                                    .size(px(13.5))
                                                                    .text_color(
                                                                        colors.muted_foreground,
                                                                    ),
                                                            ),
                                                    ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .text_size(px(TEXT_META))
                                                        .text_color(faint)
                                                        .child(if !has_filter {
                                                            format!("{} 个", total_models)
                                                        } else {
                                                            format!(
                                                                "{} / {}",
                                                                filtered_count, total_models
                                                            )
                                                        }),
                                                ),
                                        )
                                        .child(div().h(px(1.0)).w_full().bg(hairline))
                                })
                                .child(list_scroll),
                        )
                    }),
            )
            // Collapsible Advanced & Prompt Style (flat hairline separation, no nested card cage)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .id("toggle-advanced-row")
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.muted_foreground)
                            .hover(move |s| s.bg(hover_bg).text_color(colors.foreground))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_advanced = !this.show_advanced;
                                cx.notify();
                            }))
                            .child(
                                Icon::new(if self.show_advanced {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .size(px(13.0)),
                            )
                            .child("高级选项（端点、显示名称、提示词风格与流式输出）"),
                    )
                    .when(self.show_advanced, |el| {
                        let view_for_style = view.clone();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(14.0))
                                .pt(px(14.0))
                                .border_t_1()
                                .border_color(hairline)
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.0))
                                                .child(
                                                    div()
                                                        .text_size(px(TEXT_META))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(colors.muted_foreground)
                                                        .child("显示名称"),
                                                )
                                                .child(Input::new(&self.name_input)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.0))
                                                .child(
                                                    div()
                                                        .text_size(px(TEXT_META))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(colors.muted_foreground)
                                                        .child("API 端点地址"),
                                                )
                                                .child(Input::new(&self.endpoint_input)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(TEXT_META))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(colors.muted_foreground)
                                                .child("翻译提示词风格"),
                                        )
                                        .child(
                                            SegmentedControl::new(
                                                "ai-prompt-style",
                                                prompt_labels,
                                                prompt_idx,
                                                move |ix, _, cx| {
                                                    if let Some(tpl) = PROMPT_STYLES.get(ix) {
                                                        let id = tpl.id.to_string();
                                                        view_for_style.update(cx, |this, cx| {
                                                            this.prompt_style = id;
                                                            cx.notify();
                                                        });
                                                    }
                                                },
                                            )
                                            .compact(),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .pt(px(10.0))
                                        .border_t_1()
                                        .border_color(hairline)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(3.0))
                                                .child(
                                                    div()
                                                        .text_size(px(TEXT_BODY))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .child("流式输出"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(TEXT_META))
                                                        .text_color(colors.muted_foreground)
                                                        .child("边生成边显示译文，无需等待整段完成"),
                                                ),
                                        )
                                        .child(
                                            PebrelSwitch::new("ai-stream-switch")
                                                .checked(self.stream)
                                                .on_click(cx.listener(
                                                    |this, checked: &bool, _, cx| {
                                                        this.stream = *checked;
                                                        cx.notify();
                                                    },
                                                )),
                                        ),
                                ),
                        )
                    }),
            )
            // Inline Test Feedback
            .when_some(
                match &self.test_status {
                    TestStatus::Idle => None,
                    TestStatus::Testing => Some(("正在测试连接…".to_string(), 0u8)),
                    TestStatus::Success {
                        preview,
                        latency_ms,
                    } => Some((
                        format!("连接成功 ({}ms) · 试译：{}", latency_ms, preview),
                        1u8,
                    )),
                    TestStatus::Failed(err) => Some((format!("测试失败：{}", err), 2u8)),
                },
                |el, (msg, status)| {
                    let (icon, fg, bg, bd) = match status {
                        1 => (
                            IconName::CircleCheck,
                            colors.success,
                            colors.success.opacity(0.10),
                            colors.success.opacity(0.32),
                        ),
                        2 => (
                            IconName::CircleX,
                            colors.danger,
                            colors.danger.opacity(0.10),
                            colors.danger.opacity(0.32),
                        ),
                        _ => (
                            IconName::LoaderCircle,
                            colors.muted_foreground,
                            colors.muted,
                            hairline,
                        ),
                    };
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(bd)
                            .bg(bg)
                            .text_size(px(TEXT_META))
                            .text_color(fg)
                            .child(Icon::new(icon).size(px(14.0)).text_color(fg))
                            .child(div().flex_1().child(msg)),
                    )
                },
            )
            // Test Button Row
            .child(
                div().flex().items_center().gap(px(10.0)).child(
                    UiButton::new("ai-test-btn")
                        .md()
                        .secondary()
                        .label(if matches!(self.test_status, TestStatus::Testing) {
                            "测试中…"
                        } else {
                            "测试连接"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.trigger_test(cx);
                        })),
                ),
            )
    }
}
