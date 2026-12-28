//! Image preprocessing for visual novel dialogue frames.
//!
//! Converts raw RGBA buffers into high-contrast grayscale/binary buffers suitable
//! for downstream on-device OCR engines. This module does NOT perform OCR itself.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Safety limit to avoid runaway memory allocations on malformed frame dimensions.
pub const MAX_IMAGE_DIMENSION: u32 = 8192;
pub const MAX_PIXEL_COUNT: usize = 16_777_216; // 4096 x 4096

/// Tuning parameters for OCR preprocessing.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PreprocessOptions {
    /// Stretch grayscale histogram between low/high percentiles.
    pub enhance_contrast: bool,
    /// Apply Sauvola-style local adaptive thresholding.
    pub adaptive_threshold: bool,
    /// Window radius for adaptive thresholding (window size = 2 * r + 1).
    pub window_radius: usize,
    /// Constant subtracted from local mean threshold.
    pub threshold_bias: i32,
    /// Automatically invert light-on-dark dialogue boxes to dark-on-light.
    pub auto_invert: bool,
    /// Number of white border pixels added around each side.
    pub border_padding: u32,
}

impl Default for PreprocessOptions {
    fn default() -> Self {
        Self {
            enhance_contrast: true,
            adaptive_threshold: true,
            window_radius: 7,
            threshold_bias: 10,
            auto_invert: true,
            border_padding: 8,
        }
    }
}

/// Output of RGBA preprocessing: 8-bit single-channel grayscale (0 = black, 255 = white).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreprocessedImage {
    pub width: u32,
    pub height: u32,
    /// Whether the image was inverted because light-on-dark text was detected.
    pub inverted: bool,
    /// Row-major 8-bit grayscale pixels (`width * height` bytes).
    pub pixels: Vec<u8>,
}

/// Validate frame dimensions and RGBA buffer length.
pub fn validate_rgba_buffer(rgba: &[u8], width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(Error::Image(format!(
            "Invalid image dimensions: {width}x{height}"
        )));
    }
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(Error::Image(format!(
            "Image dimensions exceed maximum ({MAX_IMAGE_DIMENSION}): {width}x{height}"
        )));
    }
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| Error::Image("Dimension multiplication overflow".to_string()))?;
    if pixels > MAX_PIXEL_COUNT {
        return Err(Error::Image(format!(
            "Pixel count {pixels} exceeds safety limit {MAX_PIXEL_COUNT}"
        )));
    }
    let expected_len = pixels
        .checked_mul(4)
        .ok_or_else(|| Error::Image("Buffer size multiplication overflow".to_string()))?;
    if rgba.len() != expected_len {
        return Err(Error::Image(format!(
            "RGBA buffer length mismatch: expected {expected_len}, got {}",
            rgba.len()
        )));
    }
    Ok(())
}

/// Convert RGBA pixels to Rec. 601 luminance grayscale, alpha-composited on white.
pub fn rgba_to_grayscale(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    validate_rgba_buffer(rgba, width, height)?;
    let pixel_count = (width as usize) * (height as usize);
    let mut gray = Vec::with_capacity(pixel_count);
    for chunk in rgba.chunks_exact(4) {
        let r = chunk[0] as u32;
        let g = chunk[1] as u32;
        let b = chunk[2] as u32;
        let a = chunk[3] as u32;
        // Alpha-blend over white background so transparent VN UI still reads cleanly.
        let r_b = (r * a + 255 * (255 - a)) / 255;
        let g_b = (g * a + 255 * (255 - a)) / 255;
        let b_b = (b * a + 255 * (255 - a)) / 255;
        let luma = (299 * r_b + 587 * g_b + 114 * b_b) / 1000;
        gray.push(luma.min(255) as u8);
    }
    Ok(gray)
}

/// Linear contrast stretching using the min/max (or 1st/99th percentile) intensities.
pub fn enhance_contrast(gray: &mut [u8]) {
    if gray.is_empty() {
        return;
    }
    let mut hist = [0usize; 256];
    for &p in gray.iter() {
        hist[p as usize] += 1;
    }
    let total = gray.len();
    let low_target = total / 100;
    let high_target = total.saturating_sub(total / 100);

    let mut acc = 0usize;
    let mut low = 0u8;
    for (v, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= low_target.max(1) {
            low = v as u8;
            break;
        }
    }

    acc = 0;
    let mut high = 255u8;
    for (v, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= high_target.max(1) {
            high = v as u8;
            break;
        }
    }

    if high <= low {
        return;
    }
    let range = (high - low) as f32;
    for p in gray.iter_mut() {
        let clamped = (*p).clamp(low, high);
        let scaled = ((clamped - low) as f32 * 255.0 / range).round();
        *p = scaled.clamp(0.0, 255.0) as u8;
    }
}

/// Detect whether the image is predominantly dark (typical of light-on-dark VN dialogue boxes).
pub fn detect_dark_background(gray: &[u8]) -> bool {
    if gray.is_empty() {
        return false;
    }
    let sum: u64 = gray.iter().map(|&p| p as u64).sum();
    let mean = sum / (gray.len() as u64);
    mean < 128
}

