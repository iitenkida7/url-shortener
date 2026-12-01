//! ビュー用のフィルター・関数。

use laravel::view::minijinja::value::{Kwargs, Value};
use laravel::view::minijinja::{Error, State};

use crate::support::lang::{self, Locale};

/// テンプレートの `locale`（`localize` ミドルウェアが共有する）。無ければ英語。
pub fn view_locale(state: &State) -> Locale {
    state
        .lookup("locale")
        .and_then(|value| value.as_str().map(Locale::from_code))
        .unwrap_or_default()
}

/// `{{ __("Shorten") }}`、`{{ __("Last click :ago", ago=...) }}`。
pub fn translate(state: &State, key: String, kwargs: Kwargs) -> Result<String, Error> {
    let mut replacements = Vec::new();
    for name in kwargs.args() {
        let value: Value = kwargs.get(name)?;
        replacements.push((name, value.to_string()));
    }
    Ok(lang::trans(view_locale(state), &key, &replacements))
}

/// 3 桁区切り（12480 → `12,480`）。
pub fn thousands(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if value < 0 { format!("-{out}") } else { out }
}

/// 相対時刻（`3 minutes ago` / `3 分前`）。読めない値は空文字。
pub fn ago(locale: Locale, value: &str) -> String {
    let Ok(then) = value.parse::<laravel::time::Timestamp>() else {
        return String::new();
    };
    let seconds = (laravel::time::Timestamp::now().as_second() - then.as_second()).max(0);
    let (key, count) = match seconds {
        0..60 => return lang::translate(locale, "just now"),
        60..3600 => (":count minutes ago", seconds / 60),
        3600..86_400 => (":count hours ago", seconds / 3600),
        86_400..2_592_000 => (":count days ago", seconds / 86_400),
        2_592_000..31_536_000 => (":count months ago", seconds / 2_592_000),
        _ => (":count years ago", seconds / 31_536_000),
    };
    // 英語の単数形（`1 minute ago`）。日本語は同じ訳。
    let key = if count == 1 {
        key.replacen("s ago", " ago", 1)
    } else {
        key.to_owned()
    };
    lang::trans(locale, &key, &[("count", count.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn formats_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(12_480), "12,480");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(-1_000), "-1,000");
    }

    #[laravel::test]
    fn formats_relative_times_per_locale() {
        let three_minutes_ago = (laravel::time::Timestamp::now()
            - laravel::time::SignedDuration::from_secs(180))
        .to_string();
        assert_eq!(ago(Locale::En, &three_minutes_ago), "3 minutes ago");
        assert_eq!(ago(Locale::Ja, &three_minutes_ago), "3 分前");
        let an_hour_ago = (laravel::time::Timestamp::now()
            - laravel::time::SignedDuration::from_secs(3700))
        .to_string();
        assert_eq!(ago(Locale::En, &an_hour_ago), "1 hour ago");
        assert_eq!(ago(Locale::Ja, &an_hour_ago), "1 時間前");
        assert_eq!(ago(Locale::En, "not a date"), "");
    }
}
