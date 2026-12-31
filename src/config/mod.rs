pub mod presets;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use uuid::Uuid;

use crate::config::presets::{build_prompt_pair, OPENAI_PRESETS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

impl Default for ThemePreference {
    fn default() -> Self {
        Self::System
    }
}

/// Curated low-saturation theme catalog with Apple HIG Light/Dark defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    AppleLight,
    AppleDark,
    EditorialStone,
    EditorialInk,
    Nord,
    NordLight,
    WarmSand,
    CatppuccinMocha,
    CatppuccinLatte,
    BreezeDark,
    BreezeLight,
    MintDark,
    MintLight,
    SilverLight,
    SlateLight,
    GlassDark,
}

impl Default for ThemePreset {
    fn default() -> Self {
        Self::AppleLight
    }
}

impl ThemePreset {
    pub const ALL: [Self; 16] = [
        Self::AppleLight,
        Self::AppleDark,
        Self::EditorialStone,
        Self::EditorialInk,
        Self::Nord,
        Self::NordLight,
        Self::WarmSand,
        Self::CatppuccinMocha,
        Self::CatppuccinLatte,
        Self::BreezeDark,
        Self::BreezeLight,
        Self::MintDark,
        Self::MintLight,
        Self::SilverLight,
        Self::SlateLight,
        Self::GlassDark,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::AppleLight => "Apple Light",
            Self::AppleDark => "Apple Dark",
            Self::EditorialStone => "Editorial Stone",
            Self::EditorialInk => "Editorial Ink",
            Self::Nord => "Nord",
            Self::NordLight => "Nord Light",
            Self::WarmSand => "Warm Sand",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::BreezeDark => "Breeze Dark",
            Self::BreezeLight => "Breeze Light",
            Self::MintDark => "Mint Dark",
            Self::MintLight => "Mint Light",
            Self::SilverLight => "Silver Light",
            Self::SlateLight => "Slate Light",
            Self::GlassDark => "Glass Dark",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::CatppuccinMocha => "Mocha",
            Self::CatppuccinLatte => "Latte",
            other => other.label(),
        }
    }

    pub const fn is_light(self) -> bool {
        matches!(
            self,
            Self::AppleLight
                | Self::EditorialStone
                | Self::NordLight
                | Self::WarmSand
                | Self::CatppuccinLatte
                | Self::BreezeLight
                | Self::MintLight
                | Self::SilverLight
                | Self::SlateLight
        )
    }

    /// Resolve the light/dark sibling of the user's chosen theme family.
    pub const fn for_system_appearance(self, is_light: bool) -> Self {
        match (self, is_light) {
            (Self::AppleLight | Self::AppleDark, true) => Self::AppleLight,
            (Self::AppleLight | Self::AppleDark, false) => Self::AppleDark,
            (Self::EditorialStone | Self::EditorialInk, true) => Self::EditorialStone,
            (Self::EditorialStone | Self::EditorialInk, false) => Self::EditorialInk,
            (Self::Nord | Self::NordLight, true) => Self::NordLight,
            (Self::Nord | Self::NordLight | Self::WarmSand | Self::SilverLight, false) => {
                Self::Nord
            }
            (Self::WarmSand, true) => Self::WarmSand,
            (Self::SilverLight, true) => Self::SilverLight,
            (Self::CatppuccinMocha | Self::CatppuccinLatte, true) => Self::CatppuccinLatte,
            (Self::CatppuccinMocha | Self::CatppuccinLatte, false) => Self::CatppuccinMocha,
            (Self::BreezeDark | Self::BreezeLight, true) => Self::BreezeLight,
            (Self::BreezeDark | Self::BreezeLight, false) => Self::BreezeDark,
            (Self::MintDark | Self::MintLight, true) => Self::MintLight,
            (Self::MintDark | Self::MintLight, false) => Self::MintDark,
            (Self::SlateLight | Self::GlassDark, true) => Self::SlateLight,
            (Self::SlateLight | Self::GlassDark, false) => Self::GlassDark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Standard,
    Compact,
}

impl Default for UiDensity {
    fn default() -> Self {
        Self::Standard
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoCopyMode {
    Disable,
    Source,
    Target,
    SourceAndTarget,
}

impl Default for AutoCopyMode {
    fn default() -> Self {
        Self::Disable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceKind {
    OpenAiCompat,
    Gemini,
    Ollama,
    GoogleFree,
    BingFree,
    DeepL,
}

impl ServiceKind {
    pub fn is_ai(self) -> bool {
        matches!(self, Self::OpenAiCompat | Self::Gemini | Self::Ollama)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAiCompat => "OpenAI 兼容",
            Self::Gemini => "Google Gemini",
            Self::Ollama => "Ollama 本地",
            Self::GoogleFree => "谷歌翻译",
            Self::BingFree => "必应翻译",
            Self::DeepL => "DeepL / DeepLX",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceInstance {
    pub id: String,
    pub name: String,
    pub kind: ServiceKind,
    pub enabled: bool,
    #[serde(default)]
    pub provider_id: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_true")]
    pub stream: bool,
    #[serde(default = "default_prompt_style")]
    pub prompt_style: String,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub user_prompt: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
}

fn default_true() -> bool {
    true
}

fn default_prompt_style() -> String {
    "general".to_string()
}

fn default_temperature() -> f32 {
    0.1
}

impl ServiceInstance {
    pub fn new_from_openai_preset(preset_id: &str) -> Self {
        let preset = OPENAI_PRESETS
            .iter()
            .find(|p| p.id == preset_id)
            .unwrap_or(&OPENAI_PRESETS[0]);
        let (sys, usr) = build_prompt_pair("general");
        Self {
            id: Uuid::new_v4().to_string(),
            name: preset.name.to_string(),
            kind: ServiceKind::OpenAiCompat,
            enabled: true,
            provider_id: preset.id.to_string(),
            endpoint: preset.endpoint.to_string(),
            api_key: String::new(),
            model: preset.default_model.to_string(),
            stream: true,
            prompt_style: "general".to_string(),
            system_prompt: sys,
            user_prompt: usr,
            temperature: 0.1,
        }
    }

    pub fn new_gemini() -> Self {
        let (sys, usr) = build_prompt_pair("general");
        Self {
            id: Uuid::new_v4().to_string(),
            name: "Google Gemini".to_string(),
            kind: ServiceKind::Gemini,
            enabled: true,
            provider_id: "gemini".to_string(),
            endpoint: "https://generativelanguage.googleapis.com".to_string(),
            api_key: String::new(),
            model: "gemini-2.5-flash".to_string(),
            stream: true,
            prompt_style: "general".to_string(),
            system_prompt: sys,
            user_prompt: usr,
            temperature: 0.1,
        }
    }

    pub fn new_ollama() -> Self {
        let (sys, usr) = build_prompt_pair("general");
        Self {
            id: Uuid::new_v4().to_string(),
            name: "Ollama 本地".to_string(),
            kind: ServiceKind::Ollama,
            enabled: true,
            provider_id: "ollama".to_string(),
            endpoint: "http://localhost:11434".to_string(),
            api_key: String::new(),
            model: "qwen2.5:7b".to_string(),
            stream: true,
            prompt_style: "general".to_string(),
            system_prompt: sys,
            user_prompt: usr,
            temperature: 0.1,
        }
    }

    pub fn new_builtin(kind: ServiceKind) -> Self {
        let (name, endpoint) = match kind {
            ServiceKind::GoogleFree => ("谷歌翻译", "https://translate.googleapis.com"),
            ServiceKind::BingFree => ("必应翻译", "https://api-edge.cognitive.microsofttranslator.com"),
            ServiceKind::DeepL => ("DeepL / DeepLX", "https://api-free.deepl.com/v2/translate"),
            ServiceKind::Gemini => return Self::new_gemini(),
            ServiceKind::Ollama => return Self::new_ollama(),
            ServiceKind::OpenAiCompat => return Self::new_from_openai_preset("deepseek"),
        };
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.to_string(),
            kind,
            enabled: true,
            provider_id: format!("{:?}", kind).to_lowercase(),
            endpoint: endpoint.to_string(),
            api_key: String::new(),
            model: String::new(),
            stream: false,
            prompt_style: "general".to_string(),
            system_prompt: String::new(),
            user_prompt: String::new(),
            temperature: 0.1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub selection_translate: String,
    pub input_translate: String,
    pub ocr_translate: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            selection_translate: "Alt+D".to_string(),
            input_translate: "Alt+A".to_string(),
            ocr_translate: "Alt+S".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    System,
    Direct,
    Custom,
}

impl Default for ProxyMode {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyConfig {
    #[serde(default)]
    pub mode: ProxyMode,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default = "default_no_proxy")]
    pub no_proxy: String,
}

fn default_no_proxy() -> String {
    "localhost,127.0.0.1,::1".to_string()
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            mode: ProxyMode::System,
            url: String::new(),
            username: String::new(),
            password: String::new(),
            no_proxy: default_no_proxy(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebDavConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default = "default_remote_path")]
    pub remote_path: String,
}

fn default_remote_path() -> String {
    "pot-gpui-backup.json".to_string()
}

impl Default for WebDavConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            username: String::new(),
            password: String::new(),
            remote_path: default_remote_path(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemePreference,
    #[serde(default)]
    pub theme_preset: ThemePreset,
    #[serde(default)]
    pub density: UiDensity,
    #[serde(default = "default_true")]
    pub render_markdown: bool,
    pub server_port: u16,
    pub source_lang: String,
    pub target_lang: String,
    pub second_lang: String,
    pub auto_copy: AutoCopyMode,
    pub delete_newline: bool,
    pub close_on_blur: bool,
    pub always_on_top: bool,
    pub follow_mouse: bool,
    pub history_enabled: bool,
    #[serde(default)]
    pub enter_to_translate: bool,
    pub ocr_lang: String,
    pub hotkeys: HotkeyConfig,
    #[serde(default)]
    pub proxy: ProxyConfig,
    #[serde(default)]
    pub webdav: WebDavConfig,
    pub services: Vec<ServiceInstance>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            theme_preset: ThemePreset::AppleLight,
            density: UiDensity::Standard,
            render_markdown: true,
            server_port: 60828,
            source_lang: "auto".to_string(),
            target_lang: "zh_cn".to_string(),
            second_lang: "en".to_string(),
            auto_copy: AutoCopyMode::Disable,
            delete_newline: false,
            close_on_blur: true,
            always_on_top: false,
            follow_mouse: true,
            history_enabled: true,
            enter_to_translate: false,
            ocr_lang: "auto".to_string(),
            hotkeys: HotkeyConfig::default(),
            proxy: ProxyConfig::default(),
            webdav: WebDavConfig::default(),
            services: vec![
                ServiceInstance::new_builtin(ServiceKind::BingFree),
                ServiceInstance::new_builtin(ServiceKind::GoogleFree),
            ],
        }
    }
}

impl AppConfig {
    /// Reset appearance, behavior, and hotkey preferences to factory defaults
    /// while preserving user-configured translation services, proxy, and WebDAV credentials
    /// (mirrors Pebrel's non-destructive "Restore defaults" contract).
    pub fn reset_preferences_preserving_credentials(&mut self) {
        let services = std::mem::take(&mut self.services);
        let webdav = std::mem::take(&mut self.webdav);
        let proxy = std::mem::take(&mut self.proxy);
        *self = Self::default();
        self.services = services;
        self.webdav = webdav;
        self.proxy = proxy;
    }
}

#[derive(Clone)]
pub struct ConfigStore {
    inner: Arc<RwLock<AppConfig>>,
    path: PathBuf,
}

impl ConfigStore {
    pub fn load() -> Self {
        let dir = config_dir_path();
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("config.json");

        let cfg = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
            .unwrap_or_default();

        let store = Self {
            inner: Arc::new(RwLock::new(cfg)),
            path,
        };
        let _ = store.save();
        store
    }

    pub fn get(&self) -> AppConfig {
        self.inner.read().expect("config lock").clone()
    }

    pub fn update<F: FnOnce(&mut AppConfig)>(&self, f: F) {
        {
            let mut guard = self.inner.write().expect("config lock");
            f(&mut guard);
        }
        let _ = self.save();
        crate::event::emit(crate::event::AppEvent::ConfigChanged);
    }

    pub fn replace_all(&self, new_cfg: AppConfig) -> anyhow::Result<()> {
        {
            let mut guard = self.inner.write().expect("config lock");
            *guard = new_cfg;
        }
        self.save()?;
        crate::event::emit(crate::event::AppEvent::ConfigChanged);
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let guard = self.inner.read().expect("config lock");
        let json = serde_json::to_string_pretty(&*guard)?;
        fs::write(&self.path, json)?;
        Ok(())
    }

    pub fn config_path(&self) -> PathBuf {
        self.path.clone()
    }
}

pub fn config_dir_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pot-gpui")
}
