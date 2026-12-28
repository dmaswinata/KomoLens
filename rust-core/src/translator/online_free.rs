//! Configurable free/open LibreTranslate-compatible HTTP translation backend.
//!
//! No public server URL or API key is hardcoded as guaranteed infrastructure.
//! Users configure their own LibreTranslate-compatible server (self-hosted or
//! legitimate free instance). HTTPS is enforced unless `allow_insecure_http=true`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::translator::{TranslationResult, Translator};

/// Connection and retry settings for a LibreTranslate-compatible endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibreTranslateConfig {
    pub base_url: String,
    pub allow_insecure_http: bool,
    pub api_key: Option<String>,
    pub connect_timeout_secs: u64,
    pub read_timeout_secs: u64,
    pub max_retries: u32,
}

impl LibreTranslateConfig {
    pub fn normalized_endpoint(&self) -> String {
        let base = self.base_url.trim().trim_end_matches('/');
        if base.ends_with("/translate") {
            base.to_string()
        } else {
            format!("{base}/translate")
        }
    }

    pub fn validate(&self) -> Result<()> {
        let trimmed = self.base_url.trim();
        if trimmed.is_empty() {
            return Err(Error::Config(
                "Online translation endpoint URL is empty".to_string(),
            ));
        }
        let is_https = trimmed.starts_with("https://");
        let is_http = trimmed.starts_with("http://");
        if !is_https && !is_http {
            return Err(Error::Config(
                "Endpoint URL must begin with https:// or http://".to_string(),
            ));
        }
        if is_http && !self.allow_insecure_http {
            return Err(Error::Config(
                "Insecure HTTP endpoint rejected; enable allow_insecure_http only for trusted LAN servers"
                    .to_string(),
            ));
        }
        Ok(())
    }
}

/// LibreTranslate `/translate` JSON request payload.
#[derive(Debug, Serialize)]
struct LibreTranslateRequest<'a> {
    q: &'a str,
    source: &'a str,
    target: &'a str,
    format: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<&'a str>,
}

/// LibreTranslate `/translate` JSON response payload.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibreTranslateResponse {
    translated_text: String,
}

/// Map KomoLens BCP-47 language codes to LibreTranslate language codes.
pub fn map_language_code(code: &str) -> &str {
    match code {
        "zh-Hans" => "zh",
        "zh-Hant" => "zt",
        other => other,
    }
}

/// Free/open LibreTranslate-compatible HTTP translator.
#[derive(Debug)]
pub struct FreeOnlineTranslator {
    cfg: LibreTranslateConfig,
    client: Client,
    backend_id: String,
    cancel_flag: Arc<AtomicBool>,
}

impl FreeOnlineTranslator {
    pub fn new(cfg: LibreTranslateConfig, cancel_flag: Arc<AtomicBool>) -> Result<Self> {
        cfg.validate()?;
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(cfg.connect_timeout_secs.max(1)))
            .timeout(Duration::from_secs(cfg.read_timeout_secs.max(1)))
            .user_agent("KomoLens/0.1 (https://github.com/dmaswinata/KomoLens)")
            .build()
            .map_err(|e| Error::Translation(format!("Failed to build HTTP client: {e}")))?;

