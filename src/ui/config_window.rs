use chrono::{Local, TimeZone};
use gpui::{div, prelude::*, px, Context, Entity, SharedString, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Sizable as _};
use std::path::PathBuf;

use crate::config::{
    AutoCopyMode, ConfigStore, ServiceInstance, ServiceKind, ThemePreference, WebDavConfig,
};
use crate::event::{emit, AppEvent};
use crate::services::{language_display_name, SUPPORTED_LANGUAGES};
use crate::storage::backup::{
    default_backup_dir, export_to_file, find_latest_local_backup, import_from_file,
    webdav_download_and_restore, webdav_test, webdav_upload,
};
use crate::storage::history::{HistoryRecord, HistoryStore};
use crate::system::{copy_to_clipboard, open_url, runtime};
use crate::ui::ai_setup_panel::AiSetupPanel;
use crate::ui::{apply_theme_preference, badge, section_card};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigTab {
    Services,
    General,
    Translate,
    Hotkeys,
    History,
    Backup,
    About,
}

pub struct ConfigWindow {
    config: ConfigStore,
    history: HistoryStore,
    active_tab: ConfigTab,

    // Active AI quick-setup / editor panel (Some when adding or editing an AI service)
    ai_editor: Option<Entity<AiSetupPanel>>,

    // General & Hotkey form inputs
    port_input: Entity<InputState>,
    hk_selection_input: Entity<InputState>,
    hk_input_input: Entity<InputState>,
    hk_ocr_input: Entity<InputState>,
    history_search_input: Entity<InputState>,

    // Backup & WebDAV form inputs
    local_backup_path_input: Entity<InputState>,
    webdav_url_input: Entity<InputState>,
    webdav_user_input: Entity<InputState>,
    webdav_pass_input: Entity<InputState>,
    webdav_path_input: Entity<InputState>,
    backup_busy: bool,
    backup_status: Option<(String, bool)>,

    history_items: Vec<HistoryRecord>,
    notice: Option<String>,
}

