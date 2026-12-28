//! Offline translation model management and honest inference interface.
//!
//! IMPORTANT: KomoLens does NOT fabricate offline translations. Actual neural
//! translation requires a compatible ONNX Runtime + SentencePiece/Marian/NLLB
//! tokenizer bundle compiled into the binary and a verified downloaded model.
//! This module implements real manifest validation, SHA-256 checksum verification,
//! and strict language-pair gating, while explicitly returning `Error::ModelUnavailable`
//! until a real inference runtime is attached.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::{hex_encode, Config};
use crate::error::{Error, Result};
use crate::translator::{TranslationResult, Translator};

/// Metadata describing an offline translation model pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelMetadata {
    pub model_id: String,
    pub version: String,
    pub source_language: String,
    pub target_language: String,
    pub format: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub model_file: String,
    pub tokenizer_file: String,
    pub license: String,
}

impl ModelMetadata {
    /// Validate required metadata fields before attempting verification or loading.
    pub fn validate(&self) -> Result<()> {
        if self.model_id.trim().is_empty() {
            return Err(Error::ModelLoad("model_id is required".to_string()));
        }
        if self.source_language.trim().is_empty() || self.target_language.trim().is_empty() {
            return Err(Error::ModelLoad(
                "source_language and target_language are required".to_string(),
            ));
        }
        if self.sha256.len() != 64 || !self.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::ModelLoad(
                "sha256 must be a 64-character hex digest".to_string(),
            ));
        }
        if self.model_file.trim().is_empty() || self.tokenizer_file.trim().is_empty() {
            return Err(Error::ModelLoad(
                "Both model_file and tokenizer_file must be specified".to_string(),
            ));
        }
        Ok(())
    }
}

/// Compute SHA-256 hex digest of a file on disk without loading it entirely into RAM.
pub fn compute_file_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

/// Verify that a model file exists and matches its expected SHA-256 checksum.
pub fn verify_model_integrity(path: &Path, expected_sha256: &str) -> Result<()> {
    let actual = compute_file_sha256(path)?;
    if !actual.eq_ignore_ascii_case(expected_sha256.trim()) {
        return Err(Error::ModelLoad(format!(
            "SHA-256 mismatch for {}: expected {}, got {}",
            path.display(),
            expected_sha256,
            actual
        )));
    }
    Ok(())
}

/// Offline translator backed by verified local model packs.
///
/// Currently reports `Error::ModelUnavailable` on inference because no ONNX Runtime
/// native execution engine is bundled in this build.
#[derive(Debug, Clone)]
pub struct OfflineTranslator {
    backend_id: String,
    model_dir: Option<PathBuf>,
    metadata: Option<ModelMetadata>,
    verified: bool,
    runtime_available: bool,
}

impl Default for OfflineTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl OfflineTranslator {
    pub fn new() -> Self {
        Self {
            backend_id: "offline:unloaded".to_string(),
            model_dir: None,
            metadata: None,
            verified: false,
            runtime_available: false,
        }
    }

    /// Inspect and verify a model pack directory containing `manifest.json`.
    pub fn load_verified_pack(&mut self, dir: &Path) -> Result<()> {
        let manifest_path = dir.join("manifest.json");
        let manifest_str = std::fs::read_to_string(&manifest_path).map_err(|e| {
            Error::ModelLoad(format!(
                "Failed to read model manifest {}: {e}",
                manifest_path.display()
            ))
        })?;
        let meta: ModelMetadata = serde_json::from_str(&manifest_str)
            .map_err(|e| Error::ModelLoad(format!("Invalid model manifest JSON: {e}")))?;
        meta.validate()?;

        let model_path = dir.join(&meta.model_file);
        let tokenizer_path = dir.join(&meta.tokenizer_file);
        if !model_path.exists() {
            return Err(Error::ModelLoad(format!(
                "Model file missing: {}",
                model_path.display()
            )));
        }
        if !tokenizer_path.exists() {
            return Err(Error::ModelLoad(format!(
                "Tokenizer file missing: {}",
                tokenizer_path.display()
            )));
        }
        verify_model_integrity(&model_path, &meta.sha256)?;

        self.backend_id = format!("offline:{}:{}", meta.model_id, meta.version);
        self.model_dir = Some(dir.to_path_buf());
        self.metadata = Some(meta);
        self.verified = true;
        // Runtime execution requires linking ONNX Runtime + tokenizer crate.
        self.runtime_available = false;
        Ok(())
    }

