//! Game placeholder and control-code protection around translation.
//!
//! Replaces variable tokens, format specifiers, ruby/furigana annotations,
//! inline formatting tags, and engine-specific sequences with collision-resistant
//! markers before translation, then restores them verbatim afterwards.

use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;

/// Ordered regex patterns matching common visual-novel control codes and tags.
///
/// Patterns are evaluated in a single combined pass so overlapping inner tags
/// are never double-replaced, and all offsets are UTF-8 character-safe because
/// `regex::Regex` guarantees valid UTF-8 byte boundaries.
static RE_PLACEHOLDER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        // Ruby/furigana tags: {rb:text}, {rt:reading}, [ruby text="..."]
        r"\{(?:rb|rt):[^{}]+\}",
        r"|\[ruby[^\]]*\]",
        // Engine escape sequences like \n, \r, \t, \v, \c[1], \V[2], \N[3]
        r"|\\[A-Za-z]\[[0-9A-Za-z_]+\]",
        r"|\\[nrtv]",
        // Shell/template variables: ${variable}
        r"|\$\{[A-Za-z0-9_.\-]+\}",
        // Brace placeholders: {player}, {name}, {0}, {var_name}
        r"|\{[A-Za-z0-9_.\-]+\}",
        // Bracket placeholders: [character], [player], [color=...], [/color]
        r"|\[/?[A-Za-z][A-Za-z0-9_=\-:#.]*\]",
        // Inline HTML/XML-like tags: <b>, </b>, <color=#fff>, <br/>
        r"|</?[A-Za-z][A-Za-z0-9_\-]*(?:\s+[^<>]*)?/?>",
        // Printf-style format specifiers: %s, %d, %1$s, %.2f, %%
        r"|%%|%(?:[0-9]+\$)?[+\-#0 ]*(?:[0-9]+)?(?:\.[0-9]+)?[sdifuxXc]",
    ))
    .unwrap()
});

/// Result of protecting placeholders in a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedText {
    /// Text safe to send to a translation backend.
    pub text: String,
    /// Mapping from generated sentinel token to the exact original substring.
    pub tokens: HashMap<String, String>,
    /// Tokens ordered as encountered, useful for verifying restoration.
    pub order: Vec<String>,
}

/// Replace recognized placeholders with unique collision-resistant tokens.
pub fn protect_placeholders(input: &str) -> ProtectedText {
    if input.is_empty() {
        return ProtectedText {
            text: String::new(),
            tokens: HashMap::new(),
            order: Vec::new(),
        };
    }

    let mut out = String::with_capacity(input.len());
    let mut tokens = HashMap::new();
    let mut order = Vec::new();
    let mut last_end = 0usize;
    let mut counter = 0usize;

    for m in RE_PLACEHOLDER.find_iter(input) {
        out.push_str(&input[last_end..m.start()]);
        let original = m.as_str();
        // Generate a token that cannot collide with anything in the input string.
        let mut token = format!("⟦KL{}⟧", counter);
        while input.contains(&token) || tokens.contains_key(&token) {
            counter += 1;
            token = format!("⟦KL{}⟧", counter);
        }
        counter += 1;
        out.push_str(&token);
        tokens.insert(token.clone(), original.to_string());
        order.push(token);
        last_end = m.end();
    }

    out.push_str(&input[last_end..]);

    ProtectedText {
        text: out,
        tokens,
        order,
    }
}

/// Restore previously protected tokens into translated text.
///
/// Returns `(restored_text, missing_tokens)`. If a translation backend dropped or
/// mutated a sentinel token, the missing token IDs are returned explicitly rather
/// than silently discarding game formatting codes.
pub fn restore_placeholders(translated: &str, protected: &ProtectedText) -> (String, Vec<String>) {
    let mut out = translated.to_string();
    let mut missing = Vec::new();

    for token in &protected.order {
        if let Some(original) = protected.tokens.get(token) {
            if out.contains(token.as_str()) {
                out = out.replace(token.as_str(), original);
            } else {
                missing.push(token.clone());
            }
        }
    }

    (out, missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_and_restores_common_vn_placeholders() {
        let src = "こんにちは、{player}！[character]のHPは%d/%dです。${item}を<b>入手</b>！";
        let prot = protect_placeholders(src);
        assert!(prot.tokens.len() >= 7);
        assert!(!prot.text.contains("{player}"));
        assert!(!prot.text.contains("[character]"));
        assert!(!prot.text.contains("${item}"));
        assert!(!prot.text.contains("<b>"));

        let (restored, missing) = restore_placeholders(&prot.text, &prot);
        assert!(missing.is_empty());
        assert_eq!(restored, src);
    }

    #[test]
    fn handles_repeated_placeholders_distinctly() {
        let src = "{name}が{name}に話しかけた。%sと%s";
        let prot = protect_placeholders(src);
        assert_eq!(prot.order.len(), 4);
        assert_ne!(prot.order[0], prot.order[1]);
        let (restored, missing) = restore_placeholders(&prot.text, &prot);
        assert!(missing.is_empty());
        assert_eq!(restored, src);
    }

    #[test]
    fn handles_ruby_and_engine_sequences() {
        let src = "{rb:漢字}{rt:かんじ}の\\c[2]魔法\\n発動！";
        let prot = protect_placeholders(src);
        let (restored, missing) = restore_placeholders(&prot.text, &prot);
        assert!(missing.is_empty());
        assert_eq!(restored, src);
    }

    #[test]
    fn handles_malformed_tags_safely() {
        let src = "Hello {unclosed and [broken and <tag without end";
        let prot = protect_placeholders(src);
        assert_eq!(prot.text, src);
        assert!(prot.tokens.is_empty());
        let (restored, missing) = restore_placeholders(&prot.text, &prot);
        assert!(missing.is_empty());
        assert_eq!(restored, src);
    }

    #[test]
    fn reports_missing_tokens_when_backend_drops_them() {
        let src = "Hi {player}, score: %d";
        let prot = protect_placeholders(src);
        let (restored, missing) = restore_placeholders("Hi there, score: 100", &prot);
        assert_eq!(restored, "Hi there, score: 100");
        assert_eq!(missing.len(), 2);
    }

    #[test]
    fn avoids_collision_with_existing_sentinel_text() {
        let src = "Fake ⟦KL0⟧ and real {player}";
        let prot = protect_placeholders(src);
        let (restored, missing) = restore_placeholders(&prot.text, &prot);
        assert!(missing.is_empty());
        assert_eq!(restored, src);
    }
}
