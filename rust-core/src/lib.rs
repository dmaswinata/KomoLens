//! KomoLens Rust core library and JNI interface.
//!
//! Owns text normalization, typewriter-aware deduplication, placeholder protection,
//! persistent SQLite caching, OCR image preprocessing, and translation routing.

pub mod config;
pub mod error;
pub mod ocr;
pub mod pipeline;
pub mod translator;

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jint, jlong, jstring};
use jni::JNIEnv;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::ocr::{preprocess_rgba, PreprocessOptions};
use crate::pipeline::{
    normalize_text, protect_placeholders, restore_placeholders, Cache, Deduplicator,
};
use crate::translator::{
    FreeOnlineTranslator, LibreTranslateConfig, OfflineTranslator, TranslationRouter, Translator,
};

/// Structured JSON envelope returned across the JNI boundary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreResponse {
    pub ok: bool,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalized_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translated_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend_id: Option<String>,
    pub from_cache: bool,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub missing_placeholders: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dedup_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inverted: Option<bool>,
}

impl CoreResponse {
    fn ok_status(status: &str) -> Self {
        Self {
            ok: true,
            status: status.to_string(),
            normalized_text: None,
            translated_text: None,
            backend_id: None,
            from_cache: false,
            missing_placeholders: Vec::new(),
            dedup_state: None,
            error: None,
            width: None,
            height: None,
            inverted: None,
        }
    }

    fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            status: "error".to_string(),
            normalized_text: None,
            translated_text: None,
            backend_id: None,
            from_cache: false,
            missing_placeholders: Vec::new(),
            dedup_state: None,
            error: Some(message.into()),
            width: None,
            height: None,
            inverted: None,
        }
    }

    fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            r#"{"ok":false,"status":"error","error":"serialization_failed"}"#.to_string()
        })
    }
}

/// Thread-safe runtime state held while KomoLens core is initialized.
pub struct KomoCore {
    config: Config,
    deduplicator: Deduplicator,
    cache: Arc<Cache>,
    router: TranslationRouter,
    cancel_flag: Arc<AtomicBool>,
}

impl KomoCore {
    pub fn new(config: Config) -> Result<Self> {
        config.validate()?;
        let cache = match &config.cache_db_path {
            Some(path) if !path.trim().is_empty() => {
                Arc::new(Cache::open(Path::new(path), config.cache_size)?)
            }
            _ => Arc::new(Cache::open_in_memory(config.cache_size)?),
        };
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let router = Self::build_router(&config, Arc::clone(&cache), Arc::clone(&cancel_flag));
        let deduplicator = Deduplicator::new(config.dedup_threshold, config.debounce_ms, 24);
        Ok(Self {
            config,
            deduplicator,
            cache,
            router,
            cancel_flag,
        })
    }

    fn build_router(
        config: &Config,
        cache: Arc<Cache>,
        cancel_flag: Arc<AtomicBool>,
    ) -> TranslationRouter {
        let mut offline = OfflineTranslator::new();
        if let Some(dir) = &config.model_dir {
            if !dir.trim().is_empty() {
                let _ = offline.load_verified_pack(Path::new(dir));
            }
        }
        let offline_arc: Option<Arc<dyn Translator>> = Some(Arc::new(offline));

        let online_arc: Option<Arc<dyn Translator>> = config
            .online_endpoint_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|url| {
                let lt_cfg = LibreTranslateConfig {
                    base_url: url.to_string(),
                    allow_insecure_http: config.allow_insecure_http,
                    api_key: config.online_api_key.clone(),
                    connect_timeout_secs: config.connect_timeout_secs,
                    read_timeout_secs: config.read_timeout_secs,
                    max_retries: config.max_retries,
                };
                FreeOnlineTranslator::new(lt_cfg, Arc::clone(&cancel_flag))
                    .ok()
                    .map(|t| Arc::new(t) as Arc<dyn Translator>)
            });

