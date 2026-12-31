use anyhow::{anyhow, Context};
use async_channel::Sender;
use futures_util::StreamExt;
use serde_json::{json, Value};

use crate::config::presets::build_prompt_pair;
use crate::config::ServiceInstance;
use crate::services::{http_client, render_prompt, StreamUpdate};

fn clean_host(endpoint: &str) -> String {
    let s = endpoint.trim().trim_end_matches('/');
    if s.is_empty() {
        "http://localhost:11434".to_string()
    } else if !s.starts_with("http://") && !s.starts_with("https://") {
        format!("http://{}", s)
    } else {
        s.to_string()
    }
}

pub async fn fetch_models(endpoint: &str) -> anyhow::Result<Vec<String>> {
    let url = format!("{}/api/tags", clean_host(endpoint));
    let resp = http_client()
        .get(&url)
        .send()
        .await
        .context("无法连接到 Ollama，请确认本地 Ollama 服务已启动")?;
    if !resp.status().is_success() {
        return Err(anyhow!("HTTP {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let ids = json
        .get("models")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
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
    let url = format!("{}/api/chat", clean_host(&service.endpoint));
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
        "messages": [
            { "role": "system", "content": render_prompt(&sys_prompt, text, from, to, detected) },
            { "role": "user", "content": render_prompt(&usr_prompt, text, from, to, detected) }
        ]
    });

    let resp = http_client()
        .post(&url)
        .json(&body)
        .send()
        .await
        .context("无法连接到 Ollama 服务")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {}:\n{}", status, err_body));
    }

    if !service.stream {
        let json: Value = resp.json().await?;
        let out = json["message"]["content"]
            .as_str()
            .ok_or_else(|| anyhow!("Ollama 返回为空"))?;
        return Ok(out.trim().to_string());
    }

    let mut accumulated = String::new();
    let mut buffer = String::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("读取 Ollama 流式响应失败")?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));

        while let Some(pos) = buffer.find('\n') {
            let line = buffer[..pos].trim().to_string();
            buffer.drain(..=pos);
            if line.is_empty() {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<Value>(&line) {
                if let Some(delta) = val["message"]["content"].as_str() {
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
