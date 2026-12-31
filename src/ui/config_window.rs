use chrono::{Local, TimeZone};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Entity, FontWeight, KeyDownEvent, SharedString,
    Subscription, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, TitleBar};
use std::path::PathBuf;

use crate::config::{
    AppConfig, AutoCopyMode, ConfigStore, HotkeyConfig, ProxyConfig, ProxyMode, ServiceInstance,
    ServiceKind, ThemePreference, ThemePreset, UiDensity, WebDavConfig,
};
use crate::event::{emit, AppEvent};
use crate::services::{
    build_http_client, language_display_name, sync_http_proxy, test_proxy_connection,
    SUPPORTED_LANGUAGES,
};
use crate::storage::backup::{
    default_backup_dir, export_to_file, find_latest_local_backup, import_from_file,
    webdav_download_and_restore, webdav_test, webdav_upload,
};
use crate::storage::history::{HistoryRecord, HistoryStore};
use crate::system::hotkey::format_gpui_keystroke;
use crate::system::{
    copy_to_clipboard, export_snipdo_plugin, install_snipdo_plugin, open_url,
    reveal_in_file_manager, runtime,
};
use crate::ui::ai_setup_panel::AiSetupPanel;
use crate::ui::theme::{
    accent_text, active_theme, apply_selected_surface, apply_theme, danger_text, faint_ink,
    neutral_hover, pebrel_card, settings_hairline, settings_surfaces, theme_preview_swatch,
    TEXT_BODY, TEXT_BRAND, TEXT_LEAD, TEXT_META, TEXT_PANE_TITLE,
};
use crate::ui::widgets::{
    desc_styled_text, render_toast_layer, toast_error, toast_info, toast_success, toast_warning,
    FocusUnderline, PebrelSwitch, SegmentedControl, UiButton,
};
use crate::ui::kbd_chip;

const SIDEBAR_WIDTH: f32 = 228.0;
const TITLEBAR_HEIGHT: f32 = 44.0;
const CONTENT_MAX_WIDTH: f32 = 840.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigTab {
    Services,
    General,
    Translate,
    Hotkeys,
    Proxy,
    History,
    Backup,
    About,
}

