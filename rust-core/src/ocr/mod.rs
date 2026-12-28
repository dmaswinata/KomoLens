//! OCR preprocessing module.
//!
//! IMPORTANT: This module performs image preprocessing only (grayscale conversion,
//! contrast enhancement, adaptive thresholding, polarity detection, border padding).
//! Actual character recognition is performed on Android by a replaceable OCR engine
//! (e.g., Google ML Kit Text Recognition for Japanese/Chinese scripts) behind `OcrEngine`.

pub mod preprocess;

pub use preprocess::{preprocess_rgba, PreprocessOptions, PreprocessedImage};
