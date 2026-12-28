//! Configuration model for KomoLens core pipeline.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// Translation routing mode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendMode {
    /// Use only the offline model backend.
    OfflineOnly,
    /// Use only the configured free online backend.
    OnlineOnly,
    /// Prefer offline model, fall back to free online backend if configured.
    #[default]
    OfflineFirst,
    /// Prefer free online backend, fall back to offline model if available.
    OnlineFirst,
}

impl BackendMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            BackendMode::OfflineOnly => "offline_only",
            BackendMode::OnlineOnly => "online_only",
            BackendMode::OfflineFirst => "offline_first",
            BackendMode::OnlineFirst => "online_first",
        }
    }
}

/// Runtime configuration passed from Kotlin to Rust via JSON.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Source language code: "ja", "zh-Hans", or "zh-Hant".
    pub source_language: String,
    /// Target language code (e.g., "en", "id", "es").
    pub target_language: String,
    /// Routing mode for translation backends.
    pub backend_mode: BackendMode,
    /// Whether OCR preprocessing is enabled for frame input.
    pub ocr_enabled: bool,
    /// Edit-distance similarity threshold (0.0..=1.0) for duplicate suppression.
    pub dedup_threshold: f32,
    /// Debounce duration (ms) to wait for typewriter animations to stabilize.
    pub debounce_ms: u64,
    /// Whether to protect placeholders/control tags around translation.
    pub placeholder_protection: bool,
    /// Maximum number of entries retained in the SQLite cache.
    pub cache_size: usize,
    /// Optional path to the SQLite cache file (None uses in-memory cache).
    pub cache_db_path: Option<String>,
    /// User-configured LibreTranslate-compatible base URL. No public server is hardcoded.
    pub online_endpoint_url: Option<String>,
    /// Allow non-HTTPS online endpoints (e.g., local LAN self-hosted LibreTranslate).
    pub allow_insecure_http: bool,
    /// Optional API key for a user's self-hosted LibreTranslate instance (never hardcoded).
    pub online_api_key: Option<String>,
    /// Connection timeout in seconds for online requests.
    pub connect_timeout_secs: u64,
    /// Read/request timeout in seconds for online requests.
    pub read_timeout_secs: u64,
    /// Maximum retry attempts on transient network failures.
    pub max_retries: u32,
    /// Allow fallback to another backend when the preferred one fails.
    pub allow_fallback: bool,
    /// Optional directory where verified offline model packs are stored.
    pub model_dir: Option<String>,
    /// Optional vertical dialogue hint for Japanese text normalization.
    pub vertical_text: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            source_language: "ja".to_string(),
            target_language: "en".to_string(),
            backend_mode: BackendMode::OfflineFirst,
            ocr_enabled: true,
            dedup_threshold: 0.85,
            debounce_ms: 250,
            placeholder_protection: true,
            cache_size: 2000,
            cache_db_path: None,
            online_endpoint_url: None,
            allow_insecure_http: false,
            online_api_key: None,
            connect_timeout_secs: 10,
            read_timeout_secs: 20,
            max_retries: 2,
            allow_fallback: true,
            model_dir: None,
            vertical_text: false,
        }
    }
}

impl Config {
    /// Validate configuration invariants.
    pub fn validate(&self) -> Result<()> {
        if self.source_language.trim().is_empty() {
            return Err(Error::Config("source_language cannot be empty".to_string()));
        }
        if self.target_language.trim().is_empty() {
            return Err(Error::Config("target_language cannot be empty".to_string()));
        }
        if !(0.0..=1.0).contains(&self.dedup_threshold) || self.dedup_threshold.is_nan() {
            return Err(Error::Config(
                "dedup_threshold must be between 0.0 and 1.0".to_string(),
            ));
        }
        if self.cache_size == 0 {
            return Err(Error::Config(
                "cache_size must be greater than zero".to_string(),
            ));
        }
        if let Some(url) = &self.online_endpoint_url {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                let is_https = trimmed.starts_with("https://");
                let is_http = trimmed.starts_with("http://");
                if !is_https && !is_http {
                    return Err(Error::Config(
                        "online_endpoint_url must start with https:// or http://".to_string(),
                    ));
                }
                if is_http && !self.allow_insecure_http {
                    return Err(Error::Config(
                        "HTTP endpoint requires allow_insecure_http=true; HTTPS is preferred"
                            .to_string(),
                    ));
                }
            }
        }
        if self.connect_timeout_secs == 0 || self.read_timeout_secs == 0 {
            return Err(Error::Config(
                "Timeout values must be greater than zero".to_string(),
            ));
        }
        Ok(())
    }

    /// Compute a stable digest of translation-relevant settings for cache isolation.
    pub fn translation_fingerprint(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.source_language.as_bytes());
        hasher.update(b"|");
        hasher.update(self.target_language.as_bytes());
        hasher.update(b"|");
        hasher.update(self.backend_mode.as_str().as_bytes());
        hasher.update(b"|");
        hasher.update(if self.placeholder_protection {
            b"ph1"
        } else {
            b"ph0"
        });
        hasher.update(b"|");
        hasher.update(
            self.online_endpoint_url
                .as_deref()
                .unwrap_or("")
                .trim_end_matches('/')
                .as_bytes(),
        );
        hasher.update(b"|");
        hasher.update(self.model_dir.as_deref().unwrap_or("").as_bytes());
        let digest = hasher.finalize();
        hex_encode(&digest)
    }
}

/// Encode bytes as lowercase hex without adding an extra crate dependency.
pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = Config::default();
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_threshold() {
        let cfg = Config {
            dedup_threshold: 1.5,
            ..Config::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn rejects_http_unless_explicitly_allowed() {
        let mut cfg = Config {
            online_endpoint_url: Some("http://192.168.1.10:5000".to_string()),
            allow_insecure_http: false,
            ..Config::default()
        };
        assert!(cfg.validate().is_err());
        cfg.allow_insecure_http = true;
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn accepts_https_endpoint() {
        let cfg = Config {
            online_endpoint_url: Some("https://translate.example.org".to_string()),
            ..Config::default()
        };
        assert!(cfg.validate().is_ok());
    }
}