impl ConfigTab {
    const ALL: [Self; 8] = [
        Self::Services,
        Self::General,
        Self::Translate,
        Self::Hotkeys,
        Self::Proxy,
        Self::History,
        Self::Backup,
        Self::About,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Services => "服务与 AI",
            Self::General => "常规与外观",
            Self::Translate => "翻译行为",
            Self::Hotkeys => "全局快捷键",
            Self::Proxy => "网络代理",
            Self::History => "翻译历史",
            Self::Backup => "备份与同步",
            Self::About => "关于应用",
        }
    }

    const fn subtitle(self) -> &'static str {
        match self {
            Self::Services => "管理并发翻译引擎、AI 模型接口与执行优先级",
            Self::General => "定制外观配色、界面密度与本地 HTTP 扩展端口",
            Self::Translate => "配置默认语言对、Markdown 渲染与浮窗交互行为",
            Self::Hotkeys => "点击键帽录制全局热键，修改后立即生效",
            Self::Proxy => "配置系统代理、直连或自定义 HTTP / SOCKS5 代理，修改后即时生效",
            Self::History => "检索、复用或管理本地保存的翻译记录",
            Self::Backup => "导出本地 JSON 备份或通过 WebDAV 云端同步配置",
            Self::About => "查看应用版本信息与本地配置文件位置",
        }
    }

    const fn group(self) -> &'static str {
        match self {
            Self::Services | Self::General => "核心",
            Self::Translate | Self::Hotkeys => "工作流",
            Self::Proxy | Self::History | Self::Backup | Self::About => "数据与系统",
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Services => IconName::Bot,
            Self::General => IconName::Palette,
            Self::Translate => IconName::ALargeSmall,
            Self::Hotkeys => IconName::SquareTerminal,
            Self::Proxy => IconName::Globe,
            Self::History => IconName::BookOpen,
            Self::Backup => IconName::Inbox,
            Self::About => IconName::Info,
        }
    }

    const fn search_terms(self) -> &'static str {
        match self {
            Self::Services => "服务 ai 引擎 模型 provider api key deepseek openai gemini ollama google bing deepl 硅基流动 智谱 通义 kimi 豆包 groq 翻译接口",
            Self::General => "常规 外观 主题 theme apple editorial stone ink 浅色 深色 跟随系统 nord warm sand catppuccin breeze mint silver slate glass 密度 compact standard 重置 恢复默认 端口 port 60828 snipdo popclip quicker http 插件 pbar 扩展 安装 导出",
            Self::Translate => "翻译 行为 语言 目标语言 第二语言 markdown 渲染 自动复制 copy 换行 pdf 置顶 always on top 失焦 关闭 鼠标 跟随 enter 回车",
            Self::Hotkeys => "全局 快捷键 热键 hotkey shortcut keymap 划词 输入 截图 ocr 录制 alt ctrl shift",
            Self::Proxy => "网络 代理 proxy http https socks socks5 clash v2ray mihomo singbox 直连 系统代理 绕过 no_proxy 连通性",
            Self::History => "历史 记录 history sqlite 搜索 译文 原文 清空",
            Self::Backup => "备份 同步 backup sync 导出 导入 json webdav 坚果云 nextcloud alist 云端 恢复",
            Self::About => "关于 应用 about version 版本 配置文件 路径 rust gpui apple hig",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeySlot {
    Selection,
    Input,
    Ocr,
}

pub struct ConfigWindow {
    config: ConfigStore,
    history: HistoryStore,
    active_tab: ConfigTab,
    sidebar_collapsed: bool,
    search_origin_tab: Option<ConfigTab>,
    confirm_reset_all: bool,
    confirm_clear_history: bool,
    confirm_delete_service: Option<String>,

    // Global Pebrel settings search + animated focus underline
    search_input: Entity<InputState>,
    search_focus: FocusUnderline,

    // Interactive hotkey capture state
    recording_hotkey: Option<HotkeySlot>,

    // Active AI quick-setup / editor panel
    ai_editor: Option<Entity<AiSetupPanel>>,

    // Form inputs
    port_input: Entity<InputState>,
    history_search_input: Entity<InputState>,

    // Network proxy form inputs
    proxy_url_input: Entity<InputState>,
    proxy_user_input: Entity<InputState>,
    proxy_pass_input: Entity<InputState>,
    proxy_no_proxy_input: Entity<InputState>,
    proxy_busy: bool,
    proxy_status: Option<(String, bool)>,

    // Backup & WebDAV form inputs
    local_backup_path_input: Entity<InputState>,
    webdav_url_input: Entity<InputState>,
    webdav_user_input: Entity<InputState>,
    webdav_pass_input: Entity<InputState>,
    webdav_path_input: Entity<InputState>,
    backup_busy: bool,
    backup_status: Option<(String, bool)>,

    history_items: Vec<HistoryRecord>,
    _subscriptions: Vec<Subscription>,
}

impl ConfigWindow {
    pub fn new(
        config: ConfigStore,
        history: HistoryStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cfg = config.get();

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("搜索设置…")
        });
        let port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("60828")
                .default_value(cfg.server_port.to_string())
        });
        let history_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("实时搜索原文或译文…")
        });

        let proxy_url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("http://127.0.0.1:7890 或 socks5://127.0.0.1:10808")
                .default_value(cfg.proxy.url.clone())
        });
        let proxy_user_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("代理用户名（留空表示无需认证）")
                .default_value(cfg.proxy.username.clone())
        });
        let proxy_pass_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("代理密码（可选）")
                .masked(true)
                .default_value(cfg.proxy.password.clone())
        });
        let proxy_no_proxy_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("localhost,127.0.0.1,::1")
                .default_value(cfg.proxy.no_proxy.clone())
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

        let search_sub = cx.subscribe_in(
            &search_input,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Focus => {
                    this.search_focus.set_focused(true);
                    this.recording_hotkey = None;
                    cx.notify();
                }
                InputEvent::Blur => {
                    this.search_focus.set_focused(false);
                    cx.notify();
                }
                InputEvent::Change => {
                    this.update_settings_search(cx);
                }
                _ => {}
            },
        );

        let hist_sub = cx.subscribe_in(
            &history_search_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
                    this.reload_history(cx);
                    cx.notify();
                }
            },
        );

        let cfg_for_appearance = config.clone();
        let appearance_sub = window.observe_window_appearance(move |window, cx| {
            let current = cfg_for_appearance.get();
            if current.theme == ThemePreference::System {
                apply_theme(current.theme, current.theme_preset, Some(window), cx);
            }
        });

        let history_items = history.list_recent("", 60);

        Self {
            config,
            history,
            active_tab: ConfigTab::Services,
            sidebar_collapsed: false,
            search_origin_tab: None,
            confirm_reset_all: false,
            confirm_clear_history: false,
            confirm_delete_service: None,
            search_input,
            search_focus: FocusUnderline::default(),
            recording_hotkey: None,
            ai_editor: None,
            port_input,
            history_search_input,
            proxy_url_input,
            proxy_user_input,
            proxy_pass_input,
            proxy_no_proxy_input,
            proxy_busy: false,
            proxy_status: None,
            local_backup_path_input,
            webdav_url_input,
            webdav_user_input,
            webdav_pass_input,
            webdav_path_input,
            backup_busy: false,
            backup_status: None,
            history_items,
            _subscriptions: vec![search_sub, hist_sub, appearance_sub],
        }
    }

    fn update_settings_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().trim().to_string();
        if !query.is_empty() {
            let _ = self.search_origin_tab.get_or_insert(self.active_tab);
            let matched = matching_tabs(&query);
            if let Some(&first) = matched.first() {
                if !matched.contains(&self.active_tab) {
                    self.active_tab = first;
                }
            }
        } else if let Some(origin) = self.search_origin_tab.take() {
            self.active_tab = origin;
        }
        cx.notify();
    }

    fn row_pad_y(&self) -> f32 {
        match self.config.get().density {
            UiDensity::Compact => 9.0,
            UiDensity::Standard => 12.5,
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

    fn current_proxy_config(&self, cx: &Context<Self>) -> ProxyConfig {
        let mode = self.config.get().proxy.mode;
        ProxyConfig {
            mode,
            url: self.proxy_url_input.read(cx).value().trim().to_string(),
            username: self.proxy_user_input.read(cx).value().trim().to_string(),
            password: self.proxy_pass_input.read(cx).value().to_string(),
            no_proxy: self
                .proxy_no_proxy_input
                .read(cx)
                .value()
                .trim()
                .to_string(),
        }
    }

    fn save_proxy_config(&mut self, cx: &mut Context<Self>) -> Result<ProxyConfig, String> {
        let proxy = self.current_proxy_config(cx);
        if proxy.mode == ProxyMode::Custom {
            if let Err(err) = build_http_client(
                &proxy,
                std::time::Duration::from_secs(5),
                std::time::Duration::from_secs(10),
            ) {
                return Err(err.to_string());
            }
        }
        self.config.update(|c| c.proxy = proxy.clone());
        sync_http_proxy(&proxy);
        Ok(proxy)
    }

    fn trigger_proxy_test(&mut self, cx: &mut Context<Self>) {
        if self.proxy_busy {
            return;
        }
        let proxy = self.current_proxy_config(cx);
        if proxy.mode == ProxyMode::Custom {
            if let Err(err) = build_http_client(
                &proxy,
                std::time::Duration::from_secs(5),
                std::time::Duration::from_secs(10),
            ) {
                self.proxy_status = Some((err.to_string(), false));
                cx.notify();
                return;
            }
        }
        self.proxy_busy = true;
        self.proxy_status = Some(("正在测试网络代理连通性…".to_string(), true));
        cx.notify();

        let (tx, rx) = async_channel::bounded(1);
        runtime().spawn(async move {
            let _ = tx.send(test_proxy_connection(proxy).await).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.proxy_busy = false;
                    this.proxy_status = Some(match res {
                        Ok(msg) => (msg, true),
                        Err(e) => (e.to_string(), false),
                    });
                    cx.notify();
                });
            }
            Ok::<_, anyhow::Error>(())
        })
        .detach();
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

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(slot) = self.recording_hotkey {
            cx.stop_propagation();

            if event.keystroke.key == "escape" {
                self.recording_hotkey = None;
                toast_info(window, cx, "已取消快捷键录制");
                cx.notify();
                return;
            }

            if let Some(formatted) = format_gpui_keystroke(&event.keystroke) {
                let formatted_copy = formatted.clone();
                self.config.update(|c| match slot {
                    HotkeySlot::Selection => c.hotkeys.selection_translate = formatted_copy,
                    HotkeySlot::Input => c.hotkeys.input_translate = formatted_copy,
                    HotkeySlot::Ocr => c.hotkeys.ocr_translate = formatted_copy,
                });
                self.recording_hotkey = None;
                toast_success(
                    window,
                    cx,
                    format!("快捷键已更新为 {}（已即时生效）", formatted),
                );
                cx.notify();
            }
            return;
        }

        // Esc cancels pending destructive confirmations or closes inline AI editor (`Agency`)
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        if key == "escape" {
            let mut changed = false;
            if self.confirm_reset_all {
                self.confirm_reset_all = false;
                changed = true;
            }
            if self.confirm_clear_history {
                self.confirm_clear_history = false;
                changed = true;
            }
            if self.confirm_delete_service.take().is_some() {
                changed = true;
            }
            if !changed && self.ai_editor.take().is_some() {
                changed = true;
            }
            if changed {
                cx.notify();
            }
            return;
        }

        // Ctrl+B / Cmd+B toggles collapsible sidebar (`sidebars.md › Best practices`)
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key.eq_ignore_ascii_case("b") {
            self.sidebar_collapsed = !self.sidebar_collapsed;
            cx.notify();
            return;
        }

        // Ctrl+F / Cmd+F reveals sidebar and focuses settings search (`keyboards.md`)
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key.eq_ignore_ascii_case("f") {
            self.sidebar_collapsed = false;
            self.search_input.update(cx, |s, cx| s.focus(window, cx));
            cx.notify();
            return;
        }

        // Ctrl+1..7 / Cmd+1..7 switches directly between settings panes
        if (mods.control || mods.platform) && !mods.alt && !mods.shift && key.len() == 1 {
            if let Some(digit) = key.chars().next().and_then(|c| c.to_digit(10)) {
                let idx = (digit as usize).saturating_sub(1);
                if let Some(&tab) = ConfigTab::ALL.get(idx) {
                    self.active_tab = tab;
                    self.confirm_reset_all = false;
                    self.confirm_clear_history = false;
                    self.confirm_delete_service = None;
                    if tab == ConfigTab::History {
                        self.reload_history(cx);
                    }
                    cx.notify();
                }
            }
        }
    }

    // ── Apple HIG Grouped Settings Primitives ─────────────────────────────────

    /// Grouped settings card: inset-aligned section header above an elevated card,
    /// with 16px-inset hairline dividers between rows.
    fn card_group(
        &self,
        title: &'static str,
        rows: Vec<AnyElement>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let divider = settings_hairline(cx);

        let mut card = pebrel_card(cx);
        for (ix, row) in rows.into_iter().enumerate() {
            if ix > 0 {
                card = card.child(div().h(px(1.0)).mx(px(16.0)).flex_shrink_0().bg(divider));
            }
            card = card.child(row);
        }

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .pl(px(14.0))
                    .pb(px(7.0))
                    .text_size(px(TEXT_META))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(title),
            )
            .child(card)
            .into_any_element()
    }

    /// Pebrel setting row: label + optional inline `Undo2` reset button (when `dirty`) +
    /// backtick-aware description on the left; right-aligned control column on the right.
    fn setting_row(
        &self,
        key: &'static str,
        label: &'static str,
        desc: &'static str,
        dirty: bool,
        on_reset: Option<Box<dyn Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static>>,
        control: impl IntoElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let is_dark = cx.theme().is_dark();
        let pad_y = self.row_pad_y();
        let hover_group = SharedString::from(format!("srow-{}", key));
        let mut title_hover = colors.foreground;
        title_hover.l =
            (title_hover.l + if is_dark { 0.035 } else { -0.035 }).clamp(0.0, 1.0);
        let detail_hover = colors.muted_foreground.blend(colors.foreground.opacity(0.18));

        let reset_btn = if dirty {
            on_reset.map(|cb| {
                let id = SharedString::from(format!("sreset-{}", key));
                UiButton::new(id)
                    .inline_icon()
                    .ghost()
                    .tooltip("恢复默认值")
                    .icon(IconName::Undo2)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cb(this, window, cx);
                    }))
                    .into_any_element()
            })
        } else {
            None
        };

        let left_col = div()
            .flex_1()
            .min_w(px(180.0))
            .flex()
            .flex_col()
            .gap(px(3.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(TEXT_BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.foreground)
                            .group_hover(hover_group.clone(), move |s| s.text_color(title_hover))
                            .child(label),
                    )
                    .children(reset_btn),
            )
            .when(!desc.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(TEXT_META))
                        .text_color(colors.muted_foreground)
                        .group_hover(hover_group.clone(), move |s| s.text_color(detail_hover))
                        .child(desc_styled_text(desc, cx)),
                )
            });

        div()
            .id(SharedString::from(format!("srow-box-{}", key)))
            .group(hover_group)
            .w_full()
            .px(px(16.0))
            .py(px(pad_y))
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(14.0))
            .child(left_col)
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(control),
            )
            .into_any_element()
    }

    // ── Sidebar (Pebrel nav_view + search_header) ─────────────────────────────

    fn render_sidebar(&self, sidebar_bg: gpui::Hsla, cx: &Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let faint = faint_ink(cx);
        let hover_bg = neutral_hover(cx);
        let hairline = settings_hairline(cx);

        let query = self.search_input.read(cx).value().trim().to_string();
        let searching = !query.is_empty();
        let visible_tabs = matching_tabs(&query);

        let mut nav_list = div()
            .id("settings-nav-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0));

        if visible_tabs.is_empty() {
            nav_list = nav_list.child(
                div()
                    .px(px(12.0))
                    .py(px(20.0))
                    .text_size(px(TEXT_META))
                    .text_color(faint)
                    .child("未找到匹配的设置项"),
            );
        } else {
            let mut prev_group: Option<&'static str> = None;
            for tab in visible_tabs {
                if !searching {
                    let grp = tab.group();
                    if prev_group != Some(grp) {
                        nav_list = nav_list.child(
                            div()
                                .px(px(12.0))
                                .pt(px(if prev_group.is_some() { 14.0 } else { 4.0 }))
                                .pb(px(4.0))
                                .text_size(px(TEXT_META))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(faint)
                                .child(grp),
                        );
                        prev_group = Some(grp);
                    }
                }

                let active = self.active_tab == tab;
                let fg = colors.foreground;
                let accent_fg = accent_text(cx);
                let enabled_services_count = if tab == ConfigTab::Services {
                    Some(
                        self.config
                            .get()
                            .services
                            .iter()
                            .filter(|s| s.enabled)
                            .count(),
                    )
                } else {
                    None
                };
                nav_list = nav_list.child(
                    div()
                        .id(SharedString::from(format!("nav-{:?}", tab)))
                        .relative()
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .text_size(px(TEXT_BODY))
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .when(active, |el| {
                            apply_selected_surface(el, false, cx).text_color(fg)
                        })
                        .when(!active, |el| {
                            el.text_color(colors.muted_foreground)
                                .hover(move |s| s.bg(hover_bg).text_color(fg))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.active_tab = tab;
                            this.recording_hotkey = None;
                            this.confirm_reset_all = false;
                            this.confirm_clear_history = false;
                            this.confirm_delete_service = None;
                            if tab == ConfigTab::History {
                                this.reload_history(cx);
                            }
                            cx.notify();
                        }))
                        // Shape + position active indicator (`accessibility.md › Vision`: never color alone)
                        .when(active, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(2.5))
                                    .top(px(8.0))
                                    .bottom(px(8.0))
                                    .w(px(2.5))
                                    .rounded_full()
                                    .bg(colors.primary),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .pl(px(if active { 4.0 } else { 0.0 }))
                                .child(
                                    Icon::new(tab.icon())
                                        .size(px(15.0))
                                        .text_color(if active {
                                            accent_fg
                                        } else {
                                            colors.muted_foreground
                                        }),
                                )
                                .child(tab.label()),
                        )
                        .when_some(enabled_services_count, |el, count| {
                            el.child(
                                div()
                                    .text_size(px(TEXT_META))
                                    .text_color(faint)
                                    .child(format!("{}", count)),
                            )
                        }),
                );
            }
        }

        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(sidebar_bg)
            .px(px(10.0))
            .pt(px(8.0))
            .pb(px(12.0))
            .gap(px(8.0))
            // Frameless Search Header with Animated Focus Underline
            .child(
                div()
                    .relative()
                    .mx(px(2.0))
                    .mb(px(4.0))
                    .pb(px(2.0))
                    .child(
                        Input::new(&self.search_input)
                            .appearance(false)
                            .focus_bordered(false)
                            .small()
                            .cleanable(true)
                            .prefix(
                                Icon::new(IconName::Search)
                                    .size(px(14.0))
                                    .text_color(colors.muted_foreground),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .w_full()
                            .h(px(1.0))
                            .bg(hairline),
                    )
                    .child(self.search_focus.render_line(colors.primary)),
            )
            // Scrollable Navigation Groups (no critical actions pinned at sidebar bottom per `sidebars.md`)
            .child(nav_list)
    }

    // ── Tab 1: Services & AI ──────────────────────────────────────────────────

    fn render_services_tab(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let faint = faint_ink(cx);
        let hairline = settings_hairline(cx);
        let cfg = self.config.get();

        let mut root = div().flex().flex_col().gap(px(18.0));

        // Focused Action Bar: single primary CTA + quiet inline built-in engine row (no button wall)
        root = root.child(
            pebrel_card(cx)
                .px(px(16.0))
                .py(px(14.0))
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(TEXT_LEAD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("添加翻译引擎"),
                                )
                                .child(
                                    div()
                                        .text_size(px(TEXT_META))
                                        .text_color(theme.muted_foreground)
                                        .child("启用多个引擎后，浮窗将并行流式对照输出"),
                                ),
                        )
                        .child(
                            UiButton::new("quick-add-ai-btn")
                                .md()
                                .primary()
                                .icon(IconName::Plus)
                                .label("添加 AI 引擎")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_ai_editor(None, window, cx);
                                })),
                        ),
                )
                .child(div().h(px(1.0)).w_full().bg(hairline))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(TEXT_META))
                                .text_color(faint)
                                .child("快速添加免配置引擎："),
                        )
                        .child(
                            UiButton::new("add-google-btn")
                                .sm()
                                .subtle()
                                .icon(IconName::Plus)
                                .label("谷歌翻译")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.config.update(|c| {
                                        c.services.push(ServiceInstance::new_builtin(
                                            ServiceKind::GoogleFree,
                                        ));
                                    });
                                    toast_success(window, cx, "已添加谷歌翻译");
                                    cx.notify();
                                })),
                        )
                        .child(
                            UiButton::new("add-bing-btn")
                                .sm()
                                .subtle()
                                .icon(IconName::Plus)
                                .label("必应翻译")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.config.update(|c| {
                                        c.services.push(ServiceInstance::new_builtin(
                                            ServiceKind::BingFree,
                                        ));
                                    });
                                    toast_success(window, cx, "已添加必应翻译");
                                    cx.notify();
                                })),
                        )
                        .child(
                            UiButton::new("add-deepl-btn")
                                .sm()
                                .subtle()
                                .icon(IconName::Plus)
                                .label("DeepL / DeepLX")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.config.update(|c| {
                                        c.services.push(ServiceInstance::new_builtin(
                                            ServiceKind::DeepL,
                                        ));
                                    });
                                    toast_success(window, cx, "已添加 DeepL / DeepLX");
                                    cx.notify();
                                })),
                        ),
                ),
        );

        // Inline AI Quick Setup / Editor Panel
        if let Some(editor) = &self.ai_editor {
            let editor_for_save = editor.clone();
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(editor.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                UiButton::new("ai-editor-cancel")
                                    .md()
                                    .subtle()
                                    .label("取消")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai_editor = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                UiButton::new("ai-editor-save")
                                    .md()
                                    .primary()
                                    .icon(IconName::Check)
                                    .label("保存并启用")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        editor_for_save.update(cx, |panel, cx| {
                                            panel.save_current(cx);
                                        });
                                        this.ai_editor = None;
                                        toast_success(window, cx, "AI 服务已保存并启用");
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        // Configured Service Rows inside a single Pebrel Group Card
        let total = cfg.services.len();
        let pad_y = self.row_pad_y();
        let rows: Vec<AnyElement> = cfg
            .services
            .into_iter()
            .enumerate()
            .map(|(idx, svc)| {
                let svc_id = svc.id.clone();
                let svc_id_del = svc.id.clone();
                let svc_id_up = svc.id.clone();
                let svc_id_down = svc.id.clone();
                let svc_name_del = svc.name.clone();
                let svc_for_edit = svc.clone();
                let is_ai = svc.kind.is_ai();

                let meta_desc = {
                    let mut parts: Vec<String> = Vec::new();
                    if is_ai {
                        parts.push("AI".to_string());
                    }
                    if !svc.model.is_empty() {
                        parts.push(svc.model.clone());
                    }
                    if !svc.enabled {
                        parts.push("已停用".to_string());
                    }
                    parts.join(" · ")
                };

                div()
                    .w_full()
                    .px(px(16.0))
                    .py(px(pad_y))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .when(!svc.enabled, |el| el.opacity(0.68))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(TEXT_BODY))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if svc.enabled {
                                                theme.foreground
                                            } else {
                                                theme.muted_foreground
                                            })
                                            .child(svc.name.clone()),
                                    )
                                    .when(!meta_desc.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_size(px(TEXT_META))
                                                .text_color(faint)
                                                .child(meta_desc),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXT_META))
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
                                    UiButton::new(SharedString::from(format!("up-{}", svc.id)))
                                        .sm()
                                        .ghost()
                                        .icon(IconName::ArrowUp)
                                        .tooltip("上移优先级")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.config.update(|c| {
                                                if let Some(p) = c
                                                    .services
                                                    .iter()
                                                    .position(|s| s.id == svc_id_up)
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
                            .when(idx + 1 < total, |el| {
                                el.child(
                                    UiButton::new(SharedString::from(format!("down-{}", svc.id)))
                                        .sm()
                                        .ghost()
                                        .icon(IconName::ArrowDown)
                                        .tooltip("下移优先级")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.config.update(|c| {
                                                if let Some(p) = c
                                                    .services
                                                    .iter()
                                                    .position(|s| s.id == svc_id_down)
                                                {
                                                    if p + 1 < c.services.len() {
                                                        c.services.swap(p, p + 1);
                                                    }
                                                }
                                            });
                                            cx.notify();
                                        })),
                                )
                            })
                            .when(is_ai, |el| {
                                el.child(
                                    UiButton::new(SharedString::from(format!("edit-{}", svc.id)))
                                        .sm()
                                        .subtle()
                                        .icon(IconName::Settings2)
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
                                let confirming = self
                                    .confirm_delete_service
                                    .as_deref()
                                    == Some(svc.id.as_str());
                                let svc_id_ask = svc.id.clone();
                                if confirming {
                                    el.child(
                                        UiButton::new(SharedString::from(format!(
                                            "del-cancel-{}",
                                            svc.id
                                        )))
                                        .sm()
                                        .subtle()
                                        .label("取消")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_delete_service = None;
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        UiButton::new(SharedString::from(format!(
                                            "del-confirm-{}",
                                            svc.id
                                        )))
                                        .sm()
                                        .danger()
                                        .label("确认删除")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.confirm_delete_service = None;
                                            this.config.update(|c| {
                                                c.services.retain(|s| s.id != svc_id_del);
                                            });
                                            toast_info(
                                                window,
                                                cx,
                                                format!("已移除「{}」", svc_name_del),
                                            );
                                            cx.notify();
                                        })),
                                    )
                                } else {
                                    el.child(
                                        UiButton::new(SharedString::from(format!(
                                            "del-{}",
                                            svc.id
                                        )))
                                        .sm()
                                        .danger_ghost()
                                        .icon(IconName::Delete)
                                        .tooltip("删除此引擎")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.confirm_delete_service =
                                                Some(svc_id_ask.clone());
                                            cx.notify();
                                        })),
                                    )
                                }
                            })
                            .child(
                                PebrelSwitch::new(SharedString::from(format!("en-{}", svc.id)))
                                    .small()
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
                            ),
                    )
                    .into_any_element()
            })
            .collect();

        root = root.child(self.card_group("已配置引擎", rows, cx));
        root.into_any_element()
    }

    // ── Tab 2: General & Appearance (Pebrel Visual Theme Picker) ──────────────

    fn render_general_tab(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let cfg = self.config.get();
        let defaults = AppConfig::default();
        let resolved_preset = active_theme(cx).resolved_preset;
        let view = cx.entity().clone();
        let hover_bg = neutral_hover(cx);
        let hairline = settings_hairline(cx);

        let mode_idx = match cfg.theme {
            ThemePreference::System => 0,
            ThemePreference::Light => 1,
            ThemePreference::Dark => 2,
        };
        let density_idx = match cfg.density {
            UiDensity::Standard => 0,
            UiDensity::Compact => 1,
        };

        let view_mode = view.clone();
        let mode_row = self.setting_row(
            "theme-mode",
            "外观模式",
            "开启 `跟随系统` 时，将自动在当前主题家族的浅色与深色版本间配对切换。",
            cfg.theme != defaults.theme,
            Some(Box::new(|this, window, cx| {
                this.config.update(|c| c.theme = ThemePreference::System);
                let c = this.config.get();
                apply_theme(c.theme, c.theme_preset, Some(window), cx);
                cx.notify();
            })),
            SegmentedControl::new(
                "pref-theme-mode",
                ["跟随系统", "浅色", "深色"],
                mode_idx,
                move |ix, window, cx| {
                    let next = match ix {
                        0 => ThemePreference::System,
                        1 => ThemePreference::Light,
                        _ => ThemePreference::Dark,
                    };
                    view_mode.update(cx, |this, cx| {
                        this.config.update(|c| c.theme = next);
                        let c = this.config.get();
                        apply_theme(c.theme, c.theme_preset, Some(window), cx);
                        cx.notify();
                    });
                },
            ),
            cx,
        );

        let view_density = view.clone();
        let density_row = self.setting_row(
            "ui-density",
            "界面密度",
            "紧凑模式收紧设置行留白，同时保留完整字号与点击命中区域。",
            cfg.density != defaults.density,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.density = UiDensity::Standard);
                cx.notify();
            })),
            SegmentedControl::new(
                "pref-ui-density",
                ["标准", "紧凑"],
                density_idx,
                move |ix, _, cx| {
                    let next = if ix == 0 {
                        UiDensity::Standard
                    } else {
                        UiDensity::Compact
                    };
                    view_density.update(cx, |this, cx| {
                        this.config.update(|c| c.density = next);
                        cx.notify();
                    });
                },
            ),
            cx,
        );

        // 16-Theme Miniature Visual Picker grouped into Featured (Apple / Editorial) & Classic palettes
        let accent_fg = accent_text(cx);
        let faint = faint_ink(cx);
        let featured_presets = [
            ThemePreset::AppleLight,
            ThemePreset::AppleDark,
            ThemePreset::EditorialStone,
            ThemePreset::EditorialInk,
        ];
        let classic_presets: Vec<ThemePreset> = ThemePreset::ALL
            .into_iter()
            .filter(|p| !featured_presets.contains(p))
            .collect();

        let render_preset_card = |preset: ThemePreset| {
            let active = resolved_preset == preset;
            div()
                .id(SharedString::from(format!("theme-card-{:?}", preset)))
                .w(px(172.0))
                .p(px(7.0))
                .rounded(px(10.0))
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .when(active, |el| apply_selected_surface(el, true, cx))
                .when(!active, |el| {
                    el.border_1()
                        .border_color(hairline)
                        .hover(move |s| s.bg(hover_bg))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    let mode = if preset.is_light() {
                        ThemePreference::Light
                    } else {
                        ThemePreference::Dark
                    };
                    this.config.update(|c| {
                        c.theme_preset = preset;
                        c.theme = mode;
                    });
                    apply_theme(mode, preset, Some(window), cx);
                    toast_info(window, cx, format!("已切换主题：{}", preset.label()));
                    cx.notify();
                }))
                .child(theme_preview_swatch(preset))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(2.0))
                        .child(
                            div()
                                .text_size(px(TEXT_META))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active {
                                    theme.foreground
                                } else {
                                    theme.muted_foreground
                                })
                                .child(preset.short_label()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(3.0))
                                .child(
                                    Icon::new(if preset.is_light() {
                                        IconName::Sun
                                    } else {
                                        IconName::Moon
                                    })
                                    .size(px(11.0))
                                    .text_color(if active { accent_fg } else { faint }),
                                )
                                .when(active, |el| {
                                    el.child(
                                        Icon::new(IconName::Check)
                                            .size(px(12.0))
                                            .text_color(accent_fg),
                                    )
                                }),
                        ),
                )
        };

        let theme_grid_row = div()
            .w_full()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(TEXT_BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("配色主题"),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXT_META))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "共 16 套语义配色 · 当前生效：{}",
                                        resolved_preset.label()
                                    )),
                            ),
                    )
                    .when(cfg.theme_preset != defaults.theme_preset, |el| {
                        el.child(
                            UiButton::new("reset-theme-preset")
                                .sm()
                                .subtle()
                                .icon(IconName::Undo2)
                                .label("恢复默认 Apple")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.config.update(|c| {
                                        c.theme_preset = ThemePreset::AppleLight;
                                        c.theme = ThemePreference::System;
                                    });
                                    apply_theme(
                                        ThemePreference::System,
                                        ThemePreset::AppleLight,
                                        Some(window),
                                        cx,
                                    );
                                    toast_info(window, cx, "已恢复默认 Apple 主题");
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(faint)
                            .child("精选推荐"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(10.0))
                            .children(featured_presets.into_iter().map(&render_preset_card)),
                    ),
            )
            .child(div().h(px(1.0)).w_full().bg(hairline))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(faint)
                            .child("经典低饱和配色"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(10.0))
                            .children(classic_presets.into_iter().map(render_preset_card)),
                    ),
            )
            .into_any_element();

        // HTTP Server Port Row
        let port_row = self.setting_row(
            "server-port",
            "SnipDo / HTTP 监听端口",
            "监听 `127.0.0.1:60828`，完全兼容 SnipDo、PopClip 与 Quicker 扩展（修改后重启生效）。",
            cfg.server_port != defaults.server_port,
            Some(Box::new(|this, window, cx| {
                this.config.update(|c| c.server_port = 60828);
                this.port_input
                    .update(cx, |s, cx| s.set_value("60828", window, cx));
                toast_info(window, cx, "已恢复默认端口 60828");
                cx.notify();
            })),
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w(px(196.0))
                .child(Input::new(&self.port_input))
                .child(
                    UiButton::new("save-port-btn")
                        .md()
                        .primary()
                        .label("保存")
                        .on_click(cx.listener(|this, _, window, cx| {
                            let raw = this.port_input.read(cx).value().to_string();
                            if let Ok(port) = raw.trim().parse::<u16>() {
                                this.config.update(|c| c.server_port = port);
                                toast_success(
                                    window,
                                    cx,
                                    format!("端口已保存为 {}（重启生效）", port),
                                );
                                cx.notify();
                            } else {
                                toast_error(window, cx, "请输入有效的端口号 (1-65535)");
                            }
                        })),
                ),
            cx,
        );

        let snipdo_plugin_row = self.setting_row(
            "snipdo-plugin",
            "SnipDo 划词插件",
            "内置 `pot-gpui.pbar` 扩展，自动读取当前监听端口，选中文本即可一键调用 Pot GPUI 翻译。",
            false,
            None,
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .child(
                    UiButton::new("export-snipdo-btn")
                        .md()
                        .secondary()
                        .label("导出 .pbar")
                        .on_click(|_, window, cx| match export_snipdo_plugin() {
                            Ok(path) => {
                                reveal_in_file_manager(&path);
                                toast_success(
                                    window,
                                    cx,
                                    format!("已导出插件至 {}", path.display()),
                                );
                            }
                            Err(err) => {
                                toast_error(window, cx, format!("导出 SnipDo 插件失败：{}", err));
                            }
                        }),
                )
                .child(
                    UiButton::new("install-snipdo-btn")
                        .md()
                        .primary()
                        .label("一键安装")
                        .on_click(|_, window, cx| match install_snipdo_plugin() {
                            Ok(_) => {
                                toast_success(
                                    window,
                                    cx,
                                    "已唤起 SnipDo 安装 pot-gpui.pbar（请确保已安装 SnipDo）",
                                );
                            }
                            Err(err) => {
                                toast_error(window, cx, format!("打开 SnipDo 插件失败：{}", err));
                            }
                        }),
                ),
            cx,
        );

        let reset_row = self.setting_row(
            "restore-defaults",
            "恢复默认设置",
            "重置外观、翻译行为与快捷键为初始配置，保留已添加的 AI 引擎与 WebDAV 凭据。",
            false,
            None,
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(self.confirm_reset_all, |el| {
                    el.child(
                        UiButton::new("cancel-restore-defaults")
                            .md()
                            .subtle()
                            .label("取消")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_reset_all = false;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    UiButton::new("settings-restore-defaults")
                        .md()
                        .when(self.confirm_reset_all, |b| b.danger())
                        .when(!self.confirm_reset_all, |b| b.danger_subtle())
                        .icon(IconName::Undo2)
                        .label(if self.confirm_reset_all {
                            "确认恢复默认"
                        } else {
                            "恢复默认"
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            if !this.confirm_reset_all {
                                this.confirm_reset_all = true;
                                toast_warning(
                                    window,
                                    cx,
                                    "再次点击将恢复默认偏好（保留 AI 凭据与历史）",
                                );
                                cx.notify();
                                return;
                            }
                            this.confirm_reset_all = false;
                            this.config.update(|c| {
                                c.reset_preferences_preserving_credentials();
                            });
                            let cfg = this.config.get();
                            this.port_input.update(cx, |s, cx| {
                                s.set_value(cfg.server_port.to_string(), window, cx);
                            });
                            apply_theme(cfg.theme, cfg.theme_preset, Some(window), cx);
                            toast_success(window, cx, "已恢复默认偏好设置");
                            cx.notify();
                        })),
                ),
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(self.card_group("主题与外观", vec![mode_row, theme_grid_row, density_row], cx))
            .child(self.card_group("外部扩展与接口", vec![port_row, snipdo_plugin_row], cx))
            .child(self.card_group("维护", vec![reset_row], cx))
            .into_any_element()
    }

    // ── Tab 3: Translate Behavior ─────────────────────────────────────────────

    fn render_translate_tab(&self, cx: &Context<Self>) -> AnyElement {
        let cfg = self.config.get();
        let defaults = AppConfig::default();
        let view = cx.entity().clone();

        let copy_idx = match cfg.auto_copy {
            AutoCopyMode::Disable => 0,
            AutoCopyMode::Target => 1,
            AutoCopyMode::Source => 2,
            AutoCopyMode::SourceAndTarget => 3,
        };

        let target_row = self.setting_row(
            "def-target",
            "默认目标语言",
            "划词或输入翻译时的首选输出语言，点击按钮循环切换。",
            cfg.target_lang != defaults.target_lang,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.target_lang = "zh_cn".to_string());
                cx.notify();
            })),
            UiButton::new("cycle-def-target")
                .md()
                .secondary()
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
                        c.target_lang = targets[(idx + 1) % targets.len()].to_string();
                    });
                    cx.notify();
                })),
            cx,
        );

        let second_row = self.setting_row(
            "sec-target",
            "第二目标语言",
            "当源语言为 `自动检测` 且识别结果等于默认目标语言时，自动切换为此语言。",
            cfg.second_lang != defaults.second_lang,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.second_lang = "en".to_string());
                cx.notify();
            })),
            UiButton::new("cycle-sec-target")
                .md()
                .secondary()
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
                        c.second_lang = targets[(idx + 1) % targets.len()].to_string();
                    });
                    cx.notify();
                })),
            cx,
        );

        let md_row = self.setting_row(
            "render-md",
            "Markdown 排版渲染",
            "以排版格式展示译文中的标题、列表、强调与代码块，支持直接划选复制。",
            cfg.render_markdown != defaults.render_markdown,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.render_markdown = true);
                cx.notify();
            })),
            PebrelSwitch::new("sw-render-md")
                .checked(cfg.render_markdown)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.render_markdown = *checked);
                    cx.notify();
                })),
            cx,
        );

        let view_copy = view.clone();
        let autocopy_row = self.setting_row(
            "auto-copy",
            "自动复制模式",
            "首个引擎完成翻译后自动写入系统剪贴板。",
            cfg.auto_copy != defaults.auto_copy,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.auto_copy = AutoCopyMode::Disable);
                cx.notify();
            })),
            SegmentedControl::new(
                "pref-auto-copy",
                ["关闭", "译文", "原文", "双语"],
                copy_idx,
                move |ix, _, cx| {
                    let mode = match ix {
                        0 => AutoCopyMode::Disable,
                        1 => AutoCopyMode::Target,
                        2 => AutoCopyMode::Source,
                        _ => AutoCopyMode::SourceAndTarget,
                    };
                    view_copy.update(cx, |this, cx| {
                        this.config.update(|c| c.auto_copy = mode);
                        cx.notify();
                    });
                },
            )
            .compact(),
            cx,
        );

        let newline_row = self.setting_row(
            "del-newline",
            "自动删除换行",
            "抓取划词文本时自动合并折行与 `-` 连字符，适合阅读 PDF 学术论文。",
            cfg.delete_newline != defaults.delete_newline,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.delete_newline = false);
                cx.notify();
            })),
            PebrelSwitch::new("sw-delete-newline")
                .checked(cfg.delete_newline)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.delete_newline = *checked);
                    cx.notify();
                })),
            cx,
        );

        let history_row = self.setting_row(
            "save-history",
            "记录翻译历史",
            "将每次翻译结果保存到本地 `SQLite` 数据库，支持全文检索与云端同步。",
            cfg.history_enabled != defaults.history_enabled,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.history_enabled = true);
                cx.notify();
            })),
            PebrelSwitch::new("sw-history")
                .checked(cfg.history_enabled)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.history_enabled = *checked);
                    cx.notify();
                })),
            cx,
        );

        let topmost_row = self.setting_row(
            "topmost",
            "翻译浮窗始终置顶",
            "新打开的翻译浮窗默认锁定在最前层，也可以在浮窗标题栏临时切换。",
            cfg.always_on_top != defaults.always_on_top,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.always_on_top = false);
                cx.notify();
            })),
            PebrelSwitch::new("sw-topmost")
                .checked(cfg.always_on_top)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.always_on_top = *checked);
                    cx.notify();
                })),
            cx,
        );

        let blur_row = self.setting_row(
            "close-blur",
            "失去焦点时自动关闭浮窗",
            "未置顶状态下点击其他窗口时自动隐藏浮窗；随时可按 `Esc` 手动关闭。",
            cfg.close_on_blur != defaults.close_on_blur,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.close_on_blur = true);
                cx.notify();
            })),
            PebrelSwitch::new("sw-close-blur")
                .checked(cfg.close_on_blur)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.close_on_blur = *checked);
                    cx.notify();
                })),
            cx,
        );

        let mouse_row = self.setting_row(
            "follow-mouse",
            "浮窗跟随鼠标位置弹出",
            "开启后在光标附近弹出浮窗，关闭则始终居中显示。",
            cfg.follow_mouse != defaults.follow_mouse,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.follow_mouse = true);
                cx.notify();
            })),
            PebrelSwitch::new("sw-follow-mouse")
                .checked(cfg.follow_mouse)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.follow_mouse = *checked);
                    cx.notify();
                })),
            cx,
        );

        let enter_row = self.setting_row(
            "enter-translate",
            "按 Enter 直接翻译",
            "开启后在原文框按 `Enter` 立即翻译；关闭时按 `Ctrl+Enter` 触发翻译。",
            cfg.enter_to_translate != defaults.enter_to_translate,
            Some(Box::new(|this, _, cx| {
                this.config.update(|c| c.enter_to_translate = false);
                cx.notify();
            })),
            PebrelSwitch::new("sw-enter-translate")
                .checked(cfg.enter_to_translate)
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.config.update(|c| c.enter_to_translate = *checked);
                    cx.notify();
                })),
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(self.card_group(
                "语言与展示",
                vec![target_row, second_row, md_row, autocopy_row],
                cx,
            ))
            .child(self.card_group(
                "浮窗与交互",
                vec![
                    newline_row,
                    history_row,
                    topmost_row,
                    blur_row,
                    mouse_row,
                    enter_row,
                ],
                cx,
            ))
            .into_any_element()
    }

    // ── Tab 4: Global Hotkeys (Pebrel Interactive Recorder + Hot-Reload) ──────

    fn render_hotkey_recorder_control(
        &self,
        slot: HotkeySlot,
        current: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        let recording = self.recording_hotkey == Some(slot);
        let label = if recording {
            "按下组合键… (Esc 取消)".to_string()
        } else if current.is_empty() {
            "未绑定 · 点击录制".to_string()
        } else {
            current.to_string()
        };

        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id(SharedString::from(format!("hk-cap-{:?}", slot)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.recording_hotkey = if this.recording_hotkey == Some(slot) {
                            None
                        } else {
                            Some(slot)
                        };
                        cx.notify();
                    }))
                    .child(kbd_chip(label, recording, cx)),
            )
            .when(!current.is_empty() && !recording, |el| {
                el.child(
                    UiButton::new(SharedString::from(format!("hk-clr-{:?}", slot)))
                        .sm()
                        .ghost()
                        .icon(IconName::Close)
                        .tooltip("清除绑定")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.config.update(|c| match slot {
                                HotkeySlot::Selection => c.hotkeys.selection_translate.clear(),
                                HotkeySlot::Input => c.hotkeys.input_translate.clear(),
                                HotkeySlot::Ocr => c.hotkeys.ocr_translate.clear(),
                            });
                            toast_info(window, cx, "已解除该快捷键绑定（即时生效）");
                            cx.notify();
                        })),
                )
            })
            .into_any_element()
    }

    fn render_hotkeys_tab(&self, cx: &Context<Self>) -> AnyElement {
        let cfg = self.config.get();
        let def_hk = HotkeyConfig::default();

        let sel_ctrl =
            self.render_hotkey_recorder_control(HotkeySlot::Selection, &cfg.hotkeys.selection_translate, cx);
        let sel_row = self.setting_row(
            "hk-selection",
            "划词翻译",
            "抓取任意应用当前选中的文本并弹出浮窗，默认 `Alt+D`。",
            cfg.hotkeys.selection_translate != def_hk.selection_translate,
            Some(Box::new(|this, window, cx| {
                let d = HotkeyConfig::default().selection_translate;
                this.config.update(|c| c.hotkeys.selection_translate = d.clone());
                toast_success(window, cx, format!("已恢复默认划词快捷键 {}", d));
                cx.notify();
            })),
            sel_ctrl,
            cx,
        );

        let inp_ctrl =
            self.render_hotkey_recorder_control(HotkeySlot::Input, &cfg.hotkeys.input_translate, cx);
        let inp_row = self.setting_row(
            "hk-input",
            "输入翻译",
            "快速呼出空白翻译浮窗准备输入文本，默认 `Alt+A`。",
            cfg.hotkeys.input_translate != def_hk.input_translate,
            Some(Box::new(|this, window, cx| {
                let d = HotkeyConfig::default().input_translate;
                this.config.update(|c| c.hotkeys.input_translate = d.clone());
                toast_success(window, cx, format!("已恢复默认输入快捷键 {}", d));
                cx.notify();
            })),
            inp_ctrl,
            cx,
        );

        let ocr_ctrl =
            self.render_hotkey_recorder_control(HotkeySlot::Ocr, &cfg.hotkeys.ocr_translate, cx);
        let ocr_row = self.setting_row(
            "hk-ocr",
            "截图 OCR 翻译",
            "启动全屏框选蒙层识别图片文字并自动翻译，默认 `Alt+S`。",
            cfg.hotkeys.ocr_translate != def_hk.ocr_translate,
            Some(Box::new(|this, window, cx| {
                let d = HotkeyConfig::default().ocr_translate;
                this.config.update(|c| c.hotkeys.ocr_translate = d.clone());
                toast_success(window, cx, format!("已恢复默认 OCR 快捷键 {}", d));
                cx.notify();
            })),
            ocr_ctrl,
            cx,
        );

        let builtin_rows = vec![
            self.setting_row(
                "kb-copy-nth",
                "快速复制第 N 个引擎译文",
                "在翻译浮窗激活时直接按下对应数字键即可复制并弹出提示。",
                false,
                None,
                kbd_chip("Ctrl+1 .. Ctrl+9", false, cx),
                cx,
            ),
            self.setting_row(
                "kb-swap-lang",
                "互换源语言与目标语言",
                "在翻译浮窗中快速反向翻译当前文本。",
                false,
                None,
                kbd_chip("Ctrl+Shift+S", false, cx),
                cx,
            ),
            self.setting_row(
                "kb-esc",
                "关闭翻译浮窗",
                "未置顶时按 `Esc` 立即停止朗读并关闭浮窗。",
                false,
                None,
                kbd_chip("Esc", false, cx),
                cx,
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(self.card_group("全局热键", vec![sel_row, inp_row, ocr_row], cx))
            .child(self.card_group("浮窗内置快捷键", builtin_rows, cx))
            .into_any_element()
    }

    // ── Tab 5: Network Proxy ──────────────────────────────────────────────────

    fn render_proxy_tab(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let faint = faint_ink(cx);
        let cfg = self.config.get();
        let defaults = AppConfig::default();
        let view = cx.entity().clone();

        let mode_idx = match cfg.proxy.mode {
            ProxyMode::System => 0,
            ProxyMode::Direct => 1,
            ProxyMode::Custom => 2,
        };

        let mode_desc = match cfg.proxy.mode {
            ProxyMode::System => {
                "自动读取系统代理设置与 `HTTP_PROXY` / `HTTPS_PROXY` 环境变量，适用于 Clash、v2rayN 等系统代理模式。"
            }
            ProxyMode::Direct => {
                "忽略系统代理设置，所有翻译接口与 WebDAV 同步均直接发起网络连接。"
            }
            ProxyMode::Custom => {
                "使用下方指定的 `HTTP` / `HTTPS` / `SOCKS5` 代理服务器，覆盖全部翻译引擎、模型拉取与 WebDAV。"
            }
        };

        let view_mode = view.clone();
        let mode_row = self.setting_row(
            "proxy-mode",
            "代理模式",
            mode_desc,
            cfg.proxy.mode != defaults.proxy.mode,
            Some(Box::new(|this, window, cx| {
                this.config.update(|c| c.proxy.mode = ProxyMode::System);
                let next = this.config.get().proxy;
                sync_http_proxy(&next);
                this.proxy_status = None;
                toast_info(window, cx, "已恢复为跟随系统代理");
                cx.notify();
            })),
            SegmentedControl::new(
                "pref-proxy-mode",
                ["跟随系统", "直连", "自定义代理"],
                mode_idx,
                move |ix, window, cx| {
                    let next_mode = match ix {
                        0 => ProxyMode::System,
                        1 => ProxyMode::Direct,
                        _ => ProxyMode::Custom,
                    };
                    view_mode.update(cx, |this, cx| {
                        this.config.update(|c| c.proxy.mode = next_mode);
                        let updated = this.config.get().proxy;
                        this.proxy_status = None;
                        if next_mode != ProxyMode::Custom || !updated.url.trim().is_empty() {
                            sync_http_proxy(&updated);
                        }
                        let msg = match next_mode {
                            ProxyMode::System => "已切换为跟随系统代理（即时生效）",
                            ProxyMode::Direct => "已切换为直连模式（即时生效）",
                            ProxyMode::Custom => "已切换为自定义代理，填写地址后点击保存即可生效",
                        };
                        toast_info(window, cx, msg);
                        cx.notify();
                    });
                },
            ),
            cx,
        );

        let mut mode_rows = vec![mode_row];
        if cfg.proxy.mode != ProxyMode::Custom {
            let test_row = self.setting_row(
                "proxy-simple-test",
                "网络连通性检测",
                "验证当前网络模式访问外部翻译与 AI 接口的连通性与响应延迟。",
                false,
                None,
                UiButton::new("proxy-test-simple-btn")
                    .md()
                    .secondary()
                    .label(if self.proxy_busy {
                        "测试中…"
                    } else {
                        "测试连通性"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.trigger_proxy_test(cx);
                    })),
                cx,
            );
            mode_rows.push(test_row);
        }

        let custom_body = div()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child("代理服务器地址（支持 http://、https://、socks5://、socks5h://）"),
                    )
                    .child(Input::new(&self.proxy_url_input)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .text_color(faint)
                            .child("常用本地地址："),
                    )
                    .child(
                        UiButton::new("proxy-preset-clash")
                            .sm()
                            .subtle()
                            .label("Clash (7890)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.proxy_url_input.update(cx, |s, cx| {
                                    s.set_value("http://127.0.0.1:7890", window, cx);
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        UiButton::new("proxy-preset-v2ray-http")
                            .sm()
                            .subtle()
                            .label("v2rayN HTTP (10809)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.proxy_url_input.update(cx, |s, cx| {
                                    s.set_value("http://127.0.0.1:10809", window, cx);
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        UiButton::new("proxy-preset-socks5")
                            .sm()
                            .subtle()
                            .label("SOCKS5 (10808)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.proxy_url_input.update(cx, |s, cx| {
                                    s.set_value("socks5://127.0.0.1:10808", window, cx);
                                });
                                cx.notify();
                            })),
                    ),
            )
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
                                    .text_color(theme.muted_foreground)
                                    .child("用户名（可选）"),
                            )
                            .child(Input::new(&self.proxy_user_input)),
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
                                    .text_color(theme.muted_foreground)
                                    .child("密码（可选）"),
                            )
                            .child(Input::new(&self.proxy_pass_input).mask_toggle()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child(desc_styled_text(
                                "绕过代理地址（逗号分隔；`localhost` 与 `127.0.0.1` 始终自动绕过以保障本地 Ollama 正常使用）",
                                cx,
                            )),
                    )
                    .child(Input::new(&self.proxy_no_proxy_input)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .pt(px(4.0))
                    .child(
                        UiButton::new("proxy-save-btn")
                            .md()
                            .primary()
                            .icon(IconName::Check)
                            .label("保存并生效")
                            .on_click(cx.listener(|this, _, window, cx| {
                                match this.save_proxy_config(cx) {
                                    Ok(saved) => {
                                        let msg =
                                            format!("代理配置已保存并立即生效（{}）", saved.url);
                                        this.proxy_status = Some((msg.clone(), true));
                                        toast_success(window, cx, "自定义代理已保存并生效");
                                    }
                                    Err(err) => {
                                        this.proxy_status = Some((err.clone(), false));
                                        toast_error(window, cx, err);
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        UiButton::new("proxy-test-btn")
                            .md()
                            .secondary()
                            .label(if self.proxy_busy {
                                "测试中…"
                            } else {
                                "测试代理连通性"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_proxy_test(cx);
                            })),
                    ),
            )
            .into_any_element();

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .when_some(self.proxy_status.clone(), |el, (msg, is_ok)| {
                let color = if is_ok { theme.success } else { danger_text(cx) };
                let border_color = if is_ok { theme.success } else { theme.danger };
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(9.0))
                        .border_1()
                        .border_color(border_color.opacity(0.32))
                        .bg(border_color.opacity(0.10))
                        .text_size(px(TEXT_META))
                        .text_color(color)
                        .child(
                            Icon::new(if is_ok {
                                IconName::CircleCheck
                            } else {
                                IconName::CircleX
                            })
                            .size(px(14.0))
                            .text_color(color),
                        )
                        .child(msg),
                )
            })
            .child(self.card_group("代理模式", mode_rows, cx))
            .when(cfg.proxy.mode == ProxyMode::Custom, |el| {
                el.child(self.card_group("自定义代理服务器", vec![custom_body], cx))
            })
            .into_any_element()
    }

    // ── Tab 6: History ────────────────────────────────────────────────────────

    fn render_history_tab(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let faint = faint_ink(cx);
        let hairline = settings_hairline(cx);
        let accent_fg = accent_text(cx);

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                pebrel_card(cx)
                    .px(px(14.0))
                    .py(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div().flex_1().child(
                                    Input::new(&self.history_search_input)
                                        .cleanable(true)
                                        .prefix(
                                            Icon::new(IconName::Search)
                                                .size(px(14.0))
                                                .text_color(theme.muted_foreground),
                                        ),
                                ),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXT_META))
                                    .text_color(faint)
                                    .child(format!("{} 条", self.history_items.len())),
                            )
                            .when(self.confirm_clear_history, |el| {
                                el.child(
                                    UiButton::new("hist-clear-cancel")
                                        .md()
                                        .subtle()
                                        .label("取消")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_clear_history = false;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                UiButton::new("hist-clear-btn")
                                    .md()
                                    .when(self.confirm_clear_history, |b| b.danger())
                                    .when(!self.confirm_clear_history, |b| b.danger_subtle())
                                    .icon(IconName::Delete)
                                    .label(if self.confirm_clear_history {
                                        "确认清空"
                                    } else {
                                        "清空"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if this.history_items.is_empty() {
                                            toast_info(window, cx, "当前没有可清空的历史记录");
                                            return;
                                        }
                                        if !this.confirm_clear_history {
                                            this.confirm_clear_history = true;
                                            toast_warning(
                                                window,
                                                cx,
                                                "再次点击将永久删除所有本地翻译历史",
                                            );
                                            cx.notify();
                                            return;
                                        }
                                        this.confirm_clear_history = false;
                                        let _ = this.history.clear();
                                        this.history_items.clear();
                                        toast_info(window, cx, "已清空本地翻译历史");
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(self.history_items.is_empty(), |el| {
                el.child(
                    pebrel_card(cx)
                        .py(px(36.0))
                        .items_center()
                        .justify_center()
                        .gap(px(6.0))
                        .child(Icon::new(IconName::BookOpen).size(px(22.0)).text_color(faint))
                        .child(
                            div()
                                .text_size(px(TEXT_META))
                                .text_color(faint)
                                .child("暂无匹配的翻译历史记录"),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(self.history_items.iter().map(|rec| {
                        let rec_id = rec.id;
                        let copy_text = rec.result_text.clone();
                        let reopen_text = rec.source_text.clone();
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

                        pebrel_card(cx)
                            .p(px(14.0))
                            .gap(px(8.0))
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
                                                    .text_size(px(TEXT_META))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(accent_fg)
                                                    .child(rec.service_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_META))
                                                    .text_color(faint)
                                                    .child(if time_str.is_empty() {
                                                        format!("· {}", lang_pair)
                                                    } else {
                                                        format!("· {} · {}", lang_pair, time_str)
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                UiButton::new(SharedString::from(format!(
                                                    "hopen-{}",
                                                    rec.id
                                                )))
                                                .sm()
                                                .ghost()
                                                .icon(IconName::Globe)
                                                .tooltip("在翻译浮窗中重新打开")
                                                .on_click(move |_, _, _| {
                                                    emit(AppEvent::TranslateText(
                                                        reopen_text.clone(),
                                                    ));
                                                }),
                                            )
                                            .child(
                                                UiButton::new(SharedString::from(format!(
                                                    "hcopy-{}",
                                                    rec.id
                                                )))
                                                .sm()
                                                .subtle()
                                                .icon(IconName::Copy)
                                                .label("复制")
                                                .on_click(cx.listener(
                                                    move |_this, _, window, cx| {
                                                        if copy_to_clipboard(&copy_text).is_ok() {
                                                            toast_success(
                                                                window,
                                                                cx,
                                                                "已复制译文到剪贴板",
                                                            );
                                                        }
                                                    },
                                                )),
                                            )
                                            .child(
                                                UiButton::new(SharedString::from(format!(
                                                    "hdel-{}",
                                                    rec.id
                                                )))
                                                .sm()
                                                .danger_ghost()
                                                .icon(IconName::Delete)
                                                .tooltip("删除此记录")
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        let _ = this.history.delete(rec_id);
                                                        this.reload_history(cx);
                                                        toast_info(window, cx, "已删除记录");
                                                        cx.notify();
                                                    },
                                                )),
                                            ),
                                    ),
                            )
                            .child(div().h(px(1.0)).w_full().bg(hairline))
                            .child(
                                div()
                                    .text_size(px(TEXT_BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(rec.source_text.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(TEXT_BODY))
                                    .text_color(theme.muted_foreground)
                                    .child(rec.result_text.clone()),
                            )
                    })),
            )
            .into_any_element()
    }

    // ── Tab 6: Backup & WebDAV Sync ───────────────────────────────────────────

    fn render_backup_tab(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let default_dir_str = default_backup_dir().to_string_lossy().to_string();

        let local_body = div()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(TEXT_META))
                    .text_color(theme.muted_foreground)
                    .child(desc_styled_text(
                        &format!("包含全部配置、AI 引擎与本地历史记录，默认目录：`{}`", default_dir_str),
                        cx,
                    )),
            )
            .child(Input::new(&self.local_backup_path_input))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .pt(px(2.0))
                    .child(
                        UiButton::new("local-export-btn")
                            .md()
                            .primary()
                            .label("一键导出本地备份")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let custom = this
                                    .local_backup_path_input
                                    .read(cx)
                                    .value()
                                    .to_string();
                                match export_to_file(&this.config, &this.history, Some(&custom)) {
                                    Ok(path) => {
                                        let msg = format!("已导出备份至：{}", path.display());
                                        this.backup_status = Some((msg.clone(), true));
                                        toast_success(window, cx, "本地备份导出成功");
                                    }
                                    Err(e) => {
                                        let msg = format!("导出失败：{}", e);
                                        this.backup_status = Some((msg.clone(), false));
                                        toast_error(window, cx, msg);
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        UiButton::new("local-import-btn")
                            .md()
                            .secondary()
                            .label("从本地备份恢复")
                            .on_click(cx.listener(|this, _, window, cx| {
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
                                        match import_from_file(&this.config, &this.history, &path) {
                                            Ok((svc_cnt, hist_cnt)) => {
                                                this.reload_history(cx);
                                                let cfg = this.config.get();
                                                apply_theme(
                                                    cfg.theme,
                                                    cfg.theme_preset,
                                                    Some(window),
                                                    cx,
                                                );
                                                let msg = format!(
                                                    "已恢复 {} 个服务配置，新增合并 {} 条历史",
                                                    svc_cnt, hist_cnt
                                                );
                                                this.backup_status = Some((msg.clone(), true));
                                                toast_success(window, cx, msg);
                                            }
                                            Err(e) => {
                                                let msg = format!("导入失败：{}", e);
                                                this.backup_status = Some((msg.clone(), false));
                                                toast_error(window, cx, msg);
                                            }
                                        }
                                    }
                                    None => {
                                        let msg = "未找到本地备份文件，请先导出或填写 JSON 路径"
                                            .to_string();
                                        this.backup_status = Some((msg.clone(), false));
                                        toast_warning(window, cx, msg);
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        UiButton::new("open-backup-dir-btn")
                            .md()
                            .subtle()
                            .icon(IconName::FolderOpen)
                            .label("打开目录")
                            .on_click(|_, _, _| {
                                let dir = default_backup_dir();
                                let _ = std::fs::create_dir_all(&dir);
                                open_url(&dir.to_string_lossy());
                            }),
                    ),
            )
            .into_any_element();

        let webdav_body = div()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child("WebDAV 目录地址（支持坚果云 / Nextcloud / Alist）"),
                    )
                    .child(Input::new(&self.webdav_url_input)),
            )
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
                                    .text_color(theme.muted_foreground)
                                    .child("用户名"),
                            )
                            .child(Input::new(&self.webdav_user_input)),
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
                                    .text_color(theme.muted_foreground)
                                    .child("应用密码"),
                            )
                            .child(Input::new(&self.webdav_pass_input).mask_toggle()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.muted_foreground)
                            .child("远程备份文件名"),
                    )
                    .child(Input::new(&self.webdav_path_input)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .pt(px(4.0))
                    .child(
                        UiButton::new("wd-save-btn")
                            .md()
                            .subtle()
                            .label("保存配置")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_webdav_config(cx);
                                this.backup_status = Some(("WebDAV 配置已保存".to_string(), true));
                                toast_success(window, cx, "WebDAV 配置已保存");
                                cx.notify();
                            })),
                    )
                    .child(
                        UiButton::new("wd-test-btn")
                            .md()
                            .secondary()
                            .label(if self.backup_busy { "处理中…" } else { "测试连接" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.backup_busy {
                                    return;
                                }
                                let wd = this.save_webdav_config(cx);
                                this.backup_busy = true;
                                this.backup_status =
                                    Some(("正在测试 WebDAV 连接…".to_string(), true));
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
                        UiButton::new("wd-upload-btn")
                            .md()
                            .primary()
                            .label("上传到云端")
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
                        UiButton::new("wd-download-btn")
                            .md()
                            .secondary()
                            .label("从云端恢复")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.backup_busy {
                                    return;
                                }
                                let wd = this.save_webdav_config(cx);
                                let cfg = this.config.clone();
                                let hist = this.history.clone();
                                this.backup_busy = true;
                                this.backup_status =
                                    Some(("正在从 WebDAV 拉取备份…".to_string(), true));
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
            )
            .into_any_element();

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .when_some(self.backup_status.clone(), |el, (msg, is_ok)| {
                let color = if is_ok { theme.success } else { theme.danger };
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(9.0))
                        .border_1()
                        .border_color(color.opacity(0.32))
                        .bg(color.opacity(0.10))
                        .text_size(px(TEXT_META))
                        .text_color(color)
                        .child(
                            Icon::new(if is_ok {
                                IconName::CircleCheck
                            } else {
                                IconName::CircleX
                            })
                            .size(px(14.0))
                            .text_color(color),
                        )
                        .child(msg),
                )
            })
            .child(self.card_group("本地 JSON 备份与恢复", vec![local_body], cx))
            .child(self.card_group("WebDAV 云端同步", vec![webdav_body], cx))
            .into_any_element()
    }

    // ── Tab 7: About ──────────────────────────────────────────────────────────

    fn render_about_tab(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let faint = faint_ink(cx);
        let hairline = settings_hairline(cx);
        let cfg_path = self.config.config_path().to_string_lossy().to_string();
        let cfg_dir = self
            .config
            .config_path()
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let capabilities: [(&str, &str); 4] = [
            ("多引擎并行流式", "一次划词同时对照多个 AI 与内置译文"),
            ("原生 Markdown 排版", "清晰呈现标题、列表与代码块，支持划选复制"),
            ("全局热键即时生效", "录制组合键后立即热重载，无需重启应用"),
            ("本地接口兼容", "兼容 SnipDo、PopClip 与 Quicker 扩展调用"),
        ];

        let hero_row = div()
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .size(px(38.0))
                                    .rounded(px(10.0))
                                    .bg(theme.primary.opacity(0.14))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        Icon::new(IconName::Globe)
                                            .size(px(19.0))
                                            .text_color(accent_text(cx)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(TEXT_LEAD))
                                            .font_weight(FontWeight::BOLD)
                                            .child("Pot GPUI"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(TEXT_META))
                                            .text_color(theme.muted_foreground)
                                            .child("轻量原生桌面翻译工作台"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(TEXT_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(faint)
                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .child(div().h(px(1.0)).w_full().bg(hairline))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .children(capabilities.chunks(2).map(|pair| {
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(16.0))
                            .children(pair.iter().map(|(title, desc)| {
                                div()
                                    .flex_1()
                                    .min_w(px(220.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(TEXT_BODY))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .child(*title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(TEXT_META))
                                            .text_color(theme.muted_foreground)
                                            .child(*desc),
                                    )
                            }))
                    })),
            )
            .into_any_element();

        let path_row = self.setting_row(
            "cfg-path",
            "本地配置文件",
            "所有设置与引擎实例均以明文 JSON 保存，可直接备份或迁移。",
            false,
            None,
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    UiButton::new("open-cfg-dir-btn")
                        .md()
                        .secondary()
                        .icon(IconName::FolderOpen)
                        .label("打开目录")
                        .on_click(move |_, _, _| {
                            if !cfg_dir.is_empty() {
                                open_url(&cfg_dir);
                            }
                        }),
                ),
            cx,
        );

        let path_literal_row = div()
            .px(px(16.0))
            .py(px(10.0))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(TEXT_META))
            .text_color(theme.muted_foreground)
            .child(cfg_path)
            .into_any_element();

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(self.card_group("关于 Pot GPUI", vec![hero_row], cx))
            .child(self.card_group("数据目录", vec![path_row, path_literal_row], cx))
            .into_any_element()
    }
}

