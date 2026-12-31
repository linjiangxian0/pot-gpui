pub mod free_translators;
pub mod gemini;
pub mod ollama;
pub mod openai_compat;

use async_channel::Sender;
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

use crate::config::{ProxyConfig, ProxyMode, ServiceInstance, ServiceKind};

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

fn merged_no_proxy(custom: &str) -> String {
    let mut items: Vec<String> = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    for part in custom.split([',', ';', '\n', ' ']) {
        let trimmed = part.trim();
        if !trimmed.is_empty() && !items.iter().any(|x| x.eq_ignore_ascii_case(trimmed)) {
            items.push(trimmed.to_string());
        }
    }
    items.join(",")
}

/// Builds a `reqwest::Client` respecting `ProxyConfig` (System / Direct / Custom HTTP & SOCKS5)
/// while always bypassing loopback hosts so local Ollama models keep working.
pub fn build_http_client(
    proxy: &ProxyConfig,
    connect_timeout: Duration,
    timeout: Duration,
) -> anyhow::Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(timeout);

    match proxy.mode {
        ProxyMode::System => {
            // reqwest with `system-proxy` automatically respects OS proxy & HTTP(S)_PROXY env vars
        }
        ProxyMode::Direct => {
            builder = builder.no_proxy();
        }
        ProxyMode::Custom => {
            let raw_url = proxy.url.trim();
            if raw_url.is_empty() {
                anyhow::bail!("请先填写自定义代理地址（例如 http://127.0.0.1:7890 或 socks5://127.0.0.1:7890）");
            }
            let mut p = reqwest::Proxy::all(raw_url)
                .map_err(|e| anyhow::anyhow!("代理地址格式无效（{}）：{}", raw_url, e))?;
            if !proxy.username.trim().is_empty() {
                p = p.basic_auth(proxy.username.trim(), proxy.password.as_str());
            }
            let bypass = merged_no_proxy(&proxy.no_proxy);
            p = p.no_proxy(reqwest::NoProxy::from_string(&bypass));
            builder = builder.no_proxy().proxy(p);
        }
    }

    Ok(builder.build()?)
}

fn shared_http_state() -> &'static RwLock<(ProxyConfig, reqwest::Client)> {
    static STATE: OnceLock<RwLock<(ProxyConfig, reqwest::Client)>> = OnceLock::new();
    STATE.get_or_init(|| {
        let default_proxy = ProxyConfig::default();
        let client = build_http_client(
            &default_proxy,
            Duration::from_secs(12),
            Duration::from_secs(90),
        )
        .unwrap_or_else(|_| reqwest::Client::new());
        RwLock::new((default_proxy, client))
    })
}

/// Hot-reloads the shared HTTP client whenever proxy settings change.
pub fn sync_http_proxy(proxy: &ProxyConfig) {
    let state = shared_http_state();
    {
        if let Ok(guard) = state.read() {
            if &guard.0 == proxy {
                return;
            }
        }
    }
    let next_client = match build_http_client(proxy, Duration::from_secs(12), Duration::from_secs(90))
    {
        Ok(c) => c,
        Err(err) => {
            log::warn!("Invalid proxy config ({}), falling back to direct client", err);
            build_http_client(
                &ProxyConfig {
                    mode: ProxyMode::Direct,
                    ..ProxyConfig::default()
                },
                Duration::from_secs(12),
                Duration::from_secs(90),
            )
            .unwrap_or_else(|_| reqwest::Client::new())
        }
    };
    if let Ok(mut guard) = state.write() {
        *guard = (proxy.clone(), next_client);
    }
}

pub fn current_proxy_config() -> ProxyConfig {
    shared_http_state()
        .read()
        .map(|g| g.0.clone())
        .unwrap_or_default()
}

pub fn http_client() -> reqwest::Client {
    shared_http_state()
        .read()
        .map(|g| g.1.clone())
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Tests connectivity through the provided proxy configuration (used by the Proxy settings tab).
pub async fn test_proxy_connection(proxy: ProxyConfig) -> anyhow::Result<String> {
    let client = build_http_client(&proxy, Duration::from_secs(8), Duration::from_secs(12))?;
    let started = Instant::now();
    let test_url = "https://www.gstatic.com/generate_204";
    let resp = client
        .get(test_url)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("代理连接失败：{}", e))?;
    let elapsed = started.elapsed().as_millis();
    let status = resp.status();
    if status.is_success() || status.as_u16() == 204 {
        let mode_label = match proxy.mode {
            ProxyMode::System => "系统代理",
            ProxyMode::Direct => "直连网络",
            ProxyMode::Custom => "自定义代理",
        };
        Ok(format!(
            "{}连通正常 (HTTP {} · {}ms)",
            mode_label,
            status.as_u16(),
            elapsed
        ))
    } else {
        anyhow::bail!("代理返回异常状态码 HTTP {} ({}ms)", status.as_u16(), elapsed)
    }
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
