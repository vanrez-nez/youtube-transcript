// SQLite-based transcript storage service
// Stores transcripts indefinitely at ./transcripts/storage.db

use crate::models::{
    state::{DigestCandidate, DigestStatus},
    transcript::EnhancedTranscript,
};
use anyhow::{Context, Result};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

// Type aliases for complex tuples
type EntityRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);
type DigestRow = (String, String, String, String, Option<String>);
type DigestMetadata = (String, String, String, Option<String>, String);

#[derive(Clone)]
pub struct CacheService {
    pool: Pool<SqliteConnectionManager>,
}

impl CacheService {
    pub fn new() -> Result<Self> {
        // Use project directory: ./transcripts/
        let cache_dir = PathBuf::from("./transcripts");

        // Create directory if it doesn't exist
        std::fs::create_dir_all(&cache_dir).context("Failed to create cache directory")?;

        // Migrate legacy filename cache.db -> storage.db
        let legacy_path = cache_dir.join("cache.db");
        let db_path = cache_dir.join("storage.db");
        if legacy_path.exists() && !db_path.exists() {
            std::fs::rename(&legacy_path, &db_path)
                .context("Failed to rename cache.db to storage.db")?;
        }

        // Initialize database schema with a temporary connection
        let mut conn = Connection::open(&db_path).context("Failed to open cache database")?;
        Self::init_schema(&mut conn)?;
        drop(conn); // Close temporary connection

        // Create connection pool
        let manager = SqliteConnectionManager::file(&db_path);
        let pool = Pool::builder()
            .max_size(15) // Allow up to 15 concurrent connections
            .build(manager)
            .context("Failed to create connection pool")?;

        Ok(Self { pool })
    }

    // Async wrapper for get operation
    pub async fn get(&self, video_id: &str) -> Result<Option<EnhancedTranscript>> {
        let video_id = video_id.to_string();
        let pool = self.pool.clone();

        tokio::task::spawn_blocking(move || Self::get_blocking(&pool, &video_id)).await?
    }