// ── Fuzzy Search Scoring (ported from Pebrel search_header.rs) ────────────────

fn matching_tabs(query: &str) -> Vec<ConfigTab> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return ConfigTab::ALL.to_vec();
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();
    let mut scored: Vec<(ConfigTab, usize)> = ConfigTab::ALL
        .into_iter()
        .filter_map(|tab| {
            let haystack = format!("{} {}", tab.label(), tab.search_terms()).to_lowercase();
            let words: Vec<&str> = haystack
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .collect();
            let mut total = 0usize;
            for tok in &tokens {
                total = total.checked_add(score_token(tok, &haystack, &words)?)?;
            }
            if haystack.contains(&q) {
                total += 1_500;
            }
            Some((tab, total))
        })
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1));
    scored.into_iter().map(|(tab, _)| tab).collect()
}

fn score_token(token: &str, haystack: &str, words: &[&str]) -> Option<usize> {
    if words.contains(&token) {
        return Some(1_000);
    }
    if words.iter().any(|w| w.starts_with(token)) {
        return Some(850);
    }
    if haystack.contains(token) {
        return Some(700);
    }
    if token.chars().count() >= 2 {
        if let Some(best) = words.iter().filter_map(|w| subsequence_score(token, w)).max() {
            return Some(best);
        }
    }
    if token.len() >= 4 && token.is_ascii() && token.bytes().all(|b| b.is_ascii_alphanumeric()) {
        let limit = if token.len() >= 8 { 2 } else { 1 };
        return words
            .iter()
            .filter(|w| w.is_ascii())
            .filter_map(|w| {
                let d = edit_distance_with_limit(token.as_bytes(), w.as_bytes(), limit)?;
                Some(420usize.saturating_sub(d * 60))
            })
            .max();
    }
    None
}

