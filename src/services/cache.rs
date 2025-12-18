// SQLite-based transcript caching service
// Stores transcripts indefinitely at ./transcripts/cache.db

use crate::models::transcript::EnhancedTranscript;
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde_json;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct CacheService {
    db_path: PathBuf,
}

impl CacheService {
    pub fn new() -> Result<Self> {
        // Use project directory: ./transcripts/
        let cache_dir = PathBuf::from("./transcripts");

        // Create directory if it doesn't exist
        std::fs::create_dir_all(&cache_dir).context("Failed to create cache directory")?;

        let db_path = cache_dir.join("cache.db");

        // Initialize database schema
        let conn = Connection::open(&db_path).context("Failed to open cache database")?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS transcripts (
                video_id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                channel TEXT NOT NULL,
                text TEXT NOT NULL,
                lines_json TEXT NOT NULL,
                cached_at INTEGER NOT NULL
            )",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_cached_at ON transcripts(cached_at)",
            [],
        )?;

        Ok(Self { db_path })
    }

    // Async wrapper for get operation
    pub async fn get(&self, video_id: &str) -> Result<Option<EnhancedTranscript>> {
        let video_id = video_id.to_string();
        let db_path = self.db_path.clone();

        tokio::task::spawn_blocking(move || Self::get_blocking(&db_path, &video_id)).await?
    }

    // Synchronous get operation (runs in blocking thread)
    fn get_blocking(db_path: &PathBuf, video_id: &str) -> Result<Option<EnhancedTranscript>> {
        let conn = Connection::open(db_path)?;

        let mut stmt = conn.prepare(
            "SELECT video_id, title, channel, text, lines_json
             FROM transcripts WHERE video_id = ?",
        )?;

        let result = stmt.query_row(params![video_id], |row| {
            let video_id: String = row.get(0)?;
            let title: String = row.get(1)?;
            let channel: String = row.get(2)?;
            let text: String = row.get(3)?;
            let lines_json: String = row.get(4)?;

            Ok((video_id, title, channel, text, lines_json))
        });

        match result {
            Ok((video_id, title, channel, text, lines_json)) => {
                let lines: Vec<String> = serde_json::from_str(&lines_json)?;

                Ok(Some(EnhancedTranscript {
                    video_id,
                    title,
                    channel,
                    text,
                    lines,
                    search_matches: Vec::new(), // Always start empty
                }))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    // Async wrapper for set operation
    pub async fn set(&self, transcript: &EnhancedTranscript) -> Result<()> {
        let transcript = transcript.clone();
        let db_path = self.db_path.clone();

        tokio::task::spawn_blocking(move || Self::set_blocking(&db_path, &transcript)).await?
    }

    // Synchronous set operation (runs in blocking thread)
    fn set_blocking(db_path: &PathBuf, transcript: &EnhancedTranscript) -> Result<()> {
        let conn = Connection::open(db_path)?;

        let lines_json = serde_json::to_string(&transcript.lines)?;
        let cached_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        conn.execute(
            "INSERT OR REPLACE INTO transcripts
             (video_id, title, channel, text, lines_json, cached_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &transcript.video_id,
                &transcript.title,
                &transcript.channel,
                &transcript.text,
                &lines_json,
                cached_at,
            ],
        )?;

        Ok(())
    }

    // List all cached transcripts
    pub async fn list_all(&self) -> Result<Vec<(String, String, String)>> {
        let db_path = self.db_path.clone();

        tokio::task::spawn_blocking(move || Self::list_all_blocking(&db_path)).await?
    }

    // Synchronous list operation (runs in blocking thread)
    fn list_all_blocking(db_path: &PathBuf) -> Result<Vec<(String, String, String)>> {
        let conn = Connection::open(db_path)?;

        let mut stmt = conn
            .prepare("SELECT video_id, title, channel FROM transcripts ORDER BY cached_at DESC")?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get(0)?, // video_id
                row.get(1)?, // title
                row.get(2)?, // channel
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }
}