impl ConfigWindow {
    pub fn new(
        config: ConfigStore,
        history: HistoryStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cfg = config.get();
        let port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("60828")
                .default_value(cfg.server_port.to_string())
        });
        let hk_selection_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Alt+D")
                .default_value(cfg.hotkeys.selection_translate.clone())
        });
        let hk_input_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Alt+A")
                .default_value(cfg.hotkeys.input_translate.clone())
        });
        let hk_ocr_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Alt+S")
                .default_value(cfg.hotkeys.ocr_translate.clone())
        });
        let history_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("搜索原文或译文…")
        });

        let local_backup_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("留空则使用默认备份目录（支持自定义 JSON 路径）")
        });
        let webdav_url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://dav.jianguoyun.com/dav/pot-gpui")
                .default_value(cfg.webdav.url.clone())
        });
        let webdav_user_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("WebDAV 账号 / 邮箱")
                .default_value(cfg.webdav.username.clone())
        });
        let webdav_pass_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("WebDAV 应用密码")
                .masked(true)
                .default_value(cfg.webdav.password.clone())
        });
        let webdav_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("pot-gpui-backup.json")
                .default_value(cfg.webdav.remote_path.clone())
        });

        let history_items = history.list_recent("", 50);

        Self {
            config,
            history,
            active_tab: ConfigTab::Services,
            ai_editor: None,
            port_input,
            hk_selection_input,
            hk_input_input,
            hk_ocr_input,
            history_search_input,
            local_backup_path_input,
            webdav_url_input,
            webdav_user_input,
            webdav_pass_input,
            webdav_path_input,
            backup_busy: false,
            backup_status: None,
            history_items,
            notice: None,
        }
    }

    fn current_webdav_config(&self, cx: &Context<Self>) -> WebDavConfig {
        WebDavConfig {
            url: self.webdav_url_input.read(cx).value().trim().to_string(),
            username: self.webdav_user_input.read(cx).value().trim().to_string(),
            password: self.webdav_pass_input.read(cx).value().to_string(),
            remote_path: self.webdav_path_input.read(cx).value().trim().to_string(),
        }
    }

    fn save_webdav_config(&mut self, cx: &mut Context<Self>) -> WebDavConfig {
        let wd = self.current_webdav_config(cx);
        self.config.update(|c| c.webdav = wd.clone());
        wd
    }

    fn reload_history(&mut self, cx: &Context<Self>) {
        let query = self.history_search_input.read(cx).value().to_string();
        self.history_items = self.history.list_recent(&query, 60);
    }

    fn open_ai_editor(
        &mut self,
        existing: Option<ServiceInstance>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cfg = self.config.clone();
        let editor = cx.new(|cx| AiSetupPanel::new(cfg, existing, window, cx));
        self.ai_editor = Some(editor);
        cx.notify();
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let nav_items = [
            (ConfigTab::Services, "服务与 AI 配置"),
            (ConfigTab::General, "常规与外观"),
            (ConfigTab::Translate, "翻译行为"),
            (ConfigTab::Hotkeys, "全局快捷键"),
            (ConfigTab::History, "翻译历史"),
            (ConfigTab::Backup, "备份与同步"),
            (ConfigTab::About, "关于应用"),
        ];

        div()
            .w(px(210.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .p(px(12.0))
            .gap(px(12.0))
            // Brand Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(6.0))
                    .py(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_base().child("Pot GPUI"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Rust · GPU Native"),
                            ),
                    )
                    .child(badge("v0.1", true, cx)),
            )
            // Navigation
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .flex_1()
                    .children(nav_items.into_iter().map(|(tab, label)| {
                        let active = self.active_tab == tab;
                        div()
                            .id(SharedString::from(format!("nav-{:?}", tab)))
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .bg(if active {
                                theme.primary.opacity(0.13)
                            } else {
                                gpui::transparent_black()
                            })
                            .text_sm()
                            .text_color(if active {
                                theme.primary
                            } else {
                                theme.foreground
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_tab = tab;
                                if tab == ConfigTab::History {
                                    this.reload_history(cx);
                                }
                                cx.notify();
                            }))
                            .child(label)
                    })),
            )
            // Quick launch Translate Popup
            .child(
                Button::new("sidebar-open-translate")
                    .small()
                    .primary()
                    .label("打开翻译浮窗")
                    .on_click(|_, _, _| emit(AppEvent::InputTranslate)),
            )
    }

    fn render_services_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let cfg = self.config.get();

        let mut root = div().flex().flex_col().gap(px(12.0));

        // Action Bar
        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Button::new("quick-add-ai-btn")
                                .small()
                                .primary()
                                .label("⚡ 快速添加 AI")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_ai_editor(None, window, cx);
                                })),
                        )
                        .child(
                            Button::new("add-google-btn")
                                .small()
                                .label("+ 谷歌翻译")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.update(|c| {
                                        c.services
                                            .push(ServiceInstance::new_builtin(ServiceKind::GoogleFree));
                                    });
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("add-bing-btn")
                                .small()
                                .label("+ 必应翻译")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.update(|c| {
                                        c.services
                                            .push(ServiceInstance::new_builtin(ServiceKind::BingFree));
                                    });
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("add-deepl-btn")
                                .small()
                                .label("+ DeepL")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.update(|c| {
                                        c.services
                                            .push(ServiceInstance::new_builtin(ServiceKind::DeepL));
                                    });
                                    cx.notify();
                                })),
                        ),
                ),
        );

        // Inline AI Quick Setup / Editor Card when active
        if let Some(editor) = &self.ai_editor {
            let editor_for_save = editor.clone();
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(editor.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                Button::new("ai-editor-cancel")
                                    .small()
                                    .ghost()
                                    .label("取消")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai_editor = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ai-editor-save")
                                    .small()
                                    .primary()
                                    .label("保存并启用")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        editor_for_save.update(cx, |panel, cx| {
                                            panel.save_current(cx);
                                        });
                                        this.ai_editor = None;
                                        this.notice = Some("AI 服务已保存并启用".to_string());
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        // Service Instance List
        let total = cfg.services.len();
        root = root.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(cfg.services.into_iter().enumerate().map(|(idx, svc)| {
                    let svc_id = svc.id.clone();
                    let svc_id_del = svc.id.clone();
                    let svc_id_up = svc.id.clone();
                    let svc_for_edit = svc.clone();
                    let is_ai = svc.kind.is_ai();

                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(10.0))
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(div().text_sm().child(svc.name.clone()))
                                        .when(is_ai, |el| el.child(badge("AI", true, cx)))
                                        .when(!svc.model.is_empty(), |el| {
                                            el.child(badge(svc.model.clone(), false, cx))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(if svc.endpoint.is_empty() {
                                            svc.kind.label().to_string()
                                        } else {
                                            svc.endpoint.clone()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .when(idx > 0, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("up-{}", svc.id)))
                                            .small()
                                            .ghost()
                                            .label("↑")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.config.update(|c| {
                                                    if let Some(p) =
                                                        c.services.iter().position(|s| s.id == svc_id_up)
                                                    {
                                                        if p > 0 {
                                                            c.services.swap(p, p - 1);
                                                        }
                                                    }
                                                });
                                                cx.notify();
                                            })),
                                    )
                                })
                                .child(
                                    Switch::new(SharedString::from(format!("en-{}", svc.id)))
                                        .checked(svc.enabled)
                                        .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                            this.config.update(|c| {
                                                if let Some(s) =
                                                    c.services.iter_mut().find(|s| s.id == svc_id)
                                                {
                                                    s.enabled = *checked;
                                                }
                                            });
                                            cx.notify();
                                        })),
                                )
                                .when(is_ai, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("edit-{}", svc.id)))
                                            .small()
                                            .ghost()
                                            .label("配置")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_ai_editor(
                                                    Some(svc_for_edit.clone()),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                })
                                .when(total > 1, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("del-{}", svc.id)))
                                            .small()
                                            .danger()
                                            .label("删除")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.config.update(|c| {
                                                    c.services.retain(|s| s.id != svc_id_del);
                                                });
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                })),
        );

        root
    }

    fn render_general_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let cfg = self.config.get();

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                section_card(cx)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_sm().child("应用主题"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children([
                                        (ThemePreference::System, "跟随系统"),
                                        (ThemePreference::Light, "浅色"),
                                        (ThemePreference::Dark, "深色"),
                                    ]
                                    .into_iter()
                                    .map(|(pref, label)| {
                                        let active = cfg.theme == pref;
                                        Button::new(SharedString::from(format!("theme-{:?}", pref)))
                                            .small()
                                            .when(active, |b| b.primary())
                                            .when(!active, |b| b.ghost())
                                            .label(label)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.config.update(|c| c.theme = pref);
                                                apply_theme_preference(pref, cx);
                                                cx.notify();
                                            }))
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().child("SnipDo / HTTP 监听端口"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("默认 60828，完全兼容 SnipDo / PopClip / Quicker 扩展"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .w(px(170.0))
                                    .child(Input::new(&self.port_input).small())
                                    .child(
                                        Button::new("save-port-btn")
                                            .small()
                                            .primary()
                                            .label("保存")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let raw = this.port_input.read(cx).value().to_string();
                                                if let Ok(port) = raw.trim().parse::<u16>() {
                                                    this.config.update(|c| c.server_port = port);
                                                    this.notice = Some(format!(
                                                        "端口已保存为 {}（重启生效）",
                                                        port
                                                    ));
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            ),
                    ),
            )
    }

    fn render_translate_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let cfg = self.config.get();

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                section_card(cx)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_sm().child("默认目标语言"))
                            .child(
                                Button::new("cycle-def-target")
                                    .small()
                                    .label(language_display_name(&cfg.target_lang))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let targets: Vec<&str> = SUPPORTED_LANGUAGES
                                            .iter()
                                            .map(|(c, _)| *c)
                                            .filter(|c| *c != "auto")
                                            .collect();
                                        this.config.update(|c| {
                                            let idx = targets
                                                .iter()
                                                .position(|x| *x == c.target_lang)
                                                .unwrap_or(0);
                                            c.target_lang =
                                                targets[(idx + 1) % targets.len()].to_string();
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("第二目标语言（源语言=目标语言时自动切换）"))
                            .child(
                                Button::new("cycle-sec-target")
                                    .small()
                                    .label(language_display_name(&cfg.second_lang))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let targets: Vec<&str> = SUPPORTED_LANGUAGES
                                            .iter()
                                            .map(|(c, _)| *c)
                                            .filter(|c| *c != "auto")
                                            .collect();
                                        this.config.update(|c| {
                                            let idx = targets
                                                .iter()
                                                .position(|x| *x == c.second_lang)
                                                .unwrap_or(0);
                                            c.second_lang =
                                                targets[(idx + 1) % targets.len()].to_string();
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("自动复制模式"))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.0))
                                    .children([
                                        (AutoCopyMode::Disable, "关闭"),
                                        (AutoCopyMode::Target, "译文"),
                                        (AutoCopyMode::Source, "原文"),
                                        (AutoCopyMode::SourceAndTarget, "双语"),
                                    ]
                                    .into_iter()
                                    .map(|(mode, lbl)| {
                                        let active = cfg.auto_copy == mode;
                                        Button::new(SharedString::from(format!("copy-{:?}", mode)))
                                            .small()
                                            .when(active, |b| b.primary())
                                            .when(!active, |b| b.ghost())
                                            .label(lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.config.update(|c| c.auto_copy = mode);
                                                cx.notify();
                                            }))
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("自动删除换行（适合 PDF 论文划词）"))
                            .child(
                                Switch::new("sw-delete-newline")
                                    .checked(cfg.delete_newline)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.config.update(|c| c.delete_newline = *checked);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("记录翻译历史（本地 SQLite）"))
                            .child(
                                Switch::new("sw-history")
                                    .checked(cfg.history_enabled)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.config.update(|c| c.history_enabled = *checked);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("翻译浮窗始终置顶 (Always on Top)"))
                            .child(
                                Switch::new("sw-topmost")
                                    .checked(cfg.always_on_top)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.config.update(|c| c.always_on_top = *checked);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("失去焦点时自动关闭浮窗（未置顶时生效）"))
                            .child(
                                Switch::new("sw-close-blur")
                                    .checked(cfg.close_on_blur)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.config.update(|c| c.close_on_blur = *checked);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("翻译浮窗跟随鼠标位置弹出"))
                            .child(
                                Switch::new("sw-follow-mouse")
                                    .checked(cfg.follow_mouse)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.config.update(|c| c.follow_mouse = *checked);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(div().text_sm().child("按 Enter 直接翻译（关闭时使用 Ctrl+Enter）"))
                            .child(
                                Switch::new("sw-enter-translate")
                                    .checked(cfg.enter_to_translate)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.config.update(|c| c.enter_to_translate = *checked);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn render_hotkeys_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div().flex().flex_col().gap(px(12.0)).child(
            section_card(cx)
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("支持格式如 Alt+D / Ctrl+Shift+T / Alt+S，保存后重启应用生效"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_sm().child("划词翻译"))
                        .child(div().w(px(200.0)).child(Input::new(&self.hk_selection_input).small())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(theme.border)
                        .child(div().text_sm().child("输入翻译"))
                        .child(div().w(px(200.0)).child(Input::new(&self.hk_input_input).small())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(theme.border)
                        .child(div().text_sm().child("截图 OCR 翻译"))
                        .child(div().w(px(200.0)).child(Input::new(&self.hk_ocr_input).small())),
                )
                .child(
                    div().flex().justify_end().pt(px(6.0)).child(
                        Button::new("save-hotkeys-btn")
                            .small()
                            .primary()
                            .label("保存快捷键")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let s = this.hk_selection_input.read(cx).value().to_string();
                                let i = this.hk_input_input.read(cx).value().to_string();
                                let o = this.hk_ocr_input.read(cx).value().to_string();
                                this.config.update(|c| {
                                    c.hotkeys.selection_translate = s.trim().to_string();
                                    c.hotkeys.input_translate = i.trim().to_string();
                                    c.hotkeys.ocr_translate = o.trim().to_string();
                                });
                                this.notice = Some("快捷键已保存（重启应用生效）".to_string());
                                cx.notify();
                            })),
                    ),
                ),
        )
    }

    fn render_history_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().flex_1().child(Input::new(&self.history_search_input).small()))
                    .child(
                        Button::new("hist-search-btn")
                            .small()
                            .label("搜索")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reload_history(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("hist-clear-btn")
                            .small()
                            .danger()
                            .label("清空全部")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let _ = this.history.clear();
                                this.history_items.clear();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(self.history_items.iter().map(|rec| {
                        let rec_id = rec.id;
                        let copy_text = rec.result_text.clone();
                        let lang_pair = format!(
                            "{} → {}",
                            language_display_name(&rec.source_lang),
                            language_display_name(&rec.target_lang)
                        );
                        let time_str = Local
                            .timestamp_millis_opt(rec.timestamp_ms)
                            .single()
                            .map(|dt| dt.format("%m-%d %H:%M").to_string())
                            .unwrap_or_default();
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .p(px(12.0))
                            .rounded(px(10.0))
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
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
                                            .child(badge(rec.service_name.clone(), true, cx))
                                            .child(badge(lang_pair, false, cx))
                                            .when(!time_str.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.muted_foreground)
                                                        .child(time_str),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(4.0))
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "hcopy-{}",
                                                    rec.id
                                                )))
                                                .small()
                                                .ghost()
                                                .label("复制")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let _ = copy_to_clipboard(&copy_text);
                                                    this.notice = Some("已复制译文".to_string());
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "hdel-{}",
                                                    rec.id
                                                )))
                                                .small()
                                                .danger()
                                                .label("删除")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let _ = this.history.delete(rec_id);
                                                    this.reload_history(cx);
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            )
                            .child(div().text_sm().child(rec.source_text.clone()))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(rec.result_text.clone()),
                            )
                    })),
            )
    }

    fn render_backup_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let default_dir_str = default_backup_dir().to_string_lossy().to_string();
        let local_card = section_card(cx);
        let webdav_card = section_card(cx);

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .when_some(self.backup_status.clone(), |el, (msg, is_ok)| {
                el.child(
                    div()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(if is_ok { colors.success } else { colors.danger })
                        .bg(if is_ok {
                            colors.success.opacity(0.1)
                        } else {
                            colors.danger.opacity(0.1)
                        })
                        .text_xs()
                        .text_color(if is_ok { colors.success } else { colors.danger })
                        .child(msg),
                )
            })
            // Local Backup Card
            .child(
                local_card
                    .child(div().text_sm().child("本地导出与导入（含全部配置与翻译历史）"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(format!("默认备份目录：{}", default_dir_str)),
                    )
                    .child(Input::new(&self.local_backup_path_input).small())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                Button::new("local-export-btn")
                                    .small()
                                    .primary()
                                    .label("一键导出本地备份")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let custom = this
                                            .local_backup_path_input
                                            .read(cx)
                                            .value()
                                            .to_string();
                                        match export_to_file(
                                            &this.config,
                                            &this.history,
                                            Some(&custom),
                                        ) {
                                            Ok(path) => {
                                                this.backup_status = Some((
                                                    format!("已导出备份至：{}", path.display()),
                                                    true,
                                                ));
                                            }
                                            Err(e) => {
                                                this.backup_status =
                                                    Some((format!("导出失败：{}", e), false));
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("local-import-btn")
                                    .small()
                                    .label("从本地备份恢复")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let custom = this
                                            .local_backup_path_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        let target = if custom.is_empty() {
                                            find_latest_local_backup()
                                        } else {
                                            Some(PathBuf::from(custom))
                                        };
                                        match target {
                                            Some(path) => {
                                                match import_from_file(
                                                    &this.config,
                                                    &this.history,
                                                    &path,
                                                ) {
                                                    Ok((svc_cnt, hist_cnt)) => {
                                                        this.reload_history(cx);
                                                        this.backup_status = Some((
                                                            format!(
                                                                "已恢复 {} 个服务配置，新增合并 {} 条历史（来源：{}）",
                                                                svc_cnt,
                                                                hist_cnt,
                                                                path.display()
                                                            ),
                                                            true,
                                                        ));
                                                    }
                                                    Err(e) => {
                                                        this.backup_status = Some((
                                                            format!("导入失败：{}", e),
                                                            false,
                                                        ));
                                                    }
                                                }
                                            }
                                            None => {
                                                this.backup_status = Some((
                                                    "未找到本地备份文件，请先导出或填写 JSON 路径"
                                                        .to_string(),
                                                    false,
                                                ));
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("open-backup-dir-btn")
                                    .small()
                                    .ghost()
                                    .label("打开备份目录")
                                    .on_click(|_, _, _| {
                                        let dir = default_backup_dir();
                                        let _ = std::fs::create_dir_all(&dir);
                                        open_url(&dir.to_string_lossy());
                                    }),
                            ),
                    ),
            )
            // WebDAV Sync Card
            .child(
                webdav_card
                    .child(div().text_sm().child("WebDAV 云端同步（支持坚果云 / Nextcloud / Alist 等）"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(div().text_xs().text_color(colors.muted_foreground).child("WebDAV 目录地址"))
                            .child(Input::new(&self.webdav_url_input).small()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(div().text_xs().text_color(colors.muted_foreground).child("用户名"))
                                    .child(Input::new(&self.webdav_user_input).small()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(div().text_xs().text_color(colors.muted_foreground).child("应用密码"))
                                    .child(Input::new(&self.webdav_pass_input).small().mask_toggle()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(div().text_xs().text_color(colors.muted_foreground).child("远程备份文件名"))
                            .child(Input::new(&self.webdav_path_input).small()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .pt(px(4.0))
                            .child(
                                Button::new("wd-save-btn")
                                    .small()
                                    .ghost()
                                    .label("保存配置")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_webdav_config(cx);
                                        this.backup_status = Some(("WebDAV 配置已保存".to_string(), true));
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("wd-test-btn")
                                    .small()
                                    .label(if self.backup_busy { "处理中…" } else { "测试连接" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.backup_busy {
                                            return;
                                        }
                                        let wd = this.save_webdav_config(cx);
                                        this.backup_busy = true;
                                        this.backup_status = Some(("正在测试 WebDAV 连接…".to_string(), true));
                                        cx.notify();

                                        let (tx, rx) = async_channel::bounded(1);
                                        runtime().spawn(async move {
                                            let _ = tx.send(webdav_test(wd).await).await;
                                        });
                                        cx.spawn(async move |this, cx| {
                                            if let Ok(res) = rx.recv().await {
                                                let _ = this.update(cx, |this, cx| {
                                                    this.backup_busy = false;
                                                    this.backup_status = Some(match res {
                                                        Ok(msg) => (msg, true),
                                                        Err(e) => (e.to_string(), false),
                                                    });
                                                    cx.notify();
                                                });
                                            }
                                            Ok::<_, anyhow::Error>(())
                                        })
                                        .detach();
                                    })),
                            )
                            .child(
                                Button::new("wd-upload-btn")
                                    .small()
                                    .primary()
                                    .label("上传备份到云端")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.backup_busy {
                                            return;
                                        }
                                        let wd = this.save_webdav_config(cx);
                                        let cfg = this.config.clone();
                                        let hist = this.history.clone();
                                        this.backup_busy = true;
                                        this.backup_status = Some(("正在上传到 WebDAV…".to_string(), true));
                                        cx.notify();

                                        let (tx, rx) = async_channel::bounded(1);
                                        runtime().spawn(async move {
                                            let _ = tx.send(webdav_upload(cfg, hist, wd).await).await;
                                        });
                                        cx.spawn(async move |this, cx| {
                                            if let Ok(res) = rx.recv().await {
                                                let _ = this.update(cx, |this, cx| {
                                                    this.backup_busy = false;
                                                    this.backup_status = Some(match res {
                                                        Ok(msg) => (msg, true),
                                                        Err(e) => (e.to_string(), false),
                                                    });
                                                    cx.notify();
                                                });
                                            }
                                            Ok::<_, anyhow::Error>(())
                                        })
                                        .detach();
                                    })),
                            )
                            .child(
                                Button::new("wd-download-btn")
                                    .small()
                                    .label("从云端拉取恢复")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.backup_busy {
                                            return;
                                        }
                                        let wd = this.save_webdav_config(cx);
                                        let cfg = this.config.clone();
                                        let hist = this.history.clone();
                                        this.backup_busy = true;
                                        this.backup_status = Some(("正在从 WebDAV 拉取备份…".to_string(), true));
                                        cx.notify();

                                        let (tx, rx) = async_channel::bounded(1);
                                        runtime().spawn(async move {
                                            let _ = tx
                                                .send(webdav_download_and_restore(cfg, hist, wd).await)
                                                .await;
                                        });
                                        cx.spawn(async move |this, cx| {
                                            if let Ok(res) = rx.recv().await {
                                                let _ = this.update(cx, |this, cx| {
                                                    this.backup_busy = false;
                                                    match res {
                                                        Ok((svc_cnt, hist_cnt)) => {
                                                            this.reload_history(cx);
                                                            this.backup_status = Some((
                                                                format!(
                                                                    "已从云端恢复 {} 个服务配置，新增合并 {} 条历史",
                                                                    svc_cnt, hist_cnt
                                                                ),
                                                                true,
                                                            ));
                                                        }
                                                        Err(e) => {
                                                            this.backup_status =
                                                                Some((e.to_string(), false));
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                            Ok::<_, anyhow::Error>(())
                                        })
                                        .detach();
                                    })),
                            ),
                    ),
            )
    }

    fn render_about_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let cfg_path = self.config.config_path().to_string_lossy().to_string();

        section_card(cx)
            .child(div().text_lg().child("Pot GPUI"))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("纯 Rust + GPUI + gpui-component 构建的跨平台零 WebView 极速划词翻译工具。"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(badge("无 WebView2 开销", true, cx))
                    .child(badge("SnipDo 60828 兼容", true, cx))
                    .child(badge("AI 厂商一键预设", true, cx))
                    .child(badge("实时流式翻译", true, cx)),
            )
            .child(
                div()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("配置文件路径：{}", cfg_path)),
            )
    }
}

impl Render for ConfigWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let title = match self.active_tab {
            ConfigTab::Services => "服务与 AI 配置",
            ConfigTab::General => "常规与外观",
            ConfigTab::Translate => "翻译行为",
            ConfigTab::Hotkeys => "全局快捷键",
            ConfigTab::History => "翻译历史",
            ConfigTab::Backup => "备份与同步",
            ConfigTab::About => "关于应用",
        };

        let sidebar = self.render_sidebar(cx);
        let notice_badge = self.notice.clone().map(|note| badge(note, true, cx));
        let content = match self.active_tab {
            ConfigTab::Services => self.render_services_tab(cx).into_any_element(),
            ConfigTab::General => self.render_general_tab(cx).into_any_element(),
            ConfigTab::Translate => self.render_translate_tab(cx).into_any_element(),
            ConfigTab::Hotkeys => self.render_hotkeys_tab(cx).into_any_element(),
            ConfigTab::History => self.render_history_tab(cx).into_any_element(),
            ConfigTab::Backup => self.render_backup_tab(cx).into_any_element(),
            ConfigTab::About => self.render_about_tab(cx).into_any_element(),
        };

        div()
            .flex()
            .size_full()
            .bg(colors.sidebar)
            .text_color(colors.foreground)
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(colors.secondary.opacity(0.35))
                    // Header
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(20.0))
                            .py(px(14.0))
                            .border_b_1()
                            .border_color(colors.border)
                            .bg(colors.background)
                            .child(div().text_base().child(title))
                            .when_some(notice_badge, |el, b| el.child(b)),
                    )
                    // Scrollable Main Content
                    .child(
                        div()
                            .id("config-main-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(20.0))
                            .child(content),
                    ),
            )
    }
}
