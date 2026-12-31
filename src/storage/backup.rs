use anyhow::{anyhow, Context};
use chrono::Local;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::config::{config_dir_path, AppConfig, ConfigStore, WebDavConfig};
use crate::storage::history::{HistoryRecord, HistoryStore};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub version: u32,
    pub exported_at: String,
    pub config: AppConfig,
    #[serde(default)]
    pub history: Vec<HistoryRecord>,
}

pub fn default_backup_dir() -> PathBuf {
    config_dir_path().join("backups")
}

pub fn build_bundle(config: &ConfigStore, history: &HistoryStore) -> BackupBundle {
    BackupBundle {
        version: 1,
        exported_at: Local::now().to_rfc3339(),
        config: config.get(),
        history: history.list_all(),
    }
}

pub fn apply_bundle(
    config: &ConfigStore,
    history: &HistoryStore,
    bundle: BackupBundle,
) -> anyhow::Result<(usize, usize)> {
    let service_count = bundle.config.services.len();
    config.replace_all(bundle.config)?;
    let imported_hist = history.import_records(&bundle.history)?;
    Ok((service_count, imported_hist))
}

/// Exports configuration & history JSON bundle to `custom_path` or `config_dir/backups/pot-gpui-backup-*.json`.
pub fn export_to_file(
    config: &ConfigStore,
    history: &HistoryStore,
    custom_path: Option<&str>,
) -> anyhow::Result<PathBuf> {
    let target = match custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => {
            let pb = PathBuf::from(p);
            if pb.is_dir() {
                pb.join(format!(
                    "pot-gpui-backup-{}.json",
                    Local::now().format("%Y%m%d-%H%M%S")
                ))
            } else {
                pb
            }
        }
        None => {
            let dir = default_backup_dir();
            fs::create_dir_all(&dir)?;
            dir.join(format!(
                "pot-gpui-backup-{}.json",
                Local::now().format("%Y%m%d-%H%M%S")
            ))
        }
    };

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }

    let bundle = build_bundle(config, history);
    let json = serde_json::to_string_pretty(&bundle)?;
    fs::write(&target, json).with_context(|| format!("写入备份文件失败: {}", target.display()))?;
    Ok(target)
}

/// Finds the most recently modified local `.json` backup inside `config_dir/backups/`.
pub fn find_latest_local_backup() -> Option<PathBuf> {
    let dir = default_backup_dir();
    let entries = fs::read_dir(dir).ok()?;
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .max_by_key(|p| {
            fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
        })
}

/// Imports configuration & history from a JSON bundle file.
pub fn import_from_file(
    config: &ConfigStore,
    history: &HistoryStore,
    path: &Path,
) -> anyhow::Result<(usize, usize)> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("读取备份文件失败: {}", path.display()))?;
    let bundle: BackupBundle = serde_json::from_str(&raw).context("备份文件 JSON 格式无效")?;
    apply_bundle(config, history, bundle)
}

fn build_webdav_target_url(cfg: &WebDavConfig) -> anyhow::Result<String> {
    let base = cfg.url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(anyhow!("请先填写 WebDAV 服务器地址"));
    }
    let remote = cfg.remote_path.trim().trim_start_matches('/');
    let file = if remote.is_empty() {
        "pot-gpui-backup.json"
    } else {
        remote
    };
    Ok(format!("{}/{}", base, file))
}

fn webdav_client() -> anyhow::Result<reqwest::Client> {
    let proxy = crate::services::current_proxy_config();
    crate::services::build_http_client(&proxy, Duration::from_secs(10), Duration::from_secs(20))
}

pub async fn webdav_test(cfg: WebDavConfig) -> anyhow::Result<String> {
    let base = cfg.url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(anyhow!("请先填写 WebDAV 服务器地址"));
    }
    let client = webdav_client()?;
    let mut req = client.request(Method::OPTIONS, base);
    if !cfg.username.trim().is_empty() {
        req = req.basic_auth(cfg.username.trim(), Some(cfg.password.as_str()));
    }
    let resp = req.send().await.context("无法连接 WebDAV 服务器")?;
    let status = resp.status();
    if status.is_success() || status.as_u16() == 207 {
        Ok(format!("WebDAV 连接成功 (HTTP {})", status.as_u16()))
    } else if status.as_u16() == 401 || status.as_u16() == 403 {
        Err(anyhow!("认证失败 (HTTP {})，请检查用户名与应用密码", status.as_u16()))
    } else {
        Err(anyhow!("WebDAV 返回异常状态: HTTP {}", status.as_u16()))
    }
}

pub async fn webdav_upload(
    config: ConfigStore,
    history: HistoryStore,
    webdav: WebDavConfig,
) -> anyhow::Result<String> {
    let target_url = build_webdav_target_url(&webdav)?;
    let bundle = build_bundle(&config, &history);
    let body = serde_json::to_string_pretty(&bundle)?;
    let hist_len = bundle.history.len();

    let client = webdav_client()?;
    let mut req = client
        .put(&target_url)
        .header("Content-Type", "application/json; charset=utf-8")
        .body(body);
    if !webdav.username.trim().is_empty() {
        req = req.basic_auth(webdav.username.trim(), Some(webdav.password.as_str()));
    }

    let resp = req.send().await.context("上传到 WebDAV 失败")?;
    let status = resp.status();
    if status.is_success() {
        Ok(format!(
            "已上传备份（含 {} 条历史）到 {}",
            hist_len, target_url
        ))
    } else {
        let text = resp.text().await.unwrap_or_default();
        Err(anyhow!(
            "WebDAV 上传失败 (HTTP {}): {}",
            status.as_u16(),
            text.chars().take(160).collect::<String>()
        ))
    }
}

pub async fn webdav_download_and_restore(
    config: ConfigStore,
    history: HistoryStore,
    webdav: WebDavConfig,
) -> anyhow::Result<(usize, usize)> {
    let target_url = build_webdav_target_url(&webdav)?;
    let client = webdav_client()?;
    let mut req = client.get(&target_url);
    if !webdav.username.trim().is_empty() {
        req = req.basic_auth(webdav.username.trim(), Some(webdav.password.as_str()));
    }

    let resp = req.send().await.context("从 WebDAV 下载备份失败")?;
    let status = resp.status();
    if !status.is_success() {
        return Err(anyhow!("WebDAV 下载失败 (HTTP {})", status.as_u16()));
    }

    let text = resp.text().await?;
    let bundle: BackupBundle = serde_json::from_str(&text).context("云端备份文件 JSON 格式无效")?;
    apply_bundle(&config, &history, bundle)
}
