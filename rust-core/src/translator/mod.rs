//! Translation abstraction, routing, fallback, and caching orchestration.

pub mod offline;
pub mod online_free;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::config::{BackendMode, Config};
use crate::error::{Error, Result};
use crate::pipeline::cache::{Cache, CacheKey, CacheValue};

pub use offline::{ModelMetadata, OfflineTranslator};
pub use online_free::{FreeOnlineTranslator, LibreTranslateConfig};

/// Structured output from any translation backend or cache lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationResult {
    pub translated: String,
    pub source_language: String,
    pub target_language: String,
    pub backend_id: String,
    pub from_cache: bool,
}

impl TranslationResult {
    pub fn new(
        translated: String,
        source: &str,
        target: &str,
        backend_id: &str,
        from_cache: bool,
    ) -> Self {
        Self {
            translated,
            source_language: source.to_string(),
            target_language: target.to_string(),
            backend_id: backend_id.to_string(),
            from_cache,
        }
    }
}

/// Common interface implemented by offline and legitimate free online translators.
pub trait Translator: Send + Sync + 'static {
    fn backend_id(&self) -> &str;
    fn supports_language(&self, source: &str, target: &str) -> bool;
    fn translate(&self, text: &str, config: &Config) -> Result<TranslationResult>;
}

/// Routes translation requests across cache, offline, and free online backends.
pub struct TranslationRouter {
    offline: Option<Arc<dyn Translator>>,
    online: Option<Arc<dyn Translator>>,
    cache: Option<Arc<Cache>>,
    cancel_flag: Arc<AtomicBool>,
}

impl std::fmt::Debug for TranslationRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranslationRouter")
            .field("has_offline", &self.offline.is_some())
            .field("has_online", &self.online.is_some())
            .field("has_cache", &self.cache.is_some())
            .finish()
    }
}

