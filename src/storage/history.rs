use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::config::config_dir_path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub id: i64,
    pub source_text: String,
    pub result_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub service_name: String,
    pub timestamp_ms: i64,
}

#[derive(Clone)]
pub struct HistoryStore {
    conn: Arc<Mutex<Connection>>,
}

impl HistoryStore {
    pub fn open() -> anyhow::Result<Self> {
        let dir = config_dir_path();
        std::fs::create_dir_all(&dir)?;
        let db_path: PathBuf = dir.join("history.db");
        let conn = Connection::open(db_path)?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_text TEXT NOT NULL,
                result_text TEXT NOT NULL,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                service_name TEXT NOT NULL,
                timestamp_ms INTEGER NOT NULL
            )",
            [],
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn insert(
        &self,
        source_text: &str,
        result_text: &str,
        source_lang: &str,
        target_lang: &str,
        service_name: &str,
    ) -> anyhow::Result<()> {
        let guard = self.conn.lock().expect("history db lock");
        guard.execute(
            "INSERT INTO history (source_text, result_text, source_lang, target_lang, service_name, timestamp_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                source_text,
                result_text,
                source_lang,
                target_lang,
                service_name,
                Utc::now().timestamp_millis()
            ],
        )?;
        Ok(())
    }

    pub fn list_recent(&self, query: &str, limit: usize) -> Vec<HistoryRecord> {
        let guard = self.conn.lock().expect("history db lock");
        let mut records = Vec::new();
        let trimmed = query.trim();
        let sql = if trimmed.is_empty() {
            "SELECT id, source_text, result_text, source_lang, target_lang, service_name, timestamp_ms
             FROM history ORDER BY id DESC LIMIT ?1"
        } else {
            "SELECT id, source_text, result_text, source_lang, target_lang, service_name, timestamp_ms
             FROM history WHERE source_text LIKE ?1 OR result_text LIKE ?1 ORDER BY id DESC LIMIT ?2"
        };

        if let Ok(mut stmt) = guard.prepare(sql) {
            let map_row = |row: &rusqlite::Row<'_>| {
                Ok(HistoryRecord {
                    id: row.get(0)?,
                    source_text: row.get(1)?,
                    result_text: row.get(2)?,
                    source_lang: row.get(3)?,
                    target_lang: row.get(4)?,
                    service_name: row.get(5)?,
                    timestamp_ms: row.get(6)?,
                })
            };

            let rows = if trimmed.is_empty() {
                stmt.query_map(params![limit as i64], map_row)
            } else {
                let like = format!("%{}%", trimmed);
                stmt.query_map(params![like, limit as i64], map_row)
            };

            if let Ok(iter) = rows {
                for item in iter.flatten() {
                    records.push(item);
                }
            }
        }
        records
    }

    pub fn delete(&self, id: i64) -> anyhow::Result<()> {
        let guard = self.conn.lock().expect("history db lock");
        guard.execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear(&self) -> anyhow::Result<()> {
        let guard = self.conn.lock().expect("history db lock");
        guard.execute("DELETE FROM history", [])?;
        guard.execute("VACUUM", [])?;
        Ok(())
    }

    pub fn list_all(&self) -> Vec<HistoryRecord> {
        let guard = self.conn.lock().expect("history db lock");
        let mut records = Vec::new();
        let sql = "SELECT id, source_text, result_text, source_lang, target_lang, service_name, timestamp_ms
                   FROM history ORDER BY timestamp_ms ASC, id ASC";
        if let Ok(mut stmt) = guard.prepare(sql) {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok(HistoryRecord {
                    id: row.get(0)?,
                    source_text: row.get(1)?,
                    result_text: row.get(2)?,
                    source_lang: row.get(3)?,
                    target_lang: row.get(4)?,
                    service_name: row.get(5)?,
                    timestamp_ms: row.get(6)?,
                })
            }) {
                for item in iter.flatten() {
                    records.push(item);
                }
            }
        }
        records
    }

    pub fn import_records(&self, records: &[HistoryRecord]) -> anyhow::Result<usize> {
        let guard = self.conn.lock().expect("history db lock");
        let mut inserted = 0usize;
        for rec in records {
            let exists: i64 = guard
                .query_row(
                    "SELECT COUNT(1) FROM history WHERE source_text = ?1 AND result_text = ?2 AND service_name = ?3 AND timestamp_ms = ?4",
                    params![rec.source_text, rec.result_text, rec.service_name, rec.timestamp_ms],
                    |row| row.get(0),
                )
                .unwrap_or(0);
            if exists == 0 {
                guard.execute(
                    "INSERT INTO history (source_text, result_text, source_lang, target_lang, service_name, timestamp_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        rec.source_text,
                        rec.result_text,
                        rec.source_lang,
                        rec.target_lang,
                        rec.service_name,
                        rec.timestamp_ms
                    ],
                )?;
                inserted += 1;
            }
        }
        Ok(inserted)
    }
}