        TranslationRouter::new(offline_arc, online_arc, Some(cache), cancel_flag)
    }

    pub fn update_config(&mut self, config: Config) -> Result<()> {
        config.validate()?;
        if config.cache_db_path != self.config.cache_db_path {
            self.cache = match &config.cache_db_path {
                Some(path) if !path.trim().is_empty() => {
                    Arc::new(Cache::open(Path::new(path), config.cache_size)?)
                }
                _ => Arc::new(Cache::open_in_memory(config.cache_size)?),
            };
        }
        self.deduplicator
            .update_settings(config.dedup_threshold, config.debounce_ms);
        self.router = Self::build_router(
            &config,
            Arc::clone(&self.cache),
            Arc::clone(&self.cancel_flag),
        );
        self.config = config;
        Ok(())
    }

    pub fn clear_cache(&self) -> Result<()> {
        self.cache.clear()?;
        Ok(())
    }

    pub fn reset_session(&mut self) {
        self.deduplicator.reset();
        self.router.reset_cancel();
    }

    /// Process a single dialogue text event through normalize -> dedupe -> placeholder -> translate.
    pub fn process_text(&mut self, raw_text: &str, timestamp_ms: u64) -> CoreResponse {
        let normalized = normalize_text(raw_text, &self.config);
        if normalized.is_empty() {
            let mut r = CoreResponse::ok_status("skipped_unchanged");
            r.dedup_state = Some("unchanged".to_string());
            return r;
        }

        let dedup_state = self.deduplicator.observe(&normalized, timestamp_ms);
        if !dedup_state.should_translate() {
            let mut r = CoreResponse::ok_status(match dedup_state {
                pipeline::DedupState::TypewriterIncomplete => "skipped_typewriter",
                _ => "skipped_unchanged",
            });
            r.normalized_text = Some(normalized);
            r.dedup_state = Some(dedup_state.as_str().to_string());
            return r;
        }

        let (payload_text, protected) = if self.config.placeholder_protection {
            let p = protect_placeholders(&normalized);
            (p.text.clone(), Some(p))
        } else {
            (normalized.clone(), None)
        };

        self.router.reset_cancel();
        match self.router.translate(&payload_text, &self.config) {
            Ok(tx) => {
                let (final_text, missing) = if let Some(p) = &protected {
                    restore_placeholders(&tx.translated, p)
                } else {
                    (tx.translated, Vec::new())
                };
                CoreResponse {
                    ok: true,
                    status: "translated".to_string(),
                    normalized_text: Some(normalized),
                    translated_text: Some(final_text),
                    backend_id: Some(tx.backend_id),
                    from_cache: tx.from_cache,
                    missing_placeholders: missing,
                    dedup_state: Some(dedup_state.as_str().to_string()),
                    error: None,
                    width: None,
                    height: None,
                    inverted: None,
                }
            }
            Err(err) => {
                let mut r = CoreResponse::err(err.to_string());
                r.normalized_text = Some(normalized);
                r.dedup_state = Some(dedup_state.as_str().to_string());
                r
            }
        }
    }

    /// Validate and preprocess an RGBA frame for downstream on-device OCR.
    pub fn process_frame(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<ocr::PreprocessedImage> {
        if !self.config.ocr_enabled {
            return Err(Error::Config("OCR processing is disabled".to_string()));
        }
        preprocess_rgba(rgba, width, height, &PreprocessOptions::default())
    }
}

static CORE_STATE: Lazy<Mutex<Option<KomoCore>>> = Lazy::new(|| Mutex::new(None));

fn jstring_to_rust(env: &mut JNIEnv, input: &JString) -> Result<String> {
    if input.is_null() {
        return Err(Error::Config("Null JNI string argument".to_string()));
    }
    Ok(env.get_string(input)?.into())
}

fn rust_to_jstring(env: &mut JNIEnv, value: &str) -> jstring {
    match env.new_string(value) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Initialize the KomoLens Rust core with a JSON `Config` payload.
#[no_mangle]
pub extern "system" fn Java_com_dmaswinata_komolens_bridge_KomoCoreBridge_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    config_json: JString,
) -> jstring {
    let result = (|| -> Result<CoreResponse> {
        let json = jstring_to_rust(&mut env, &config_json)?;
        let config: Config = if json.trim().is_empty() {
            Config::default()
        } else {
            serde_json::from_str(&json)?
        };
        let core = KomoCore::new(config)?;
        let mut guard = CORE_STATE
            .lock()
            .map_err(|_| Error::Config("Core state lock poisoned".to_string()))?;
        *guard = Some(core);
        Ok(CoreResponse::ok_status("initialized"))
    })();

    let resp = result.unwrap_or_else(|e| CoreResponse::err(e.to_string()));
    rust_to_jstring(&mut env, &resp.to_json())
}

/// Validate and preprocess an RGBA frame buffer, returning metadata JSON.
#[no_mangle]
pub extern "system" fn Java_com_dmaswinata_komolens_bridge_KomoCoreBridge_nativeProcessFrame(
    mut env: JNIEnv,
    _class: JClass,
    rgba_bytes: JByteArray,
    width: jint,
    height: jint,
) -> jstring {
    let result = (|| -> Result<CoreResponse> {
        if width <= 0 || height <= 0 {
            return Err(Error::Image(format!(
                "Invalid frame dimensions: {width}x{height}"
            )));
        }
        if rgba_bytes.is_null() {
            return Err(Error::Image("Null RGBA byte array".to_string()));
        }
        let rgba: Vec<u8> = env.convert_byte_array(&rgba_bytes)?;
        let guard = CORE_STATE
            .lock()
            .map_err(|_| Error::Config("Core state lock poisoned".to_string()))?;
        let core = guard
            .as_ref()
            .ok_or_else(|| Error::Config("KomoLens core not initialized".to_string()))?;
        let preprocessed = core.process_frame(&rgba, width as u32, height as u32)?;
        let mut resp = CoreResponse::ok_status("preprocessed");
        resp.width = Some(preprocessed.width);
        resp.height = Some(preprocessed.height);
        resp.inverted = Some(preprocessed.inverted);
        Ok(resp)
    })();

    let resp = result.unwrap_or_else(|e| CoreResponse::err(e.to_string()));
    rust_to_jstring(&mut env, &resp.to_json())
}