impl TranslationRouter {
    pub fn new(
        offline: Option<Arc<dyn Translator>>,
        online: Option<Arc<dyn Translator>>,
        cache: Option<Arc<Cache>>,
        cancel_flag: Arc<AtomicBool>,
    ) -> Self {
        Self {
            offline,
            online,
            cache,
            cancel_flag,
        }
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    pub fn reset_cancel(&self) {
        self.cancel_flag.store(false, Ordering::Relaxed);
    }

    fn candidate_order(&self, config: &Config) -> Vec<&Arc<dyn Translator>> {
        let mut list = Vec::new();
        match config.backend_mode {
            BackendMode::OfflineOnly => {
                if let Some(t) = &self.offline {
                    list.push(t);
                }
            }
            BackendMode::OnlineOnly => {
                if let Some(t) = &self.online {
                    list.push(t);
                }
            }
            BackendMode::OfflineFirst => {
                if let Some(t) = &self.offline {
                    list.push(t);
                }
                if config.allow_fallback {
                    if let Some(t) = &self.online {
                        list.push(t);
                    }
                }
            }
            BackendMode::OnlineFirst => {
                if let Some(t) = &self.online {
                    list.push(t);
                }
                if config.allow_fallback {
                    if let Some(t) = &self.offline {
                        list.push(t);
                    }
                }
            }
        }
        list
    }

    /// Translate `text` honoring backend mode, fallback policy, cancellation, and SQLite cache.
    pub fn translate(&self, text: &str, config: &Config) -> Result<TranslationResult> {
        if self.cancel_flag.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }

        let candidates = self.candidate_order(config);
        if candidates.is_empty() {
            return Err(Error::Translation(
                "No translation backend is configured for the selected mode.".to_string(),
            ));
        }

        // First pass: check cache for any candidate backend matching current config.
        if let Some(cache) = &self.cache {
            for backend in &candidates {
                let key = CacheKey::new(text, backend.backend_id(), config);
                if let Ok(Some(hit)) = cache.get(&key) {
                    return Ok(TranslationResult::new(
                        hit.translated,
                        &hit.source_language,
                        &hit.target_language,
                        &hit.backend_id,
                        true,
                    ));
                }
            }
        }

        // Second pass: invoke backends in priority order.
        let mut errors = Vec::new();
        for backend in &candidates {
            if self.cancel_flag.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            if !backend.supports_language(&config.source_language, &config.target_language) {
                errors.push(format!(
                    "{}: unsupported {} -> {}",
                    backend.backend_id(),
                    config.source_language,
                    config.target_language
                ));
                continue;
            }
            match backend.translate(text, config) {
                Ok(result) => {
                    if let Some(cache) = &self.cache {
                        let key = CacheKey::new(text, &result.backend_id, config);
                        let value = CacheValue::new(
                            &result.translated,
                            &result.source_language,
                            &result.target_language,
                            &result.backend_id,
                        );
                        let _ = cache.set(&key, &value);
                    }
                    return Ok(result);
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(err) => {
                    errors.push(format!("{}: {err}", backend.backend_id()));
                }
            }
        }

        Err(Error::Translation(format!(
            "All eligible translation backends failed: {}",
            errors.join(" | ")
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBackend {
        id: &'static str,
        should_fail: bool,
        reply: &'static str,
    }

    impl Translator for TestBackend {
        fn backend_id(&self) -> &str {
            self.id
        }
        fn supports_language(&self, source: &str, target: &str) -> bool {
            source == "ja" && target == "en"
        }
        fn translate(&self, _text: &str, config: &Config) -> Result<TranslationResult> {
            if self.should_fail {
                Err(Error::Translation("simulated failure".to_string()))
            } else {
                Ok(TranslationResult::new(
                    self.reply.to_string(),
                    &config.source_language,
                    &config.target_language,
                    self.id,
                    false,
                ))
            }
        }
    }

    #[test]
    fn offline_first_falls_back_to_online_and_caches() {
        let offline: Arc<dyn Translator> = Arc::new(TestBackend {
            id: "offline:test",
            should_fail: true,
            reply: "",
        });
        let online: Arc<dyn Translator> = Arc::new(TestBackend {
            id: "online:test",
            should_fail: false,
            reply: "Good morning",
        });
        let cache = Arc::new(Cache::open_in_memory(10).unwrap());
        let router = TranslationRouter::new(
            Some(offline),
            Some(online),
            Some(cache),
            Arc::new(AtomicBool::new(false)),
        );
        let cfg = Config {
            backend_mode: BackendMode::OfflineFirst,
            allow_fallback: true,
            ..Config::default()
        };

        let first = router.translate("おはよう", &cfg).unwrap();
        assert_eq!(first.translated, "Good morning");
        assert_eq!(first.backend_id, "online:test");
        assert!(!first.from_cache);

        let second = router.translate("おはよう", &cfg).unwrap();
        assert!(second.from_cache);
        assert_eq!(second.translated, "Good morning");
    }

    #[test]
    fn offline_only_does_not_silently_switch_backend() {
        let offline: Arc<dyn Translator> = Arc::new(TestBackend {
            id: "offline:test",
            should_fail: true,
            reply: "",
        });
        let online: Arc<dyn Translator> = Arc::new(TestBackend {
            id: "online:test",
            should_fail: false,
            reply: "Should not be used",
        });
        let router = TranslationRouter::new(
            Some(offline),
            Some(online),
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let cfg = Config {
            backend_mode: BackendMode::OfflineOnly,
            allow_fallback: true,
            ..Config::default()
        };
        assert!(router.translate("おはよう", &cfg).is_err());
    }

    #[test]
    fn cancellation_stops_request() {
        let flag = Arc::new(AtomicBool::new(true));
        let online: Arc<dyn Translator> = Arc::new(TestBackend {
            id: "online:test",
            should_fail: false,
            reply: "Hello",
        });
        let router = TranslationRouter::new(None, Some(online), None, flag);
        let err = router
            .translate("おはよう", &Config::default())
            .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
    }
}