        let backend_id = format!(
            "libretranslate:{}",
            cfg.base_url.trim().trim_end_matches('/')
        );
        Ok(Self {
            cfg,
            client,
            backend_id,
            cancel_flag,
        })
    }

    pub fn parse_response_json(body: &str) -> Result<String> {
        let parsed: LibreTranslateResponse = serde_json::from_str(body)
            .map_err(|e| Error::Translation(format!("Malformed translation JSON response: {e}")))?;
        if parsed.translated_text.trim().is_empty() {
            return Err(Error::Translation(
                "Translation server returned an empty translatedText field".to_string(),
            ));
        }
        Ok(parsed.translated_text)
    }

    fn execute_once(&self, text: &str, source: &str, target: &str) -> Result<String> {
        if self.cancel_flag.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let payload = LibreTranslateRequest {
            q: text,
            source: map_language_code(source),
            target: map_language_code(target),
            format: "text",
            api_key: self.cfg.api_key.as_deref().filter(|k| !k.is_empty()),
        };

        let url = self.cfg.normalized_endpoint();
        let response = self.client.post(&url).json(&payload).send().map_err(|e| {
            if e.is_timeout() {
                Error::Translation(format!("Request timed out: {e}"))
            } else {
                Error::Translation(format!("Network request failed: {e}"))
            }
        })?;

        let status = response.status();
        let body = response
            .text()
            .map_err(|e| Error::Translation(format!("Failed to read HTTP body: {e}")))?;

        if !status.is_success() {
            let snippet: String = body.chars().take(200).collect();
            return Err(Error::Translation(format!(
                "Translation server returned HTTP {status}: {snippet}"
            )));
        }

        Self::parse_response_json(&body)
    }
}

impl Translator for FreeOnlineTranslator {
    fn backend_id(&self) -> &str {
        &self.backend_id
    }

    fn supports_language(&self, source: &str, target: &str) -> bool {
        !source.trim().is_empty()
            && !target.trim().is_empty()
            && !source.eq_ignore_ascii_case(target)
    }

    fn translate(&self, text: &str, config: &Config) -> Result<TranslationResult> {
        if !self.supports_language(&config.source_language, &config.target_language) {
            return Err(Error::Translation(format!(
                "Unsupported language pair: {} -> {}",
                config.source_language, config.target_language
            )));
        }

        let attempts = self.cfg.max_retries.saturating_add(1);
        let mut last_err = None;
        for attempt in 0..attempts {
            if self.cancel_flag.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            match self.execute_once(text, &config.source_language, &config.target_language) {
                Ok(translated) => {
                    return Ok(TranslationResult::new(
                        translated,
                        &config.source_language,
                        &config.target_language,
                        &self.backend_id,
                        false,
                    ));
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(err) => {
                    last_err = Some(err);
                    if attempt + 1 < attempts {
                        let backoff_ms = 250u64.saturating_mul(1u64 << attempt.min(5));
                        let step = 50u64;
                        let mut elapsed = 0u64;
                        while elapsed < backoff_ms {
                            if self.cancel_flag.load(Ordering::Relaxed) {
                                return Err(Error::Cancelled);
                            }
                            let sleep_for = step.min(backoff_ms - elapsed);
                            thread::sleep(Duration::from_millis(sleep_for));
                            elapsed += sleep_for;
                        }
                    }
                }
            }
        }

        Err(last_err.unwrap_or_else(|| Error::Translation("Translation failed".to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_cjk_codes_for_libretranslate() {
        assert_eq!(map_language_code("zh-Hans"), "zh");
        assert_eq!(map_language_code("zh-Hant"), "zt");
        assert_eq!(map_language_code("ja"), "ja");
    }

    #[test]
    fn validates_endpoint_scheme() {
        let http_cfg = LibreTranslateConfig {
            base_url: "http://localhost:5000".to_string(),
            allow_insecure_http: false,
            api_key: None,
            connect_timeout_secs: 5,
            read_timeout_secs: 10,
            max_retries: 1,
        };
        assert!(http_cfg.validate().is_err());

        let allowed = LibreTranslateConfig {
            allow_insecure_http: true,
            ..http_cfg
        };
        assert!(allowed.validate().is_ok());
        assert_eq!(
            allowed.normalized_endpoint(),
            "http://localhost:5000/translate"
        );
    }

    #[test]
    fn parses_valid_and_rejects_malformed_json() {
        let ok = FreeOnlineTranslator::parse_response_json(r#"{"translatedText":"Hello world"}"#)
            .unwrap();
        assert_eq!(ok, "Hello world");
        assert!(FreeOnlineTranslator::parse_response_json(r#"{"translatedText":""}"#).is_err());
        assert!(FreeOnlineTranslator::parse_response_json(r#"{"wrong":"field"}"#).is_err());
        assert!(FreeOnlineTranslator::parse_response_json("not json").is_err());
    }
}
