use gpui::{div, prelude::*, px, Context, Entity, SharedString, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Sizable as _};

use crate::config::presets::{
    build_prompt_pair, AiProviderPreset, GEMINI_SUGGESTED_MODELS, OLLAMA_SUGGESTED_MODELS,
    OPENAI_PRESETS, PROMPT_STYLES,
};
use crate::config::{ConfigStore, ServiceInstance, ServiceKind};
use crate::services::{fetch_models, test_service_connection};
use crate::system::{open_url, runtime};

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

    fetched_models: Vec<String>,
    is_fetching_models: bool,
    fetch_notice: Option<String>,
    test_status: TestStatus,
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
                .placeholder("输入或点击下方模型")
                .default_value(initial.model.clone())
        });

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
            fetched_models: Vec::new(),
            is_fetching_models: false,
            fetch_notice: None,
            test_status: TestStatus::Idle,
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
        self.name_input.update(cx, |s, cx| s.set_value(name, window, cx));
        self.endpoint_input
            .update(cx, |s, cx| s.set_value(endpoint, window, cx));
        self.model_input
            .update(cx, |s, cx| s.set_value(model, window, cx));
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
                            if let Some(first) = models.first().cloned() {
                                let _ = window_handle.update(cx, |_, window, cx| {
                                    if this.model_input.read(cx).value().trim().is_empty() {
                                        this.model_input.update(cx, |s, cx| {
                                            s.set_value(first, window, cx);
                                        });
                                    }
                                });
                            }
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
            return self.fetched_models.iter().take(18).cloned().collect();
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
        let theme = cx.theme();
        let current_model = self.model_input.read(cx).value().to_string();
        let models = self.candidate_models();

        let mut provider_cards = Vec::new();
        for p in OPENAI_PRESETS {
            provider_cards.push((p.id, p.name, p.badge));
        }
        provider_cards.push(("gemini", "Google Gemini", "免费额度"));
        provider_cards.push(("ollama", "Ollama 本地", "离线免费"));

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .p(px(16.0))
            .rounded(px(12.0))
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            // Step 1: Provider presets
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("1. 选择 AI 厂商预设（一键自动填入地址与推荐模型）"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(provider_cards.into_iter().map(|(id, name, badge_txt)| {
                                let active = self.provider_id == id;
                                let id_str = id.to_string();
                                div()
                                    .id(SharedString::from(format!("preset-{}", id)))
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(if active { theme.primary } else { theme.border })
                                    .bg(if active {
                                        theme.primary.opacity(0.12)
                                    } else {
                                        theme.secondary
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.apply_preset(&id_str, window, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(if active {
                                                theme.primary
                                            } else {
                                                theme.foreground
                                            })
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(badge_txt),
                                    )
                            })),
                    ),
            )
            // Step 2: API Key (skipped for Ollama)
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
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(format!("2. API Key（格式如 {}）", key_hint)),
                                )
                                .when(!key_url.is_empty(), |el| {
                                    el.child(
                                        Button::new("open-key-url-btn")
                                            .small()
                                            .ghost()
                                            .label("获取 API Key ↗")
                                            .on_click(move |_, _, _| {
                                                open_url(key_url);
                                            }),
                                    )
                                }),
                        )
                        .child(Input::new(&self.api_key_input).small().mask_toggle()),
                )
            })
            // Step 3: Model + live fetch + clickable chips
            .child(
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
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("3. 选择或拉取模型"),
                            )
                            .child(
                                Button::new("fetch-models-btn")
                                    .small()
                                    .ghost()
                                    .label(if self.is_fetching_models {
                                        "拉取中…"
                                    } else {
                                        "一键获取模型列表"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.trigger_fetch_models(window, cx);
                                    })),
                            ),
                    )
                    .child(Input::new(&self.model_input).small())
                    .when_some(self.fetch_notice.clone(), |el, note| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(note),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(models.into_iter().map(|m| {
                                let active = current_model == m;
                                let m_clone = m.clone();
                                div()
                                    .id(SharedString::from(format!("model-chip-{}", m)))
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(if active { theme.primary } else { theme.border })
                                    .bg(if active {
                                        theme.primary.opacity(0.14)
                                    } else {
                                        theme.secondary
                                    })
                                    .text_xs()
                                    .text_color(if active {
                                        theme.primary
                                    } else {
                                        theme.foreground
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.model_input.update(cx, |s, cx| {
                                            s.set_value(m_clone.clone(), window, cx);
                                        });
                                        cx.notify();
                                    }))
                                    .child(m)
                            })),
                    ),
            )
            // Collapsible Advanced & Prompt Style
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        Button::new("toggle-advanced-btn")
                            .small()
                            .ghost()
                            .label(if self.show_advanced {
                                "▼ 收起高级设置与提示词风格"
                            } else {
                                "▶ 展开高级设置与提示词风格（端点 / 名称 / 翻译风格 / 流式）"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_advanced = !this.show_advanced;
                                cx.notify();
                            })),
                    )
                    .when(self.show_advanced, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .p(px(12.0))
                                .rounded(px(10.0))
                                .bg(theme.secondary.opacity(0.5))
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(theme.muted_foreground).child("配置名称"))
                                        .child(Input::new(&self.name_input).small()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(div().text_xs().text_color(theme.muted_foreground).child("API 端点地址"))
                                        .child(Input::new(&self.endpoint_input).small()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(div().text_xs().text_color(theme.muted_foreground).child("翻译提示词风格"))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(6.0))
                                                .children(PROMPT_STYLES.iter().map(|tpl| {
                                                    let active = self.prompt_style == tpl.id;
                                                    let style_id = tpl.id.to_string();
                                                    div()
                                                        .id(SharedString::from(format!("tpl-{}", tpl.id)))
                                                        .cursor_pointer()
                                                        .px(px(9.0))
                                                        .py(px(4.0))
                                                        .rounded(px(6.0))
                                                        .border_1()
                                                        .border_color(if active {
                                                            theme.primary
                                                        } else {
                                                            theme.border
                                                        })
                                                        .bg(if active {
                                                            theme.primary.opacity(0.14)
                                                        } else {
                                                            theme.background
                                                        })
                                                        .text_xs()
                                                        .text_color(if active {
                                                            theme.primary
                                                        } else {
                                                            theme.foreground
                                                        })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.prompt_style = style_id.clone();
                                                            cx.notify();
                                                        }))
                                                        .child(tpl.label)
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_sm().child("流式输出 (Stream)"))
                                        .child(
                                            Switch::new("ai-stream-switch")
                                                .checked(self.stream)
                                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                                    this.stream = *checked;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                    }),
            )
            // Inline Test Feedback
            .when_some(
                match &self.test_status {
                    TestStatus::Idle => None,
                    TestStatus::Testing => Some(("正在测试连接…".to_string(), false, false)),
                    TestStatus::Success {
                        preview,
                        latency_ms,
                    } => Some((
                        format!("连接成功 ({}ms) · 试译结果：{}", latency_ms, preview),
                        true,
                        false,
                    )),
                    TestStatus::Failed(err) => Some((format!("测试失败：{}", err), false, true)),
                },
                |el, (msg, is_ok, is_err)| {
                    el.child(
                        div()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(if is_ok {
                                theme.success
                            } else if is_err {
                                theme.danger
                            } else {
                                theme.border
                            })
                            .bg(if is_ok {
                                theme.success.opacity(0.1)
                            } else if is_err {
                                theme.danger.opacity(0.1)
                            } else {
                                theme.secondary
                            })
                            .text_xs()
                            .text_color(if is_ok {
                                theme.success
                            } else if is_err {
                                theme.danger
                            } else {
                                theme.foreground
                            })
                            .child(msg),
                    )
                },
            )
            // Bottom test button (Save/Cancel handled by parent container)
            .child(
                div().flex().items_center().gap(px(8.0)).child(
                    Button::new("ai-test-btn")
                        .small()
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