    // Synchronous get operation (runs in blocking thread)
    fn get_blocking(
        pool: &Pool<SqliteConnectionManager>,
        video_id: &str,
    ) -> Result<Option<EnhancedTranscript>> {
        let conn = pool.get().context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare(
            "SELECT video_id, title, channel, transcript, cached_at, upload_date
             FROM transcripts WHERE video_id = ?",
        )?;

        let result = stmt.query_row(params![video_id], |row| {
            let video_id: String = row.get(0)?;
            let title: String = row.get(1)?;
            let channel: String = row.get(2)?;
            let transcript_json: String = row.get(3)?;
            let cached_at: i64 = row.get(4)?;
            let upload_date: Option<String> = row.get(5)?;

            Ok((
                video_id,
                title,
                channel,
                transcript_json,
                cached_at,
                upload_date,
            ))
        });

        match result {
            Ok((video_id, title, channel, transcript_json, cached_at, upload_date)) => {
                let lines: Vec<String> = serde_json::from_str(&transcript_json)?;
                let text = lines.join("\n");

                Ok(Some(EnhancedTranscript {
                    video_id,
                    title,
                    channel,
                    upload_date,
                    cached_at: Some(cached_at),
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
        let pool = self.pool.clone();

        tokio::task::spawn_blocking(move || Self::set_blocking(&pool, &transcript)).await?
    }

    // Synchronous set operation (runs in blocking thread)
    fn set_blocking(
        pool: &Pool<SqliteConnectionManager>,
        transcript: &EnhancedTranscript,
    ) -> Result<()> {
        let conn = pool.get().context("Failed to get connection from pool")?;

        let transcript_json = serde_json::to_string(&transcript.lines)?;
        let cached_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        conn.execute(
            "INSERT OR REPLACE INTO transcripts
             (video_id, title, channel, transcript, cached_at, upload_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                &transcript.video_id,
                &transcript.title,
                &transcript.channel,
                &transcript_json,
                cached_at,
                &transcript.upload_date,
            ],
        )?;

        Ok(())
    }

    // List all cached transcripts
    pub async fn list_all(&self) -> Result<Vec<(String, String, String)>> {
        let pool = self.pool.clone();

        tokio::task::spawn_blocking(move || Self::list_all_blocking(&pool)).await?
    }

    // Synchronous list operation (runs in blocking thread)
    fn list_all_blocking(
        pool: &Pool<SqliteConnectionManager>,
    ) -> Result<Vec<(String, String, String)>> {
        let conn = pool.get().context("Failed to get connection from pool")?;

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

    fn init_schema(conn: &mut Connection) -> Result<()> {
        if !Self::table_exists(conn)? {
            Self::create_transcripts_table(conn)?;
            Self::create_digests_tables(conn)?;
            return Ok(());
        }

        let columns = Self::get_columns(conn)?;
        let has_text = columns.iter().any(|c| c == "text");
        let has_lines_json = columns.iter().any(|c| c == "lines_json");
        let has_transcript = columns.iter().any(|c| c == "transcript");
        let has_upload_date = columns.iter().any(|c| c == "upload_date");

        // Migrate legacy schema (text + lines_json) to new schema
        if has_text || has_lines_json || !has_transcript {
            let tx = conn.transaction()?;

            tx.execute("DROP TABLE IF EXISTS transcripts_old", [])?;
            tx.execute("ALTER TABLE transcripts RENAME TO transcripts_old", [])?;
            Self::create_transcripts_table(&tx)?;
            // Carry over existing transcript JSON and cached_at; upload_date unknown
            tx.execute(
                "INSERT INTO transcripts (video_id, title, channel, transcript, cached_at, upload_date)
                 SELECT video_id, title, channel, lines_json, cached_at, NULL FROM transcripts_old",
                [],
            )?;
            tx.execute("DROP TABLE transcripts_old", [])?;
            tx.commit()?;

            // Ensure digests tables exist after migration
            Self::create_digests_tables(conn)?;
            return Ok(());
        }

        if !has_upload_date {
            conn.execute("ALTER TABLE transcripts ADD COLUMN upload_date TEXT", [])?;
        }

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_cached_at ON transcripts(cached_at)",
            [],
        )?;

        Self::create_digests_tables(conn)?;
        Self::create_summary_tables(conn)?;

        Ok(())
    }

    fn create_transcripts_table(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS transcripts (
                video_id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                channel TEXT NOT NULL,
                transcript TEXT NOT NULL,
                cached_at INTEGER NOT NULL,
                upload_date TEXT
            )",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_cached_at ON transcripts(cached_at)",
            [],
        )?;
        Ok(())
    }

    fn create_digests_tables(conn: &Connection) -> Result<()> {
        // Drop legacy tables from very old schema
        let _ = conn.execute("DROP TABLE IF EXISTS digest_transcripts", []);
        let _ = conn.execute("DROP TABLE IF EXISTS digest_prompts", []);

        // Check if digests table exists
        let table_exists: bool = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name='digests'")?
            .query_row([], |row| Ok(row.get::<_, String>(0).is_ok()))
            .unwrap_or(false);

        if !table_exists {
            // Fresh install - create table with correct schema
            Self::create_digests_table_schema(conn)?;
            return Ok(());
        }

        // Table exists - check if schema is correct
        let mut stmt = conn.prepare("PRAGMA table_info(digests)")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
        let mut columns = Vec::new();
        for col in rows {
            columns.push(col?);
        }

        let has_video_id = columns.iter().any(|c| c == "video_id");
        let has_prompt = columns.iter().any(|c| c == "prompt");
        let has_response = columns.iter().any(|c| c == "response");
        let has_title = columns.iter().any(|c| c == "title");
        let has_overview = columns.iter().any(|c| c == "overview");
        let has_status = columns.iter().any(|c| c == "status");

        // If schema is missing required columns or has old columns, migrate
        if !has_video_id || !has_prompt || !has_response || has_title || has_overview {
            Self::migrate_digests_table(conn)?;
        } else if !has_status {
            // Add new status tracking columns to existing schema
            Self::add_status_columns(conn)?;
        }

        Ok(())
    }

    fn create_digests_table_schema(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS digests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL UNIQUE,
                prompt TEXT NOT NULL,
                response TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                error_message TEXT,
                retry_count INTEGER NOT NULL DEFAULT 0,
                last_attempted_at INTEGER,
                provider_used TEXT,
                created_at INTEGER NOT NULL,
                FOREIGN KEY(video_id) REFERENCES transcripts(video_id) ON DELETE CASCADE
            )",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_digests_video_id ON digests(video_id)",
            [],
        )?;
        Ok(())
    }

    fn migrate_digests_table(conn: &Connection) -> Result<()> {
        // Wrap migration in transaction for safety
        let tx = conn.unchecked_transaction()?;

        // Rename old table
        tx.execute("ALTER TABLE digests RENAME TO digests_old", [])?;

        // Create new table with correct schema
        tx.execute(
            "CREATE TABLE digests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL UNIQUE,
                prompt TEXT NOT NULL,
                response TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                FOREIGN KEY(video_id) REFERENCES transcripts(video_id) ON DELETE CASCADE
            )",
            [],
        )?;

        // Attempt to migrate existing records by matching titles to transcripts
        // This query will only migrate records where we can establish a valid FK relationship
        let migration_result = tx.execute(
            "INSERT OR IGNORE INTO digests (video_id, prompt, response, created_at)
             SELECT
                 t.video_id,
                 COALESCE(d.prompt, 'digest.md') as prompt,
                 COALESCE(d.response, d.overview, 'Migrated digest') as response,
                 d.created_at
             FROM digests_old d
             INNER JOIN transcripts t ON t.title = d.title
             WHERE d.created_at IS NOT NULL",
            [],
        );

        // If migration query fails (e.g., columns don't exist), that's ok - we'll just have an empty table
        let _ = migration_result;

        // Drop old table
        tx.execute("DROP TABLE digests_old", [])?;

        // Create index
        tx.execute(
            "CREATE INDEX IF NOT EXISTS idx_digests_video_id ON digests(video_id)",
            [],
        )?;

        tx.commit()?;
        Ok(())
    }

    fn add_status_columns(conn: &Connection) -> Result<()> {
        // Add new columns for status tracking
        conn.execute(
            "ALTER TABLE digests ADD COLUMN status TEXT NOT NULL DEFAULT 'pending'",
            [],
        )?;
        conn.execute("ALTER TABLE digests ADD COLUMN error_message TEXT", [])?;
        conn.execute(
            "ALTER TABLE digests ADD COLUMN retry_count INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        conn.execute(
            "ALTER TABLE digests ADD COLUMN last_attempted_at INTEGER",
            [],
        )?;
        conn.execute("ALTER TABLE digests ADD COLUMN provider_used TEXT", [])?;

        // Migrate existing data: infer status from response content
        // If response doesn't start with "Error", mark as success
        // If response starts with "Error generating digest", mark as failed
        conn.execute(
            "UPDATE digests SET status = CASE
                WHEN response LIKE 'Error generating digest%' THEN 'failed'
                WHEN response NOT LIKE 'Error%' THEN 'success'
                ELSE 'pending'
            END
            WHERE status = 'pending'",
            [],
        )?;

        // For failed records, move error message from response to error_message column
        conn.execute(
            "UPDATE digests SET error_message = response, response = ''
            WHERE status = 'failed'",
            [],
        )?;

        Ok(())
    }

    fn create_summary_tables(conn: &Connection) -> Result<()> {
        // Create digest_entities table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS digest_entities (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                digest_id INTEGER NOT NULL,
                entity TEXT NOT NULL,
                entity_normalized TEXT NOT NULL,
                entity_type TEXT NOT NULL,
                relevance TEXT NOT NULL,
                sentiment TEXT,
                signal_type TEXT,
                timeframe TEXT,
                connection_type TEXT,
                inference TEXT,
                context TEXT NOT NULL,
                price_mentioned TEXT,
                related_entities TEXT,
                extracted_at INTEGER NOT NULL,
                extraction_status TEXT NOT NULL DEFAULT 'success',
                extraction_error TEXT,
                FOREIGN KEY(video_id) REFERENCES transcripts(video_id) ON DELETE CASCADE,
                FOREIGN KEY(digest_id) REFERENCES digests(id) ON DELETE CASCADE
            )",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_digest_entities_entity_normalized ON digest_entities(entity_normalized)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_digest_entities_extracted_at ON digest_entities(extracted_at)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_digest_entities_entity_type ON digest_entities(entity_type)",
            [],
        )?;