    pub fn is_verified(&self) -> bool {
        self.verified
    }

    pub fn is_runtime_available(&self) -> bool {
        self.runtime_available
    }

    pub fn metadata(&self) -> Option<&ModelMetadata> {
        self.metadata.as_ref()
    }
}

impl Translator for OfflineTranslator {
    fn backend_id(&self) -> &str {
        &self.backend_id
    }

    fn supports_language(&self, source: &str, target: &str) -> bool {
        if let Some(meta) = &self.metadata {
            self.verified
                && meta.source_language.eq_ignore_ascii_case(source)
                && meta.target_language.eq_ignore_ascii_case(target)
        } else {
            false
        }
    }

    fn translate(&self, _text: &str, config: &Config) -> Result<TranslationResult> {
        let Some(meta) = &self.metadata else {
            return Err(Error::ModelUnavailable(
                "No verified offline translation model pack is loaded.".to_string(),
            ));
        };
        if !self.supports_language(&config.source_language, &config.target_language) {
            return Err(Error::ModelUnavailable(format!(
                "Loaded model '{}' only supports {} -> {}, not {} -> {}.",
                meta.model_id,
                meta.source_language,
                meta.target_language,
                config.source_language,
                config.target_language
            )));
        }
        if !self.runtime_available {
            return Err(Error::ModelUnavailable(
                "Model pack integrity is verified, but the ONNX Runtime inference engine is not bundled in this build."
                    .to_string(),
            ));
        }
        Err(Error::ModelUnavailable(
            "Offline inference runtime unavailable.".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_unavailable_when_no_model_loaded() {
        let tr = OfflineTranslator::new();
        let cfg = Config::default();
        assert!(!tr.supports_language("ja", "en"));
        let err = tr.translate("こんにちは", &cfg).unwrap_err();
        assert!(matches!(err, Error::ModelUnavailable(_)));
    }

    #[test]
    fn validates_checksum_and_manifest() {
        let temp = std::env::temp_dir().join(format!("komolens_model_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();

        let model_bytes = b"dummy-onnx-bytes-for-hash-verification";
        std::fs::write(temp.join("model.onnx"), model_bytes).unwrap();
        std::fs::write(temp.join("tokenizer.json"), b"{}").unwrap();
        let digest = compute_file_sha256(&temp.join("model.onnx")).unwrap();

        let manifest = ModelMetadata {
            model_id: "opus-mt-ja-en".to_string(),
            version: "1.0.0".to_string(),
            source_language: "ja".to_string(),
            target_language: "en".to_string(),
            format: "onnx".to_string(),
            sha256: digest,
            size_bytes: model_bytes.len() as u64,
            model_file: "model.onnx".to_string(),
            tokenizer_file: "tokenizer.json".to_string(),
            license: "Apache-2.0".to_string(),
        };
        std::fs::write(
            temp.join("manifest.json"),
            serde_json::to_string(&manifest).unwrap(),
        )
        .unwrap();

        let mut tr = OfflineTranslator::new();
        assert!(tr.load_verified_pack(&temp).is_ok());
        assert!(tr.is_verified());
        assert!(tr.supports_language("ja", "en"));
        assert!(!tr.supports_language("zh-Hans", "en"));
        // Still honestly unavailable until ONNX Runtime is linked.
        assert!(matches!(
            tr.translate("こんにちは", &Config::default()),
            Err(Error::ModelUnavailable(_))
        ));

        // Corrupt file should fail verification
        std::fs::write(temp.join("model.onnx"), b"tampered").unwrap();
        let mut bad = OfflineTranslator::new();
        assert!(matches!(
            bad.load_verified_pack(&temp),
            Err(Error::ModelLoad(_))
        ));

        let _ = std::fs::remove_dir_all(&temp);
    }
}
