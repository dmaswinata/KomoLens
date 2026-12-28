//! Persistent SQLite translation cache with SHA-256 key isolation and LRU pruning.

use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::{hex_encode, Config};
use crate::error::Result;

/// Deterministic cache key incorporating text, languages, backend, and config digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheKey {
    pub key_hash: String,
    pub source_language: String,
    pub target_language: String,
    pub backend_id: String,
}

impl CacheKey {
    pub fn new(text: &str, backend_id: &str, config: &Config) -> Self {
        let cfg_hash = config.translation_fingerprint();
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(config.source_language.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(config.target_language.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(backend_id.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(cfg_hash.as_bytes());
        Self {
            key_hash: hex_encode(&hasher.finalize()),
            source_language: config.source_language.clone(),
            target_language: config.target_language.clone(),
            backend_id: backend_id.to_string(),
        }
    }
}

/// Cached translation entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheValue {
    pub translated: String,
    pub source_language: String,
    pub target_language: String,
    pub backend_id: String,
    pub timestamp: u64,
    pub access_count: u64,
}

impl CacheValue {
    pub fn new(translated: &str, source: &str, target: &str, backend_id: &str) -> Self {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            translated: translated.to_string(),
            source_language: source.to_string(),
            target_language: target.to_string(),
            backend_id: backend_id.to_string(),
            timestamp: ts,
            access_count: 1,
        }
    }
}

/// Thread-safe SQLite-backed translation cache.
pub struct Cache {
    conn: Mutex<Connection>,
    max_size: usize,
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cache")
            .field("max_size", &self.max_size)
            .finish()
    }
}

