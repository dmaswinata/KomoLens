//! Typewriter-aware intelligent deduplication with Unicode-safe edit distance.

use std::collections::VecDeque;

/// Outcome of inspecting an incoming normalized dialogue line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DedupState {
    /// Identical or near-identical to a recently finalized line (skip translation).
    Unchanged,
    /// Appears to be an in-progress typewriter animation (wait before translating).
    TypewriterIncomplete,
    /// Previously animating typewriter line has stabilized and is ready to translate.
    Completed,
    /// Genuinely new dialogue line (ready to translate).
    New,
}

impl DedupState {
    pub fn as_str(self) -> &'static str {
        match self {
            DedupState::Unchanged => "unchanged",
            DedupState::TypewriterIncomplete => "typewriter_incomplete",
            DedupState::Completed => "completed",
            DedupState::New => "new",
        }
    }

    pub fn should_translate(self) -> bool {
        matches!(self, DedupState::New | DedupState::Completed)
    }
}

/// Unicode scalar-value Levenshtein edit distance (safe for CJK/emoji UTF-8 strings).
pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let b_len = b_chars.len();
    let mut prev: Vec<usize> = (0..=b_len).collect();
    let mut curr = vec![0usize; b_len + 1];

    for (i, ca) in a.chars().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (curr[j] + 1).min(prev[j + 1] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_len]
}

/// Character-based normalized similarity ratio in `[0.0, 1.0]`.
pub fn similarity_ratio(a: &str, b: &str) -> f32 {
    let a_len = a.chars().count();
    let b_len = b.chars().count();
    if a_len == 0 && b_len == 0 {
        return 1.0;
    }
    if a_len == 0 || b_len == 0 {
        return 0.0;
    }
    let dist = levenshtein_distance(a, b);
    let max_len = a_len.max(b_len) as f32;
    (1.0 - (dist as f32 / max_len)).clamp(0.0, 1.0)
}

/// Per-session stateful deduplicator with typewriter animation awareness and time debounce.
#[derive(Debug, Clone)]
pub struct Deduplicator {
    threshold: f32,
    debounce_ms: u64,
    max_history: usize,
    history: VecDeque<String>,
    pending_text: Option<String>,
    pending_since_ms: u64,
    pending_animating: bool,
}

impl Deduplicator {
    pub fn new(threshold: f32, debounce_ms: u64, max_history: usize) -> Self {
        Self {
            threshold: threshold.clamp(0.0, 1.0),
            debounce_ms,
            max_history: max_history.max(1),
            history: VecDeque::new(),
            pending_text: None,
            pending_since_ms: 0,
            pending_animating: false,
        }
    }

    pub fn update_settings(&mut self, threshold: f32, debounce_ms: u64) {
        self.threshold = threshold.clamp(0.0, 1.0);
        self.debounce_ms = debounce_ms;
    }

    pub fn reset(&mut self) {
        self.history.clear();
        self.pending_text = None;
        self.pending_since_ms = 0;
        self.pending_animating = false;
    }

    /// Inspect `text` observed at monotonic timestamp `now_ms`.
    pub fn observe(&mut self, text: &str, now_ms: u64) -> DedupState {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return DedupState::Unchanged;
        }

        // If identical to the active pending line, check whether debounce elapsed.
        if let Some(pending) = &self.pending_text {
            if pending == trimmed {
                if self.pending_animating {
                    if now_ms.saturating_sub(self.pending_since_ms) >= self.debounce_ms {
                        let completed = pending.clone();
                        self.commit(&completed);
                        return DedupState::Completed;
                    }
                    return DedupState::TypewriterIncomplete;
                }
                return DedupState::Unchanged;
            }

            // Typewriter extension: new text starts with pending text and grows longer.
            if trimmed.starts_with(pending.as_str())
                && trimmed.chars().count() > pending.chars().count()
            {
                self.pending_text = Some(trimmed.to_string());
                self.pending_since_ms = now_ms;
                self.pending_animating = true;
                return DedupState::TypewriterIncomplete;
            }
        }