/// Process dialogue text through normalization, deduplication, placeholder protection, and translation.
#[no_mangle]
pub extern "system" fn Java_com_dmaswinata_komolens_bridge_KomoCoreBridge_nativeProcessText(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
    timestamp_ms: jlong,
) -> jstring {
    let result = (|| -> Result<CoreResponse> {
        let raw = jstring_to_rust(&mut env, &text)?;
        let ts = timestamp_ms.max(0) as u64;
        let mut guard = CORE_STATE
            .lock()
            .map_err(|_| Error::Config("Core state lock poisoned".to_string()))?;
        let core = guard
            .as_mut()
            .ok_or_else(|| Error::Config("KomoLens core not initialized".to_string()))?;
        Ok(core.process_text(&raw, ts))
    })();

    let resp = result.unwrap_or_else(|e| CoreResponse::err(e.to_string()));
    rust_to_jstring(&mut env, &resp.to_json())
}

/// Update runtime configuration using a JSON `Config` string.
#[no_mangle]
pub extern "system" fn Java_com_dmaswinata_komolens_bridge_KomoCoreBridge_nativeSetConfig(
    mut env: JNIEnv,
    _class: JClass,
    config_json: JString,
) -> jstring {
    let result = (|| -> Result<CoreResponse> {
        let json = jstring_to_rust(&mut env, &config_json)?;
        let config: Config = serde_json::from_str(&json)?;
        let mut guard = CORE_STATE
            .lock()
            .map_err(|_| Error::Config("Core state lock poisoned".to_string()))?;
        let core = guard
            .as_mut()
            .ok_or_else(|| Error::Config("KomoLens core not initialized".to_string()))?;
        core.update_config(config)?;
        Ok(CoreResponse::ok_status("ok"))
    })();

    let resp = result.unwrap_or_else(|e| CoreResponse::err(e.to_string()));
    rust_to_jstring(&mut env, &resp.to_json())
}

/// Clear all entries from the persistent SQLite translation cache.
#[no_mangle]
pub extern "system" fn Java_com_dmaswinata_komolens_bridge_KomoCoreBridge_nativeClearCache(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let result = (|| -> Result<CoreResponse> {
        let guard = CORE_STATE
            .lock()
            .map_err(|_| Error::Config("Core state lock poisoned".to_string()))?;
        let core = guard
            .as_ref()
            .ok_or_else(|| Error::Config("KomoLens core not initialized".to_string()))?;
        core.clear_cache()?;
        Ok(CoreResponse::ok_status("cache_cleared"))
    })();

    let resp = result.unwrap_or_else(|e| CoreResponse::err(e.to_string()));
    rust_to_jstring(&mut env, &resp.to_json())
}

/// Deterministically shut down the Rust core and release resources.
#[no_mangle]
pub extern "system" fn Java_com_dmaswinata_komolens_bridge_KomoCoreBridge_nativeShutdown(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let result = (|| -> Result<CoreResponse> {
        let mut guard = CORE_STATE
            .lock()
            .map_err(|_| Error::Config("Core state lock poisoned".to_string()))?;
        if let Some(core) = guard.as_ref() {
            core.router.cancel();
        }
        *guard = None;
        Ok(CoreResponse::ok_status("shutdown"))
    })();

    let resp = result.unwrap_or_else(|e| CoreResponse::err(e.to_string()));
    rust_to_jstring(&mut env, &resp.to_json())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_handles_pipeline_and_reports_unconfigured_backends_honestly() {
        let mut core = KomoCore::new(Config::default()).unwrap();
        let resp = core.process_text("  こんにちは、{player} ！ ", 0);
        assert!(!resp.ok);
        assert_eq!(
            resp.normalized_text.as_deref(),
            Some("こんにちは、{player}！")
        );
        assert_eq!(resp.dedup_state.as_deref(), Some("new"));
        assert!(resp
            .error
            .unwrap_or_default()
            .contains("unsupported ja -> en"));

        // Duplicate frame should be suppressed without invoking backends.
        let dup = core.process_text("こんにちは、{player}！", 100);
        assert!(dup.ok);
        assert_eq!(dup.status, "skipped_unchanged");
    }

    #[test]
    fn core_preprocesses_valid_frame_and_rejects_bad_buffer() {
        let core = KomoCore::new(Config::default()).unwrap();
        let rgba = vec![240u8; 16 * 16 * 4];
        let out = core.process_frame(&rgba, 16, 16).unwrap();
        assert_eq!(out.width, 32); // 16 + 2 * 8 border
        assert_eq!(out.height, 32);
        assert!(core.process_frame(&[0u8; 3], 16, 16).is_err());
    }
}