fn subsequence_score(needle: &str, word: &str) -> Option<usize> {
    let mut chars = needle.chars();
    let mut next = chars.next()?;
    let mut matched = 0usize;
    let mut span = 0usize;
    for ch in word.chars() {
        span += usize::from(matched > 0);
        if ch == next {
            matched += 1;
            if let Some(c) = chars.next() {
                next = c;
            } else {
                return Some(520usize.saturating_sub(span.saturating_sub(matched) * 8));
            }
        }
    }
    None
}

fn edit_distance_with_limit(left: &[u8], right: &[u8], limit: usize) -> Option<usize> {
    if left.len().abs_diff(right.len()) > limit {
        return None;
    }
    let mut prev: Vec<usize> = (0..=right.len()).collect();
    let mut curr = vec![0usize; right.len() + 1];
    for (i, lb) in left.iter().enumerate() {
        curr[0] = i + 1;
        let mut row_min = curr[0];
        for (j, rb) in right.iter().enumerate() {
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + usize::from(lb != rb));
            row_min = row_min.min(curr[j + 1]);
        }
        if row_min > limit {
            return None;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    (prev[right.len()] <= limit).then_some(prev[right.len()])
}

impl Render for ConfigWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (sidebar_bg, content_bg) = settings_surfaces(cx);
        let hairline = settings_hairline(cx);
        let is_light = !theme.is_dark();

        let sidebar_visible = !self.sidebar_collapsed;
        let sidebar = if sidebar_visible {
            Some(self.render_sidebar(sidebar_bg, cx))
        } else {
            None
        };
        let content = match self.active_tab {
            ConfigTab::Services => self.render_services_tab(cx),
            ConfigTab::General => self.render_general_tab(cx),
            ConfigTab::Translate => self.render_translate_tab(cx),
            ConfigTab::Hotkeys => self.render_hotkeys_tab(cx),
            ConfigTab::Proxy => self.render_proxy_tab(cx),
            ConfigTab::History => self.render_history_tab(cx),
            ConfigTab::Backup => self.render_backup_tab(cx),
            ConfigTab::About => self.render_about_tab(cx),
        };
        let section_title = self.active_tab.label();
        let section_subtitle = self.active_tab.subtitle();

        div()
            .id("config-window-root")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(content_bg)
            .text_color(theme.foreground)
            .on_key_down(cx.listener(Self::handle_key_down))
            // Integrated macOS Split Frameless TitleBar with Collapsible Sidebar Toggle
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .h(px(TITLEBAR_HEIGHT))
                    // Split backdrop: sidebar tint meets content canvas seamlessly
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .when(sidebar_visible, |el| {
                                el.child(
                                    div()
                                        .w(px(SIDEBAR_WIDTH))
                                        .h_full()
                                        .flex_shrink_0()
                                        .bg(sidebar_bg),
                                )
                                .when(is_light, |el| {
                                    el.child(
                                        div().w(px(1.0)).h_full().flex_shrink_0().bg(hairline),
                                    )
                                })
                            })
                            .child(div().flex_1().h_full().bg(content_bg)),
                    )
                    .child(
                        TitleBar::new()
                            .h(px(TITLEBAR_HEIGHT))
                            .bg(gpui::transparent_black())
                            .border_b_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .w_full()
                                    .pr(px(12.0))
                                    .child(
                                        div()
                                            .when(sidebar_visible, |el| {
                                                el.w(px(SIDEBAR_WIDTH - 12.0)).flex_shrink_0()
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_BRAND))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.foreground)
                                                    .child("Pot GPUI"),
                                            )
                                            .child(
                                                UiButton::new("toggle-sidebar-btn")
                                                    .sm()
                                                    .ghost()
                                                    .in_titlebar()
                                                    .icon(if sidebar_visible {
                                                        IconName::PanelLeftClose
                                                    } else {
                                                        IconName::PanelLeftOpen
                                                    })
                                                    .tooltip(if sidebar_visible {
                                                        "隐藏侧边栏 (Ctrl+B)"
                                                    } else {
                                                        "显示侧边栏 (Ctrl+B)"
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.sidebar_collapsed =
                                                            !this.sidebar_collapsed;
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .pl(px(16.0))
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_META))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.muted_foreground)
                                                    .child(section_title),
                                            )
                                            .child(
                                                UiButton::new("titlebar-open-translate")
                                                    .sm()
                                                    .primary()
                                                    .in_titlebar()
                                                    .icon(IconName::Globe)
                                                    .label("打开翻译浮窗")
                                                    .on_click(|_, _, _| {
                                                        emit(AppEvent::InputTranslate);
                                                    }),
                                            ),
                                    ),
                            ),
                    ),
            )
            // Main Split Body: Collapsible Sidebar + Centered Scrollable Content Canvas
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .w_full()
                    .children(sidebar)
                    .when(sidebar_visible && is_light, |el| {
                        el.child(div().w(px(1.0)).h_full().flex_shrink_0().bg(hairline))
                    })
                    .child(
                        div()
                            .id("config-main-scroll")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .bg(content_bg)
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(CONTENT_MAX_WIDTH))
                                    .mx_auto()
                                    .px(px(28.0))
                                    .pt(px(20.0))
                                    .pb(px(52.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(20.0))
                                    // Architectural Pane Header (`gemini-frontend-design` §1)
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .pl(px(2.0))
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_PANE_TITLE))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.foreground)
                                                    .child(section_title),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_META))
                                                    .text_color(theme.muted_foreground)
                                                    .child(section_subtitle),
                                            ),
                                    )
                                    .child(content),
                            ),
                    ),
            )
            // Pebrel Bottom-Right Floating Toast Layer
            .children(render_toast_layer(window, cx))
    }
}
