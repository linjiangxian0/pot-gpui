use anyhow::{anyhow, Context};
use async_channel::Sender;
use futures_util::StreamExt;
use serde_json::{json, Value};

use crate::config::presets::build_prompt_pair;
use crate::config::ServiceInstance;
use crate::services::{http_client, render_prompt, StreamUpdate};

pub fn normalize_completions_url(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return "https://api.openai.com/v1/chat/completions".to_string();
    }
    if !s.starts_with("http://") && !s.starts_with("https://") {
        s = format!("https://{}", s);
    }
    let trimmed = s.trim_end_matches('/');
    if trimmed.ends_with("/chat/completions") {
        return trimmed.to_string();
    }
    if trimmed.ends_with("/v1")
        || trimmed.ends_with("/v2")
        || trimmed.ends_with("/v3")
        || trimmed.ends_with("/v4")
        || trimmed.ends_with("/compatible-mode/v1")
    {
        format!("{}/chat/completions", trimmed)
    } else {
        format!("{}/v1/chat/completions", trimmed)
    }
}

pub fn derive_models_url(raw: &str) -> String {
    let completions = normalize_completions_url(raw);
    if let Some(prefix) = completions.strip_suffix("/chat/completions") {
        format!("{}/models", prefix)
    } else {
        format!("{}/v1/models", completions.trim_end_matches('/'))
    }
}

pub async fn fetch_models(endpoint: &str, api_key: &str) -> anyhow::Result<Vec<String>> {
    let url = derive_models_url(endpoint);
    let mut req = http_client().get(&url);
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }
    let resp = req.send().await.context("Failed to connect to models endpoint")?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {} - {}", status, body));
    }
    let json: Value = resp.json().await?;
    let mut ids: Vec<String> = json
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

pub async fn translate(
    service: &ServiceInstance,
    text: &str,
    from: &str,
    to: &str,
    detected: &str,
    tx: &Sender<StreamUpdate>,
) -> anyhow::Result<String> {
    if service.api_key.trim().is_empty() {
        return Err(anyhow!("请先配置 API Key"));
    }
    let url = normalize_completions_url(&service.endpoint);
    let (default_sys, default_usr) = build_prompt_pair(&service.prompt_style);
    let sys_prompt = if service.system_prompt.trim().is_empty() {
        default_sys
    } else {
        service.system_prompt.clone()
    };
    let usr_prompt = if service.user_prompt.trim().is_empty() {
        default_usr
    } else {
        service.user_prompt.clone()
    };

    let body = json!({
        "model": service.model.trim(),
        "stream": service.stream,
        "temperature": service.temperature,
        "messages": [
            { "role": "system", "content": render_prompt(&sys_prompt, text, from, to, detected) },
            { "role": "user", "content": render_prompt(&usr_prompt, text, from, to, detected) }
        ]
    });

    let resp = http_client()
        .post(&url)
        .bearer_auth(service.api_key.trim())
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .context("请求 AI 接口失败")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {}:\n{}", status, err_body));
    }

    if !service.stream {
        let json: Value = resp.json().await?;
        let content = json["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| anyhow!("返回内容为空: {}", json))?;
        return Ok(strip_quotes(content));
    }

    let mut accumulated = String::new();
    let mut buffer = String::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("读取流式响应失败")?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));

        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].trim().to_string();
            buffer.drain(..=pos);

            if line.is_empty() || !line.starts_with("data:") {
                continue;
            }
            let payload = line.trim_start_matches("data:").trim();
            if payload == "[DONE]" {
                break;
            }
            if let Ok(val) = serde_json::from_str::<Value>(payload) {
                if let Some(delta) = val["choices"][0]["delta"]["content"].as_str() {
                    if !delta.is_empty() {
                        accumulated.push_str(delta);
                        let _ = tx.send(StreamUpdate::Chunk(accumulated.clone())).await;
                    }
                }
            }
        }
    }

    Ok(strip_quotes(&accumulated))
}

fn strip_quotes(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}
