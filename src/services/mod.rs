pub mod free_translators;
pub mod gemini;
pub mod ollama;
pub mod openai_compat;

use async_channel::Sender;
use std::sync::OnceLock;
use std::time::Duration;

use crate::config::{ServiceInstance, ServiceKind};

#[derive(Debug, Clone)]
pub enum StreamUpdate {
    Chunk(String),
    Done(String),
    Error(String),
}

pub const SUPPORTED_LANGUAGES: &[(&str, &str)] = &[
    ("auto", "自动检测"),
    ("zh_cn", "简体中文"),
    ("zh_tw", "繁體中文"),
    ("en", "英语"),
    ("ja", "日语"),
    ("ko", "韩语"),
    ("fr", "法语"),
    ("de", "德语"),
    ("es", "西班牙语"),
    ("ru", "俄语"),
    ("it", "意大利语"),
    ("pt_pt", "葡萄牙语"),
];

pub fn language_display_name(code: &str) -> &'static str {
    SUPPORTED_LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, label)| *label)
        .unwrap_or("English")
}

pub fn language_english_name(code: &str) -> &'static str {
    match code {
        "zh_cn" => "Simplified Chinese",
        "zh_tw" => "Traditional Chinese",
        "en" => "English",
        "ja" => "Japanese",
        "ko" => "Korean",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        "ru" => "Russian",
        "it" => "Italian",
        "pt_pt" => "Portuguese",
        _ => "Auto",
    }
}

pub fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(90))
            .build()
            .expect("build reqwest client")
    })
}

pub fn render_prompt(template: &str, text: &str, from: &str, to: &str, detected: &str) -> String {
    template
        .replace("$text", text)
        .replace("$from", language_english_name(from))
        .replace("$to", language_english_name(to))
        .replace("$detect", language_english_name(detected))
}

pub async fn translate_stream(
    service: ServiceInstance,
    text: String,
    from: String,
    to: String,
    detected: String,
    tx: Sender<StreamUpdate>,
) {
    let result = match service.kind {
        ServiceKind::OpenAiCompat => {
            openai_compat::translate(&service, &text, &from, &to, &detected, &tx).await
        }
        ServiceKind::Gemini => {
            gemini::translate(&service, &text, &from, &to, &detected, &tx).await
        }
        ServiceKind::Ollama => {
            ollama::translate(&service, &text, &from, &to, &detected, &tx).await
        }
        ServiceKind::GoogleFree => free_translators::google_translate(&text, &from, &to).await,
        ServiceKind::BingFree => free_translators::bing_translate(&text, &from, &to).await,
        ServiceKind::DeepL => free_translators::deepl_translate(&service, &text, &from, &to).await,
    };

    match result {
        Ok(final_text) => {
            let _ = tx.send(StreamUpdate::Done(final_text.trim().to_string())).await;
        }
        Err(err) => {
            let _ = tx.send(StreamUpdate::Error(err.to_string())).await;
        }
    }
}

pub async fn test_service_connection(service: ServiceInstance) -> anyhow::Result<(String, u128)> {
    let started = std::time::Instant::now();
    let (tx, _rx) = async_channel::unbounded();
    let mut cfg = service.clone();
    cfg.stream = false;

    let res = match cfg.kind {
        ServiceKind::OpenAiCompat => {
            openai_compat::translate(&cfg, "Hello, world!", "auto", "zh_cn", "en", &tx).await?
        }
        ServiceKind::Gemini => {
            gemini::translate(&cfg, "Hello, world!", "auto", "zh_cn", "en", &tx).await?
        }
        ServiceKind::Ollama => {
            ollama::translate(&cfg, "Hello, world!", "auto", "zh_cn", "en", &tx).await?
        }
        ServiceKind::GoogleFree => {
            free_translators::google_translate("Hello, world!", "auto", "zh_cn").await?
        }
        ServiceKind::BingFree => {
            free_translators::bing_translate("Hello, world!", "auto", "zh_cn").await?
        }
        ServiceKind::DeepL => {
            free_translators::deepl_translate(&cfg, "Hello, world!", "auto", "zh_cn").await?
        }
    };

    Ok((res.trim().to_string(), started.elapsed().as_millis()))
}

pub async fn fetch_models(service: &ServiceInstance) -> anyhow::Result<Vec<String>> {
    match service.kind {
        ServiceKind::OpenAiCompat => {
            openai_compat::fetch_models(&service.endpoint, &service.api_key).await
        }
        ServiceKind::Gemini => gemini::fetch_models(&service.endpoint, &service.api_key).await,
        ServiceKind::Ollama => ollama::fetch_models(&service.endpoint).await,
        _ => Ok(Vec::new()),
    }
}