        // Compare against finalized recent history (most recent first).
        if let Some(last) = self.history.front() {
            // Check exact match or similarity >= threshold.
            if last == trimmed || similarity_ratio(trimmed, last) >= self.threshold {
                // If slightly shorter prefix of finalized line, likely flicker/partial OCR.
                if last.starts_with(trimmed) && trimmed.chars().count() < last.chars().count() {
                    return DedupState::TypewriterIncomplete;
                }
                return DedupState::Unchanged;
            }
            // If new text is a prefix extension of the last committed line, treat as typing.
            if trimmed.starts_with(last.as_str()) && trimmed.chars().count() > last.chars().count()
            {
                self.pending_text = Some(trimmed.to_string());
                self.pending_since_ms = now_ms;
                self.pending_animating = true;
                return DedupState::TypewriterIncomplete;
            }
        }

        // Check older history entries for exact duplicate suppression (e.g., flicker back).
        if self
            .history
            .iter()
            .skip(1)
            .any(|h| similarity_ratio(trimmed, h) >= self.threshold)
        {
            return DedupState::Unchanged;
        }

        // If debounce is enabled and this is a genuinely new short prefix that could still animate,
        // or wait for completion only when `pending_animating` is triggered.
        // Commit immediately if debounce == 0; otherwise stage for typewriter stability.
        if self.debounce_ms == 0 {
            self.commit(trimmed);
            DedupState::New
        } else {
            self.pending_text = Some(trimmed.to_string());
            self.pending_since_ms = now_ms;
            self.pending_animating = false;
            self.commit_keep_pending(trimmed);
            DedupState::New
        }
    }

    fn commit(&mut self, text: &str) {
        self.pending_text = None;
        self.pending_since_ms = 0;
        self.pending_animating = false;
        self.push_history(text);
    }

    fn commit_keep_pending(&mut self, text: &str) {
        self.push_history(text);
    }

    fn push_history(&mut self, text: &str) {
        if self.history.front().map(|s| s.as_str()) == Some(text) {
            return;
        }
        self.history.push_front(text.to_string());
        while self.history.len() > self.max_history {
            self.history.pop_back();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levenshtein_is_unicode_safe() {
        assert_eq!(levenshtein_distance("こんにちは", "こんにちは"), 0);
        assert_eq!(levenshtein_distance("こんにちは", "こんばんは"), 2);
        assert_eq!(levenshtein_distance("你好世界", "你好"), 2);
        assert!(similarity_ratio("こんにちは", "こんにちは") > 0.99);
    }

    #[test]
    fn detects_unchanged_dialogue_line() {
        let mut d = Deduplicator::new(0.85, 200, 10);
        assert_eq!(
            d.observe("おはよう、今日もいい天気だね。", 0),
            DedupState::New
        );
        assert_eq!(
            d.observe("おはよう、今日もいい天気だね。", 100),
            DedupState::Unchanged
        );
        // Minor OCR flicker above threshold
        assert_eq!(
            d.observe("おはよう、今日もいい天気だね", 200),
            DedupState::TypewriterIncomplete
        );
    }

    #[test]
    fn detects_typewriter_animation_and_completion() {
        let mut d = Deduplicator::new(0.85, 300, 10);
        assert_eq!(d.observe("こん", 0), DedupState::New);
        assert_eq!(d.observe("こんにち", 50), DedupState::TypewriterIncomplete);
        assert_eq!(
            d.observe("こんにちは！", 100),
            DedupState::TypewriterIncomplete
        );
        // Not yet stabilized
        assert_eq!(
            d.observe("こんにちは！", 250),
            DedupState::TypewriterIncomplete
        );
        // Stabilized past debounce_ms
        assert_eq!(d.observe("こんにちは！", 450), DedupState::Completed);
        // Subsequent identical frame is unchanged
        assert_eq!(d.observe("こんにちは！", 600), DedupState::Unchanged);
    }

    #[test]
    fn detects_genuinely_new_dialogue_line() {
        let mut d = Deduplicator::new(0.85, 200, 10);
        assert_eq!(d.observe("おはようございます。", 0), DedupState::New);
        assert_eq!(
            d.observe("今日は学校へ行きましょう。", 500),
            DedupState::New
        );
    }

    #[test]
    fn isolates_sessions_independently() {
        let mut a = Deduplicator::new(0.85, 200, 10);
        let mut b = Deduplicator::new(0.85, 200, 10);
        assert_eq!(a.observe("テスト", 0), DedupState::New);
        assert_eq!(b.observe("テスト", 0), DedupState::New);
    }
}
