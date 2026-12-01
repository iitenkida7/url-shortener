//! 多言語化。主言語は英語で、ブラウザの `Accept-Language` が日本語を最優先にしているときだけ日本語。
//!
//! Laravel の JSON 翻訳と同じ流儀：キーは英語の原文そのもの、`lang/ja.json` に日本語訳を置く。
//! 訳が無いキーは原文（英語）のまま出る。テンプレートでは `{{ __("Shorten") }}`、
//! `:name` の置き換えは `{{ __("Last click :ago", ago=...) }}`。

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Serialize;

static JA: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../lang/ja.json")).expect("lang/ja.json is valid JSON")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Ja,
}

impl Locale {
    /// `Accept-Language` で最も優先度（q）の高い言語が日本語なら `Ja`、それ以外は `En`。
    pub fn from_accept_language(header: Option<&str>) -> Self {
        let Some(header) = header else {
            return Self::En;
        };
        let mut best: Option<(f32, &str)> = None;
        for entry in header.split(',') {
            let mut parts = entry.split(';');
            let tag = parts.next().unwrap_or_default().trim();
            if tag.is_empty() {
                continue;
            }
            let q = parts
                .filter_map(|p| p.trim().strip_prefix("q="))
                .find_map(|q| q.trim().parse::<f32>().ok())
                .unwrap_or(1.0);
            // 同じ q なら先に書かれた方を優先する。
            if best.is_none_or(|(best_q, _)| q > best_q) {
                best = Some((q, tag));
            }
        }
        match best {
            Some((q, tag))
                if q > 0.0
                    && tag
                        .split('-')
                        .next()
                        .is_some_and(|p| p.eq_ignore_ascii_case("ja")) =>
            {
                Self::Ja
            }
            _ => Self::En,
        }
    }

    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("ja") {
            Self::Ja
        } else {
            Self::En
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ja => "ja",
        }
    }
}

/// キー（英語の原文）を訳す。
pub fn translate(locale: Locale, key: &str) -> String {
    match locale {
        Locale::Ja => JA.get(key).cloned().unwrap_or_else(|| key.to_owned()),
        Locale::En => key.to_owned(),
    }
}

/// 訳したうえで `:name` を置き換える（長い名前から置き換えるので `:count` と `:counts` が衝突しない）。
pub fn trans(locale: Locale, key: &str, replacements: &[(&str, String)]) -> String {
    let mut text = translate(locale, key);
    let mut replacements: Vec<_> = replacements.iter().collect();
    replacements.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    for (name, value) in replacements {
        text = text.replace(&format!(":{name}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn english_is_the_default_and_japanese_only_when_preferred() {
        assert_eq!(Locale::from_accept_language(None), Locale::En);
        assert_eq!(Locale::from_accept_language(Some("")), Locale::En);
        assert_eq!(
            Locale::from_accept_language(Some("en-US,en;q=0.9")),
            Locale::En
        );
        assert_eq!(Locale::from_accept_language(Some("ja")), Locale::Ja);
        assert_eq!(
            Locale::from_accept_language(Some("ja-JP,ja;q=0.9,en-US;q=0.8")),
            Locale::Ja
        );
        assert_eq!(
            Locale::from_accept_language(Some("en-US,ja;q=0.9")),
            Locale::En
        );
        assert_eq!(
            Locale::from_accept_language(Some("en;q=0.5,ja;q=0.8")),
            Locale::Ja
        );
        assert_eq!(Locale::from_accept_language(Some("JA-jp")), Locale::Ja);
        assert_eq!(Locale::from_accept_language(Some("ja;q=0")), Locale::En);
        assert_eq!(Locale::from_accept_language(Some("*")), Locale::En);
    }

    #[laravel::test]
    fn translates_with_replacements() {
        assert_eq!(translate(Locale::En, "Shorten"), "Shorten");
        assert_eq!(translate(Locale::Ja, "Shorten"), "短くする");
        assert_eq!(translate(Locale::Ja, "no such key"), "no such key");
        assert_eq!(
            trans(Locale::En, ":count minutes ago", &[("count", "3".into())]),
            "3 minutes ago"
        );
        assert_eq!(
            trans(Locale::Ja, ":count minutes ago", &[("count", "3".into())]),
            "3 分前"
        );
    }
}
