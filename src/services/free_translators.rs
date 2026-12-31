use anyhow::{anyhow, Context};
use serde_json::{json, Value};

use crate::config::ServiceInstance;
use crate::services::http_client;

fn to_google_lang(code: &str) -> &'static str {
    match code {
        "auto" => "auto",
        "zh_cn" => "zh-CN",
        "zh_tw" => "zh-TW",
        "en" => "en",
        "ja" => "ja",
        "ko" => "ko",
        "fr" => "fr",
        "de" => "de",
        "es" => "es",
        "ru" => "ru",
        "it" => "it",
        "pt_pt" => "pt",
        _ => "en",
    }
}

fn to_bing_lang(code: &str) -> &'static str {
    match code {
        "auto" => "",
        "zh_cn" => "zh-Hans",
        "zh_tw" => "zh-Hant",
        "en" => "en",
        "ja" => "ja",
        "ko" => "ko",
        "fr" => "fr",
        "de" => "de",
        "es" => "es",
        "ru" => "ru",
        "it" => "it",
        "pt_pt" => "pt",
        _ => "en",
    }
}

fn to_deepl_lang(code: &str) -> &'static str {
    match code {
        "zh_cn" | "zh_tw" => "ZH",
        "en" => "EN",
        "ja" => "JA",
        "ko" => "KO",
        "fr" => "FR",
        "de" => "DE",
        "es" => "ES",
        "ru" => "RU",
        "it" => "IT",
        "pt_pt" => "PT",
        _ => "EN",
    }
}

pub async fn google_translate(text: &str, from: &str, to: &str) -> anyhow::Result<String> {
    let sl = to_google_lang(from);
    let tl = to_google_lang(to);
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={}&tl={}&dt=t&q={}",
        sl,
        tl,
        urlencoding::encode(text)
    );
    let resp = http_client()
        .get(&url)
        .send()
        .await
        .context("谷歌翻译请求失败")?;
    if !resp.status().is_success() {
        return Err(anyhow!("Google HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await?;
    let mut out = String::new();
    if let Some(sentences) = val.get(0).and_then(|v| v.as_array()) {
        for item in sentences {
            if let Some(piece) = item.get(0).and_then(|p| p.as_str()) {
                out.push_str(piece);
            }
        }
    }
    if out.is_empty() {
        return Err(anyhow!("谷歌翻译返回为空"));
    }
    Ok(out.trim().to_string())
}

pub async fn bing_translate(text: &str, from: &str, to: &str) -> anyhow::Result<String> {
    let token = http_client()
        .get("https://edge.microsoft.com/translate/auth")
        .send()
        .await
        .context("获取必应翻译 Token 失败")?
        .text()
        .await?;

    let sl = to_bing_lang(from);
    let tl = to_bing_lang(to);
    let mut url = format!(
        "https://api-edge.cognitive.microsofttranslator.com/translate?api-version=3.0&to={}",
        tl
    );
    if !sl.is_empty() {
        url.push_str(&format!("&from={}", sl));
    }

    let resp = http_client()
        .post(&url)
        .bearer_auth(token.trim())
        .json(&json!([{ "Text": text }]))
        .send()
        .await
        .context("必应翻译请求失败")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Bing HTTP {} - {}", status, body));
    }
    let val: Value = resp.json().await?;
    let out = val[0]["translations"][0]["text"]
        .as_str()
        .ok_or_else(|| anyhow!("必应翻译返回为空"))?;
    Ok(out.trim().to_string())
}

pub async fn deepl_translate(
    service: &ServiceInstance,
    text: &str,
    from: &str,
    to: &str,
) -> anyhow::Result<String> {
    let endpoint = if service.endpoint.trim().is_empty() {
        "https://api-free.deepl.com/v2/translate"
    } else {
        service.endpoint.trim()
    };

    // DeepLX custom URL without API Key
    if service.api_key.trim().is_empty() && !endpoint.contains("deepl.com") {
        let mut payload = json!({
            "text": text,
            "target_lang": to_deepl_lang(to),
        });
        if from != "auto" {
            payload["source_lang"] = json!(to_deepl_lang(from));
        }
        let resp = http_client()
            .post(endpoint)
            .json(&payload)
            .send()
            .await
            .context("DeepLX 请求失败")?;
        if !resp.status().is_success() {
            return Err(anyhow!("DeepLX HTTP {}", resp.status()));
        }
        let val: Value = resp.json().await?;
        let out = val["data"]
            .as_str()
            .ok_or_else(|| anyhow!("DeepLX 返回为空: {}", val))?;
        return Ok(out.trim().to_string());
    }

    if service.api_key.trim().is_empty() {
        return Err(anyhow!("DeepL 官方接口需要填写 Auth Key，或将地址改为 DeepLX 地址"));
    }

    let mut payload = json!({
        "text": [text],
        "target_lang": to_deepl_lang(to),
    });
    if from != "auto" {
        payload["source_lang"] = json!(to_deepl_lang(from));
    }

    let resp = http_client()
        .post(endpoint)
        .header("Authorization", format!("DeepL-Auth-Key {}", service.api_key.trim()))
        .json(&payload)
        .send()
        .await
        .context("DeepL 请求失败")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("DeepL HTTP {} - {}", status, body));
    }
    let val: Value = resp.json().await?;
    let out = val["translations"][0]["text"]
        .as_str()
        .ok_or_else(|| anyhow!("DeepL 返回为空"))?;
    Ok(out.trim().to_string())
}
