//! Unicode-safe text normalization for Japanese and Chinese dialogue.

use once_cell::sync::Lazy;
use regex::Regex;

use crate::config::Config;

static RE_MULTI_SPACE: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t\u{00A0}]+").unwrap());
static RE_ZH_SPACE_PUNCT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[ \t]*([，。！？；：、」』）〉》】」』”’])[ \t]*").unwrap());
static RE_ZH_OPEN_PUNCT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[ \t]*([「『（〈《【“‘])[ \t]*").unwrap());
static RE_JA_SPACE_PUNCT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[ \t]*([、。！？…」「『』（）])[ \t]*").unwrap());
static RE_REPEATED_DOTS: Lazy<Regex> = Lazy::new(|| Regex::new(r"…{3,}").unwrap());
static RE_REPEATED_EXCL: Lazy<Regex> = Lazy::new(|| Regex::new(r"！{4,}").unwrap());
static RE_REPEATED_QUEST: Lazy<Regex> = Lazy::new(|| Regex::new(r"？{4,}").unwrap());
static RE_ASCII_ELLIPSIS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\.{4,}").unwrap());
static RE_MULTI_NEWLINE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\n{3,}").unwrap());

/// Normalize line endings, horizontal whitespace, and excessive blank lines.
pub fn normalize_whitespace(text: &str) -> String {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = unified
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                String::new()
            } else {
                RE_MULTI_SPACE.replace_all(trimmed, " ").into_owned()
            }
        })
        .collect();
    let joined = lines.join("\n");
    let collapsed = RE_MULTI_NEWLINE.replace_all(&joined, "\n\n");
    collapsed.trim().to_string()
}

/// Normalize repeated punctuation without stripping expressive visual-novel cadence.
pub fn normalize_repeated_punctuation(text: &str) -> String {
    let s = RE_REPEATED_DOTS.replace_all(text, "……");
    let s = RE_ASCII_ELLIPSIS.replace_all(&s, "...");
    let s = RE_REPEATED_EXCL.replace_all(&s, "！！！");
    let s = RE_REPEATED_QUEST.replace_all(&s, "？？？");
    s.into_owned()
}

/// Preserve Japanese punctuation while cleaning OCR spaces around CJK symbols.
pub fn normalize_japanese_punctuation(text: &str, vertical_text: bool) -> String {
    let mut s = RE_JA_SPACE_PUNCT.replace_all(text, "$1").into_owned();
    if vertical_text {
        // Vertical OCR often splits columns with single newlines inside a single sentence.
        let mut merged = String::with_capacity(s.len());
        let lines: Vec<&str> = s.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                merged.push('\n');
                continue;
            }
            merged.push_str(trimmed);
            if i + 1 < lines.len() {
                let next = lines[i + 1].trim();
                let ends_sentence = trimmed.ends_with('。')
                    || trimmed.ends_with('！')
                    || trimmed.ends_with('？')
                    || trimmed.ends_with('」')
                    || trimmed.ends_with('』');
                if ends_sentence || next.is_empty() {
                    merged.push('\n');
                }
            }
        }
        s = merged;
    }
    normalize_repeated_punctuation(&s)
}

/// Normalize Simplified Chinese punctuation and remove stray ASCII spaces around CJK marks.
pub fn normalize_simplified_chinese(text: &str) -> String {
    let s = RE_ZH_SPACE_PUNCT.replace_all(text, "$1");
    let s = RE_ZH_OPEN_PUNCT.replace_all(&s, "$1");
    normalize_repeated_punctuation(&s)
}

/// Normalize Traditional Chinese punctuation while preserving Traditional characters.
pub fn normalize_traditional_chinese(text: &str) -> String {
    let s = RE_ZH_SPACE_PUNCT.replace_all(text, "$1");
    let s = RE_ZH_OPEN_PUNCT.replace_all(&s, "$1");
    normalize_repeated_punctuation(&s)
}

/// Full text normalization entry point governed by `Config`.
pub fn normalize_text(text: &str, config: &Config) -> String {
    let base = normalize_whitespace(text);
    if base.is_empty() {
        return base;
    }
    match config.source_language.as_str() {
        "ja" => normalize_japanese_punctuation(&base, config.vertical_text),
        "zh-Hans" => normalize_simplified_chinese(&base),
        "zh-Hant" => normalize_traditional_chinese(&base),
        _ => normalize_repeated_punctuation(&base),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(lang: &str) -> Config {
        Config {
            source_language: lang.to_string(),
            ..Config::default()
        }
    }

    #[test]
    fn normalizes_whitespace_and_newlines() {
        let input = "  Hello    world \r\n\r\n\r\n\r\n  Second\t\tline   ";
        assert_eq!(normalize_whitespace(input), "Hello world\n\nSecond line");
    }

    #[test]
    fn preserves_japanese_formatting_and_vertical_option() {
        let input = "「 こんにちは ！ 」\n世界 。";
        assert_eq!(
            normalize_text(input, &cfg("ja")),
            "「こんにちは！」\n世界。"
        );

        let vertical_cfg = Config {
            source_language: "ja".to_string(),
            vertical_text: true,
            ..Config::default()
        };
        let v_input = "今日は\nいい天気\nですね。\n次の行";
        assert_eq!(
            normalize_text(v_input, &vertical_cfg),
            "今日はいい天気ですね。\n次の行"
        );
    }

    #[test]
    fn normalizes_simplified_and_traditional_chinese() {
        assert_eq!(
            normalize_text("你好 ， 世界 ！ 。", &cfg("zh-Hans")),
            "你好，世界！。"
        );
        assert_eq!(
            normalize_text("「 你好 ， 繁體 字 ！」", &cfg("zh-Hant")),
            "「你好，繁體 字！」"
        );
    }

    #[test]
    fn clamps_excessive_repeated_punctuation() {
        let input = "待って…………！！！！！";
        assert_eq!(normalize_text(input, &cfg("ja")), "待って……！！！");
    }

    #[test]
    fn handles_unicode_edge_cases() {
        let input = "　おはよう　\n\u{00A0}✨🌟✨";
        assert_eq!(normalize_text(input, &cfg("ja")), "おはよう\n✨🌟✨");
        assert_eq!(normalize_text("   \n\n  ", &cfg("ja")), "");
    }
}
