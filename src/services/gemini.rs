use anyhow::{anyhow, Context};
use async_channel::Sender;
use futures_util::StreamExt;
use serde_json::{json, Value};

use crate::config::presets::build_prompt_pair;
use crate::config::ServiceInstance;
use crate::services::{http_client, render_prompt, StreamUpdate};

fn clean_base(endpoint: &str) -> String {
    let mut s = endpoint.trim().trim_end_matches('/').to_string();
    if s.is_empty() {
        return "https://generativelanguage.googleapis.com".to_string();
    }
    if !s.starts_with("http://") && !s.starts_with("https://") {
        s = format!("https://{}", s);
    }
    if let Some(idx) = s.find("/v1") {
        s.truncate(idx);
    }
    s
}

pub async fn fetch_models(endpoint: &str, api_key: &str) -> anyhow::Result<Vec<String>> {
    if api_key.trim().is_empty() {
        return Err(anyhow!("请先填写 Gemini API Key"));
    }
    let url = format!(
        "{}/v1beta/models?key={}",
        clean_base(endpoint),
        urlencoding::encode(api_key.trim())
    );
    let resp = http_client().get(&url).send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {} - {}", status, body));
    }
    let json: Value = resp.json().await?;
    let mut ids: Vec<String> = json
        .get("models")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|item| {
                    item.get("supportedGenerationMethods")
                        .and_then(|m| m.as_array())
                        .map(|methods| methods.iter().any(|v| v.as_str() == Some("generateContent")))
                        .unwrap_or(true)
                })
                .filter_map(|item| {
                    item.get("name")
                        .and_then(|n| n.as_str())
                        .map(|n| n.trim_start_matches("models/").to_string())
                })
                .filter(|name| !name.contains("embedding") && !name.contains("aqa"))
                .collect()
        })
        .unwrap_or_default();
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
        return Err(anyhow!("请先配置 Gemini API Key"));
    }
    let base = clean_base(&service.endpoint);
    let model = if service.model.trim().is_empty() {
        "gemini-2.5-flash"
    } else {
        service.model.trim().trim_start_matches("models/")
    };

    let url = if service.stream {
        format!(
            "{}/v1beta/models/{}:streamGenerateContent?alt=sse&key={}",
            base,
            model,
            urlencoding::encode(service.api_key.trim())
        )
    } else {
        format!(
            "{}/v1beta/models/{}:generateContent?key={}",
            base,
            model,
            urlencoding::encode(service.api_key.trim())
        )
    };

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
        "systemInstruction": {
            "parts": [{ "text": render_prompt(&sys_prompt, text, from, to, detected) }]
        },
        "contents": [
            {
                "role": "user",
                "parts": [{ "text": render_prompt(&usr_prompt, text, from, to, detected) }]
            }
        ],
        "generationConfig": {
            "temperature": service.temperature
        }
    });

    let resp = http_client()
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .context("请求 Gemini 接口失败")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {}:\n{}", status, err_body));
    }

    if !service.stream {
        let json: Value = resp.json().await?;
        let out = json["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .ok_or_else(|| anyhow!("Gemini 返回为空: {}", json))?;
        return Ok(out.trim().to_string());
    }

    let mut accumulated = String::new();
    let mut buffer = String::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("读取 Gemini 流式响应失败")?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));

        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].trim().to_string();
            buffer.drain(..=pos);
            if !line.starts_with("data:") {
                continue;
            }
            let payload = line.trim_start_matches("data:").trim();
            if let Ok(val) = serde_json::from_str::<Value>(payload) {
                if let Some(delta) = val["candidates"][0]["content"]["parts"][0]["text"].as_str() {
                    if !delta.is_empty() {
                        accumulated.push_str(delta);
                        let _ = tx.send(StreamUpdate::Chunk(accumulated.clone())).await;
                    }
                }
            }
        }
    }

    Ok(accumulated.trim().to_string())
}