impl Cache {
    /// Open or create a persistent SQLite cache at `path`.
    pub fn open(path: &Path, max_size: usize) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)?;
        Self::init(conn, max_size)
    }

    /// Create an in-memory SQLite cache (useful for tests or ephemeral sessions).
    pub fn open_in_memory(max_size: usize) -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn, max_size)
    }

    fn init(conn: Connection, max_size: usize) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS translation_cache (
                 key_hash TEXT PRIMARY KEY,
                 translated TEXT NOT NULL,
                 source_language TEXT NOT NULL,
                 target_language TEXT NOT NULL,
                 backend_id TEXT NOT NULL,
                 timestamp INTEGER NOT NULL,
                 access_count INTEGER NOT NULL DEFAULT 1,
                 last_accessed INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_cache_backend ON translation_cache(backend_id);
             CREATE INDEX IF NOT EXISTS idx_cache_lru ON translation_cache(last_accessed, access_count);",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
            max_size: max_size.max(1),
        })
    }

    /// Retrieve a cached entry and bump its hit count / recency.
    pub fn get(&self, key: &CacheKey) -> Result<Option<CacheValue>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| crate::error::Error::Cache("Cache lock poisoned".to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT translated, source_language, target_language, backend_id, timestamp, access_count
             FROM translation_cache WHERE key_hash = ?1",
        )?;
        let value = stmt
            .query_row(params![key.key_hash], |row| {
                Ok(CacheValue {
                    translated: row.get(0)?,
                    source_language: row.get(1)?,
                    target_language: row.get(2)?,
                    backend_id: row.get(3)?,
                    timestamp: row.get::<_, i64>(4)?.max(0) as u64,
                    access_count: row.get::<_, i64>(5)?.max(0) as u64,
                })
            })
            .optional()?;

        if value.is_some() {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let _ = conn.execute(
                "UPDATE translation_cache SET access_count = access_count + 1, last_accessed = ?1 WHERE key_hash = ?2",
                params![now, key.key_hash],
            );
        }
        Ok(value)
    }

    /// Insert or update a cached translation, pruning oldest entries if above `max_size`.
    pub fn set(&self, key: &CacheKey, value: &CacheValue) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| crate::error::Error::Cache("Cache lock poisoned".to_string()))?;
        let now = value.timestamp as i64;
        conn.execute(
            "INSERT INTO translation_cache
                (key_hash, translated, source_language, target_language, backend_id, timestamp, access_count, last_accessed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?6)
             ON CONFLICT(key_hash) DO UPDATE SET
                translated = excluded.translated,
                source_language = excluded.source_language,
                target_language = excluded.target_language,
                backend_id = excluded.backend_id,
                timestamp = excluded.timestamp,
                last_accessed = excluded.last_accessed",
            params![
                key.key_hash,
                value.translated,
                value.source_language,
                value.target_language,
                value.backend_id,
                now,
            ],
        )?;

        let count: i64 =
            conn.query_row("SELECT COUNT(*) FROM translation_cache", [], |r| r.get(0))?;
        if count > self.max_size as i64 {
            let excess = count - self.max_size as i64;
            conn.execute(
                "DELETE FROM translation_cache WHERE key_hash IN (
                    SELECT key_hash FROM translation_cache
                    ORDER BY last_accessed ASC, access_count ASC
                    LIMIT ?1
                )",
                params![excess],
            )?;
        }
        Ok(())
    }

    /// Number of entries currently stored.
    pub fn len(&self) -> Result<usize> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| crate::error::Error::Cache("Cache lock poisoned".to_string()))?;
        let count: i64 =
            conn.query_row("SELECT COUNT(*) FROM translation_cache", [], |r| r.get(0))?;
        Ok(count.max(0) as usize)
    }

    pub fn is_empty(&self) -> Result<bool> {
        Ok(self.len()? == 0)
    }

    /// Invalidate all entries produced by a specific backend ID.
    pub fn invalidate_backend(&self, backend_id: &str) -> Result<usize> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| crate::error::Error::Cache("Cache lock poisoned".to_string()))?;
        let removed = conn.execute(
            "DELETE FROM translation_cache WHERE backend_id = ?1",
            params![backend_id],
        )?;
        Ok(removed)
    }

    /// Clear every entry in the cache.
    pub fn clear(&self) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| crate::error::Error::Cache("Cache lock poisoned".to_string()))?;
        conn.execute("DELETE FROM translation_cache", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_and_miss_work() {
        let cache = Cache::open_in_memory(10).unwrap();
        let cfg = Config::default();
        let key = CacheKey::new("こんにちは", "online:https://example.org", &cfg);
        assert!(cache.get(&key).unwrap().is_none());

        let val = CacheValue::new("Hello", "ja", "en", "online:https://example.org");
        cache.set(&key, &val).unwrap();

        let hit = cache.get(&key).unwrap().unwrap();
        assert_eq!(hit.translated, "Hello");
        assert_eq!(hit.backend_id, "online:https://example.org");
    }

    #[test]
    fn isolates_languages_and_backends() {
        let cache = Cache::open_in_memory(10).unwrap();
        let cfg_en = Config {
            source_language: "ja".to_string(),
            target_language: "en".to_string(),
            ..Config::default()
        };
        let cfg_id = Config {
            source_language: "ja".to_string(),
            target_language: "id".to_string(),
            ..Config::default()
        };
        let k_en = CacheKey::new("おはよう", "backend-a", &cfg_en);
        let k_id = CacheKey::new("おはよう", "backend-a", &cfg_id);
        let k_b = CacheKey::new("おはよう", "backend-b", &cfg_en);

        cache
            .set(
                &k_en,
                &CacheValue::new("Good morning", "ja", "en", "backend-a"),
            )
            .unwrap();
        assert!(cache.get(&k_id).unwrap().is_none());
        assert!(cache.get(&k_b).unwrap().is_none());

        cache.invalidate_backend("backend-a").unwrap();
        assert!(cache.get(&k_en).unwrap().is_none());
    }

    #[test]
    fn enforces_max_size_with_lru_pruning() {
        let cache = Cache::open_in_memory(2).unwrap();
        let cfg = Config::default();
        for i in 0..4 {
            let k = CacheKey::new(&format!("line-{i}"), "b", &cfg);
            let mut v = CacheValue::new(&format!("tx-{i}"), "ja", "en", "b");
            v.timestamp = 100 + i as u64;
            cache.set(&k, &v).unwrap();
        }
        assert_eq!(cache.len().unwrap(), 2);
        assert!(cache
            .get(&CacheKey::new("line-0", "b", &cfg))
            .unwrap()
            .is_none());
        assert!(cache
            .get(&CacheKey::new("line-3", "b", &cfg))
            .unwrap()
            .is_some());
    }

    #[test]
    fn clear_empties_cache() {
        let cache = Cache::open_in_memory(10).unwrap();
        let cfg = Config::default();
        let k = CacheKey::new("ありがとう", "b", &cfg);
        cache
            .set(&k, &CacheValue::new("Thank you", "ja", "en", "b"))
            .unwrap();
        assert_eq!(cache.len().unwrap(), 1);
        cache.clear().unwrap();
        assert!(cache.is_empty().unwrap());
    }
}