        // Create entity_summaries table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS entity_summaries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                entity_normalized TEXT NOT NULL,
                date TEXT NOT NULL,
                mention_count INTEGER NOT NULL,
                digest_ids TEXT NOT NULL,
                video_ids TEXT NOT NULL,
                summary_text TEXT NOT NULL,
                sentiment_aggregate TEXT,
                created_at INTEGER NOT NULL,
                UNIQUE(entity_normalized, date)
            )",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entity_summaries_date ON entity_summaries(date DESC)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_entity_summaries_entity ON entity_summaries(entity_normalized)",
            [],
        )?;

        // Create daily_summaries table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS daily_summaries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                date TEXT NOT NULL UNIQUE,
                summary_text TEXT NOT NULL,
                entity_count INTEGER NOT NULL,
                digest_count INTEGER NOT NULL,
                video_count INTEGER NOT NULL,
                status TEXT NOT NULL DEFAULT 'success',
                error_message TEXT,
                created_at INTEGER NOT NULL,
                last_updated_at INTEGER NOT NULL
            )",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_daily_summaries_date ON daily_summaries(date DESC)",
            [],
        )?;

        Ok(())
    }

    fn table_exists(conn: &Connection) -> Result<bool> {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name='transcripts'")?;
        let exists: Option<String> = stmt.query_row([], |row| row.get(0)).optional()?;
        Ok(exists.is_some())
    }

    fn get_columns(conn: &Connection) -> Result<Vec<String>> {
        let mut stmt = conn.prepare("PRAGMA table_info(transcripts)")?;
        let rows = stmt.query_map([], |row| row.get(1))?;
        let mut cols = Vec::new();
        for col in rows {
            cols.push(col?);
        }
        Ok(cols)
    }

    // Helper to convert database status string to DigestStatus enum
    fn parse_digest_status(status_str: Option<String>) -> DigestStatus {
        match status_str.as_deref() {
            Some("pending") => DigestStatus::Pending,
            Some("processing") => DigestStatus::Processing,
            Some("success") => DigestStatus::Success,
            Some("failed") => DigestStatus::Failed,
            Some("rate_limited") => DigestStatus::RateLimited,
            _ => DigestStatus::NotAttempted,
        }
    }

    // Digest helpers
    pub fn list_recent_transcripts(&self, limit: usize) -> Result<Vec<DigestCandidate>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let mut stmt = conn.prepare(
            "SELECT t.video_id, t.title, t.channel, t.cached_at,
                    d.status, d.error_message, d.retry_count
             FROM transcripts t
             LEFT JOIN digests d ON t.video_id = d.video_id
             ORDER BY t.cached_at DESC
             LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            let status_str: Option<String> = row.get(4).ok();
            let status = Self::parse_digest_status(status_str);

            Ok(DigestCandidate {
                video_id: row.get(0)?,
                title: row.get(1)?,
                channel: row.get(2)?,
                cached_at: row.get(3)?,
                status,
                error_message: row.get(5).ok(),
                retry_count: row.get(6).unwrap_or(0),
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn list_pending_transcripts(&self) -> Result<Vec<DigestCandidate>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let mut stmt = conn.prepare(
            "SELECT t.video_id, t.title, t.channel, t.cached_at,
                    d.status, d.error_message, d.retry_count
             FROM transcripts t
             LEFT JOIN digests d ON t.video_id = d.video_id
             WHERE d.video_id IS NULL
                OR d.status IN ('failed', 'rate_limited', 'pending')",
        )?;

        let rows = stmt.query_map([], |row| {
            let status_str: Option<String> = row.get(4).ok();
            let status = Self::parse_digest_status(status_str);

            Ok(DigestCandidate {
                video_id: row.get(0)?,
                title: row.get(1)?,
                channel: row.get(2)?,
                cached_at: row.get(3)?,
                status,
                error_message: row.get(5).ok(),
                retry_count: row.get(6).unwrap_or(0),
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn list_all_transcripts(&self) -> Result<Vec<DigestCandidate>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let mut stmt = conn.prepare(
            "SELECT t.video_id, t.title, t.channel, t.cached_at,
                    d.status, d.error_message, d.retry_count
             FROM transcripts t
             LEFT JOIN digests d ON t.video_id = d.video_id
             ORDER BY t.cached_at DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            let status_str: Option<String> = row.get(4).ok();
            let status = Self::parse_digest_status(status_str);

            Ok(DigestCandidate {
                video_id: row.get(0)?,
                title: row.get(1)?,
                channel: row.get(2)?,
                cached_at: row.get(3)?,
                status,
                error_message: row.get(5).ok(),
                retry_count: row.get(6).unwrap_or(0),
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    #[allow(dead_code)]
    pub fn insert_digest_stub(&self, video_id: &str, prompt: &str, response: &str) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let created_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        conn.execute(
            "INSERT OR REPLACE INTO digests (video_id, prompt, response, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![video_id, prompt, response, created_at],
        )?;

        Ok(())
    }

    pub fn update_digest_status(
        &self,
        video_id: &str,
        status: &str,
        response: Option<&str>,
        error_message: Option<&str>,
        provider: Option<&str>,
        prompt: Option<&str>,
    ) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        // Check if digest exists
        let exists: bool = conn
            .prepare("SELECT 1 FROM digests WHERE video_id = ?1")?
            .query_row(params![video_id], |_| Ok(true))
            .unwrap_or(false);

        if exists {
            // Update existing digest
            conn.execute(
                "UPDATE digests
                 SET status = ?1,
                     error_message = ?2,
                     provider_used = ?3,
                     last_attempted_at = ?4,
                     response = COALESCE(?5, response),
                     prompt = COALESCE(?6, prompt)
                 WHERE video_id = ?7",
                params![
                    status,
                    error_message,
                    provider,
                    now,
                    response,
                    prompt,
                    video_id
                ],
            )?;
        } else {
            // Create new digest with status
            conn.execute(
                "INSERT INTO digests (video_id, prompt, response, status, error_message, provider_used, last_attempted_at, created_at, retry_count)
                 VALUES (?1, COALESCE(?2, 'digest.md'), COALESCE(?3, ''), ?4, ?5, ?6, ?7, ?7, 0)",
                params![
                    video_id,
                    prompt,
                    response.unwrap_or(""),
                    status,
                    error_message,
                    provider,
                    now
                ],
            )?;
        }

        Ok(())
    }

    pub fn increment_retry_count(&self, video_id: &str) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        conn.execute(
            "UPDATE digests SET retry_count = retry_count + 1 WHERE video_id = ?1",
            params![video_id],
        )?;

        Ok(())
    }

    // Entity extraction methods
    pub fn get_digest_id(&self, video_id: &str) -> Result<i64> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let digest_id = conn.query_row(
            "SELECT id FROM digests WHERE video_id = ?1",
            params![video_id],
            |row| row.get(0),
        )?;

        Ok(digest_id)
    }

    pub fn insert_entities(
        &self,
        digest_id: i64,
        video_id: &str,
        json_response: &str,
    ) -> Result<()> {
        use serde_json::Value;

        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        // Parse JSON response
        let parsed: Value = serde_json::from_str(json_response)
            .context("Failed to parse entity extraction JSON")?;

        let entities = parsed["entities"]
            .as_array()
            .context("Expected 'entities' array in JSON response")?;

        for entity in entities {
            let entity_name = entity["entity"].as_str().unwrap_or("");
            let entity_type = entity["entity_type"].as_str().unwrap_or("");
            let entity_normalized = Self::normalize_entity(entity_name, entity_type);

            let related_entities_json = serde_json::to_string(&entity["related_entities"])?;

            conn.execute(
                "INSERT INTO digest_entities
                 (video_id, digest_id, entity, entity_normalized, entity_type, relevance,
                  sentiment, signal_type, timeframe, connection_type, inference, context,
                  price_mentioned, related_entities, extracted_at, extraction_status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 'success')",
                params![
                    video_id,
                    digest_id,
                    entity_name,
                    entity_normalized,
                    entity_type,
                    entity["relevance"].as_str().unwrap_or(""),
                    entity["sentiment"].as_str(),
                    entity["signal_type"].as_str(),
                    entity["timeframe"].as_str(),
                    entity["connection_type"].as_str(),
                    entity["inference"].as_str(),
                    entity["context"].as_str().unwrap_or(""),
                    entity["price_mentioned"].as_str(),
                    related_entities_json,
                    now,
                ],
            )?;
        }

        Ok(())
    }

    pub fn mark_extraction_failed(&self, digest_id: i64, error: &str) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        conn.execute(
            "INSERT INTO digest_entities
             (video_id, digest_id, entity, entity_normalized, entity_type, relevance, context,
              extracted_at, extraction_status, extraction_error)
             SELECT video_id, ?1, '', '', '', '', '', ?2, 'failed', ?3
             FROM digests WHERE id = ?1",
            params![digest_id, now, error],
        )?;

        Ok(())
    }

    fn normalize_entity(entity: &str, entity_type: &str) -> String {
        let lower = entity.to_lowercase();

        // Token normalization
        if entity_type == "token" {
            return match lower.as_str() {
                "btc" | "bitcoin" => "Bitcoin".to_string(),
                "eth" | "ethereum" | "ether" => "Ethereum".to_string(),
                "sol" | "solana" => "Solana".to_string(),
                "usdt" | "tether" => "Tether".to_string(),
                "usdc" | "usd coin" => "USDC".to_string(),
                "bnb" | "binance coin" => "BNB".to_string(),
                "xrp" | "ripple" => "XRP".to_string(),
                "ada" | "cardano" => "Cardano".to_string(),
                "doge" | "dogecoin" => "Dogecoin".to_string(),
                "matic" | "polygon" => "Polygon".to_string(),
                "dot" | "polkadot" => "Polkadot".to_string(),
                "avax" | "avalanche" => "Avalanche".to_string(),
                "link" | "chainlink" => "Chainlink".to_string(),
                "atom" | "cosmos" => "Cosmos".to_string(),
                "uni" | "uniswap" => "Uniswap".to_string(),
                "arb" | "arbitrum" => "Arbitrum".to_string(),
                "op" | "optimism" => "Optimism".to_string(),
                _ => {
                    // Capitalize first letter for unknown tokens
                    let mut chars = entity.chars();
                    match chars.next() {
                        None => String::new(),
                        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                    }
                }
            };
        }

        // For other entity types, capitalize first letter
        let mut chars = entity.chars();
        match chars.next() {
            None => String::new(),
            Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        }
    }

    pub fn get_entities_for_date(&self, date: &str) -> Result<Vec<EntityRow>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare(
            "SELECT e.entity_normalized, e.entity_type, e.sentiment, e.context,
                    t.title, t.video_id, t.channel, t.upload_date
             FROM digest_entities e
             JOIN transcripts t ON e.video_id = t.video_id
             WHERE substr(t.upload_date, 1, 10) = ?1
               AND e.extraction_status = 'success'
             ORDER BY e.entity_normalized, e.extracted_at DESC",
        )?;

        let rows = stmt.query_map(params![date], |row| {
            Ok((
                row.get(0)?, // entity_normalized
                row.get(1)?, // entity_type
                row.get::<_, Option<String>>(2)?
                    .unwrap_or_else(|| "neutral".to_string()), // sentiment
                row.get(3)?, // context
                row.get(4)?, // title
                row.get(5)?, // video_id
                row.get(6)?, // channel
                row.get(7)?, // upload_date
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    // Entity and daily summary caching methods
    #[allow(dead_code)]
    pub fn get_entity_summary(
        &self,
        entity: &str,
        date: &str,
    ) -> Result<Option<(String, usize, String)>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let result = conn
            .query_row(
                "SELECT summary_text, mention_count, sentiment_aggregate
                 FROM entity_summaries
                 WHERE entity_normalized = ?1 AND date = ?2",
                params![entity, date],
                |row| {
                    Ok((
                        row.get(0)?, // summary_text
                        row.get(1)?, // mention_count
                        row.get::<_, Option<String>>(2)?
                            .unwrap_or_else(|| "neutral".to_string()), // sentiment_aggregate
                    ))
                },
            )
            .optional()?;

        Ok(result)
    }

    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub fn store_entity_summary(
        &self,
        entity: &str,
        date: &str,
        mention_count: usize,
        digest_ids: &[i64],
        video_ids: &[String],
        summary_text: &str,
        sentiment: Option<&str>,
    ) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        let digest_ids_json = serde_json::to_string(&digest_ids)?;
        let video_ids_json = serde_json::to_string(&video_ids)?;

        conn.execute(
            "INSERT OR REPLACE INTO entity_summaries
             (entity_normalized, date, mention_count, digest_ids, video_ids, summary_text,
              sentiment_aggregate, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entity,
                date,
                mention_count as i64,
                digest_ids_json,
                video_ids_json,
                summary_text,
                sentiment,
                now
            ],
        )?;

        Ok(())
    }

    pub fn get_daily_summary(&self, date: &str) -> Result<Option<(String, i64)>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let result = conn
            .query_row(
                "SELECT summary_text, last_updated_at
                 FROM daily_summaries
                 WHERE date = ?1",
                params![date],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        Ok(result)
    }

    pub fn store_daily_summary(
        &self,
        date: &str,
        summary_text: &str,
        entity_count: usize,
        digest_count: usize,
        video_count: usize,
    ) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

        conn.execute(
            "INSERT OR REPLACE INTO daily_summaries
             (date, summary_text, entity_count, digest_count, video_count, status, created_at, last_updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'success', ?6, ?6)",
            params![
                date,
                summary_text,
                entity_count as i64,
                digest_count as i64,
                video_count as i64,
                now
            ],
        )?;

        Ok(())
    }

    pub fn count_digests_since(&self, date: &str, timestamp: i64) -> Result<usize> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        // Parse date to Unix timestamps
        let start_ts = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .context("Invalid date format, expected YYYY-MM-DD")?
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp();
        let end_ts = start_ts + 86400; // +24 hours

        let count: i64 = conn.query_row(
            "SELECT COUNT(*)
             FROM digests
             WHERE created_at >= ?1 AND created_at < ?2 AND created_at > ?3",
            params![start_ts, end_ts, timestamp],
            |row| row.get(0),
        )?;

        Ok(count as usize)
    }

    pub fn get_digests_for_date(&self, date: &str) -> Result<Vec<DigestRow>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare(
            "SELECT d.video_id, t.title, t.channel, d.response, t.upload_date
             FROM digests d
             JOIN transcripts t ON d.video_id = t.video_id
             WHERE substr(t.upload_date, 1, 10) = ?1
               AND d.status = 'success'
             ORDER BY d.created_at ASC",
        )?;

        let rows = stmt.query_map(params![date], |row| {
            Ok((
                row.get(0)?, // video_id
                row.get(1)?, // title
                row.get(2)?, // channel
                row.get(3)?, // response
                row.get(4)?, // upload_date
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    #[allow(dead_code)]
    pub fn get_all_summary_dates(&self) -> Result<Vec<String>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare("SELECT date FROM daily_summaries ORDER BY date DESC")?;

        let rows = stmt.query_map(params![], |row| row.get(0))?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Get all unique dates from transcripts that have successful digests
    /// Returns dates in YYYY-MM-DD format (extracts date portion from ISO 8601 timestamps)
    pub fn get_all_dates_with_digests(&self) -> Result<Vec<String>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare(
            "SELECT DISTINCT substr(t.upload_date, 1, 10) as date
             FROM transcripts t
             INNER JOIN digests d ON t.video_id = d.video_id
             WHERE t.upload_date IS NOT NULL
               AND d.status = 'success'
             ORDER BY date DESC",
        )?;

        let rows = stmt.query_map(params![], |row| row.get(0))?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Get video IDs with old date format (date-only, no ISO 8601 timestamp)
    /// Returns list of (video_id, old_upload_date)
    pub fn get_videos_with_old_date_format(&self) -> Result<Vec<(String, Option<String>)>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare(
            "SELECT video_id, upload_date
             FROM transcripts
             WHERE upload_date IS NOT NULL
               AND upload_date NOT LIKE '%T%'",
        )?;

        let rows = stmt.query_map(params![], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Update only the upload_date field for a video (migration helper)
    pub fn update_upload_date(&self, video_id: &str, upload_date: &str) -> Result<()> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        conn.execute(
            "UPDATE transcripts SET upload_date = ?1 WHERE video_id = ?2",
            params![upload_date, video_id],
        )?;

        Ok(())
    }

    /// Get all digests with metadata (for export functionality)
    /// Returns (video_id, title, channel, upload_date, digest_response)
    pub fn get_all_digests_with_metadata(&self) -> Result<Vec<DigestMetadata>> {
        let conn = self
            .pool
            .get()
            .context("Failed to get connection from pool")?;

        let mut stmt = conn.prepare(
            "SELECT d.video_id, t.title, t.channel, t.upload_date, d.response
             FROM digests d
             INNER JOIN transcripts t ON d.video_id = t.video_id
             WHERE d.status = 'success'
             ORDER BY t.upload_date DESC",
        )?;

        let rows = stmt.query_map(params![], |row| {
            Ok((
                row.get(0)?, // video_id
                row.get(1)?, // title
                row.get(2)?, // channel
                row.get(3)?, // upload_date
                row.get(4)?, // response
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }
}