/// Fast local mean adaptive thresholding using an integral image.
pub fn adaptive_threshold(
    gray: &[u8],
    width: usize,
    height: usize,
    radius: usize,
    bias: i32,
) -> Vec<u8> {
    if gray.is_empty() || width == 0 || height == 0 {
        return Vec::new();
    }
    let stride = width + 1;
    let mut integral = vec![0u64; stride * (height + 1)];

    for y in 0..height {
        let mut row_sum = 0u64;
        for x in 0..width {
            row_sum += gray[y * width + x] as u64;
            integral[(y + 1) * stride + (x + 1)] = integral[y * stride + (x + 1)] + row_sum;
        }
    }

    let mut out = vec![255u8; gray.len()];
    for y in 0..height {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius).min(height - 1);
        for x in 0..width {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(width - 1);

            let area = ((y1 - y0 + 1) * (x1 - x0 + 1)) as u64;
            let sum = (integral[(y1 + 1) * stride + (x1 + 1)] + integral[y0 * stride + x0])
                - (integral[y0 * stride + (x1 + 1)] + integral[(y1 + 1) * stride + x0]);
            let local_mean = (sum / area) as i32;
            let pixel = gray[y * width + x] as i32;
            out[y * width + x] = if pixel < local_mean - bias { 0 } else { 255 };
        }
    }
    out
}

/// Pad an 8-bit grayscale image with a constant border value (usually 255 = white).
pub fn add_border_padding(
    gray: &[u8],
    width: u32,
    height: u32,
    pad: u32,
    fill: u8,
) -> Result<(u32, u32, Vec<u8>)> {
    if pad == 0 {
        return Ok((width, height, gray.to_vec()));
    }
    let new_w = width
        .checked_add(pad.saturating_mul(2))
        .ok_or_else(|| Error::Image("Padded width overflow".to_string()))?;
    let new_h = height
        .checked_add(pad.saturating_mul(2))
        .ok_or_else(|| Error::Image("Padded height overflow".to_string()))?;
    if new_w > MAX_IMAGE_DIMENSION || new_h > MAX_IMAGE_DIMENSION {
        return Err(Error::Image(
            "Padded dimensions exceed maximum allowed size".to_string(),
        ));
    }
    let mut out = vec![fill; (new_w as usize) * (new_h as usize)];
    for y in 0..(height as usize) {
        let src_start = y * (width as usize);
        let src_end = src_start + (width as usize);
        let dst_start = (y + pad as usize) * (new_w as usize) + (pad as usize);
        let dst_end = dst_start + (width as usize);
        out[dst_start..dst_end].copy_from_slice(&gray[src_start..src_end]);
    }
    Ok((new_w, new_h, out))
}

/// Full OCR preprocessing pipeline for an RGBA frame.
pub fn preprocess_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    options: &PreprocessOptions,
) -> Result<PreprocessedImage> {
    let mut gray = rgba_to_grayscale(rgba, width, height)?;

    if options.enhance_contrast {
        enhance_contrast(&mut gray);
    }

    let mut inverted = false;
    if options.auto_invert && detect_dark_background(&gray) {
        for p in gray.iter_mut() {
            *p = 255 - *p;
        }
        inverted = true;
    }

    if options.adaptive_threshold {
        gray = adaptive_threshold(
            &gray,
            width as usize,
            height as usize,
            options.window_radius,
            options.threshold_bias,
        );
    }

    let (final_w, final_h, final_pixels) =
        add_border_padding(&gray, width, height, options.border_padding, 255)?;

    Ok(PreprocessedImage {
        width: final_w,
        height: final_h,
        inverted,
        pixels: final_pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_dimensions() {
        assert!(validate_rgba_buffer(&[], 0, 10).is_err());
        assert!(validate_rgba_buffer(&[], 10, 0).is_err());
        assert!(validate_rgba_buffer(&[0u8; 4], 9999, 10).is_err());
        assert!(validate_rgba_buffer(&[0u8; 10], 2, 2).is_err());
    }

    #[test]
    fn converts_rgba_to_grayscale_correctly() {
        // Red, green, blue, white
        let rgba = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let gray = rgba_to_grayscale(&rgba, 2, 2).unwrap();
        assert_eq!(gray.len(), 4);
        assert_eq!(gray[0], 76); // 0.299 * 255
        assert_eq!(gray[1], 149); // 0.587 * 255
        assert_eq!(gray[2], 29); // 0.114 * 255
        assert_eq!(gray[3], 255);
    }

    #[test]
    fn contrast_enhancement_stretches_range() {
        let mut gray: Vec<u8> = (0..100).map(|i| 100 + (i % 50) as u8).collect();
        enhance_contrast(&mut gray);
        assert_eq!(*gray.iter().min().unwrap(), 0);
        assert_eq!(*gray.iter().max().unwrap(), 255);
    }

    #[test]
    fn auto_inverts_light_on_dark_frame() {
        let w = 20u32;
        let h = 20u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // Dark background (RGB 20)
        for chunk in rgba.chunks_exact_mut(4) {
            chunk[0] = 20;
            chunk[1] = 20;
            chunk[2] = 20;
            chunk[3] = 255;
        }
        // Bright text stroke in the middle
        for x in 5..15 {
            let idx = (10 * w as usize + x) * 4;
            rgba[idx] = 240;
            rgba[idx + 1] = 240;
            rgba[idx + 2] = 240;
        }
        let opts = PreprocessOptions {
            border_padding: 2,
            window_radius: 3,
            threshold_bias: 10,
            ..PreprocessOptions::default()
        };
        let out = preprocess_rgba(&rgba, w, h, &opts).unwrap();
        assert!(out.inverted);
        assert_eq!(out.width, 24);
        assert_eq!(out.height, 24);
        // Border should be white (255)
        assert_eq!(out.pixels[0], 255);
        // Stroke pixel (shifted by pad=2) should be black (0) after inversion
        assert_eq!(out.pixels[12 * 24 + 12], 0);
    }

    #[test]
    fn border_padding_expands_dimensions() {
        let gray = vec![50u8; 4];
        let (nw, nh, padded) = add_border_padding(&gray, 2, 2, 1, 255).unwrap();
        assert_eq!((nw, nh), (4, 4));
        assert_eq!(padded[0], 255);
        assert_eq!(padded[5], 50);
        assert_eq!(padded[10], 50);
        assert_eq!(padded[15], 255);
    }
}
