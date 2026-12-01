//! 部屋（`clk.jp/好きな言葉`）のルール：使えるコード、訪問者トークン、入力の検証、開け方（ゲート）。

use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::time::{SignedDuration, Timestamp, civil};
use sha2::{Digest, Sha256};

use crate::config::Shortener;
use crate::models::Room;
use crate::support::abuse;

/// 部屋に貼れるステッカー。
pub const STICKERS: &[&str] = &[
    "🎀", "🫧", "🍓", "🍒", "🦋", "🌷", "🧸", "💌", "🌙", "⭐", "🫶", "💿", "🐰", "🍰", "🌈", "👑",
];

pub const MAX_STICKERS: usize = 3;
pub const MAX_CODE_CHARS: usize = 32;
pub const MAX_TEXT_CHARS: usize = 280;
pub const MAX_ENTRY_CHARS: usize = 140;
pub const MAX_NAME_CHARS: usize = 20;
pub const MAX_TITLE_CHARS: usize = 60;
pub const MAX_OPTION_CHARS: usize = 30;
pub const MAX_SECRET_CHARS: usize = 40;
pub const MAX_HINT_CHARS: usize = 80;
pub const MAX_ENTRIES: u64 = 300;
/// この人数から通報されたら自動で非公開にする。
pub const REPORTS_TO_HIDE: u64 = 3;

/// ルートや運用で使う名前。部屋にはできない。
const RESERVED: &[&str] = &[
    "shorten",
    "go",
    "up",
    "robots.txt",
    "favicon.ico",
    "api",
    "admin",
    "about",
    "terms",
    "privacy",
];

const VISITOR_KEY: &str = "visitor";
const UNLOCKED_KEY: &str = "unlocked_rooms";

/// 部屋にできるコード：文字・数字（日本語も可）と `-` `_` `.`、1〜32 文字。
pub fn valid_code(code: &str) -> bool {
    let count = code.chars().count();
    (1..=MAX_CODE_CHARS).contains(&count)
        && !code.starts_with('.')
        && code
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !RESERVED.contains(&code.to_lowercase().as_str())
}

/// ブラウザごとの訪問者トークン（セッションに保存）のハッシュ。持ち主・投票者・書き込みの判定に使う。
pub fn visitor(session: &Session) -> String {
    let token = match session.get::<String>(VISITOR_KEY) {
        Some(token) => token,
        None => {
            let token = laravel::str::random(40);
            session.put(VISITOR_KEY, &token);
            token
        }
    };
    abuse::fingerprint(&format!("visitor|{token}"))
}

pub fn is_owner(room: &Room, visitor: &str) -> bool {
    room.owner == visitor
}

/// 部屋を確保してよいか（IP 単位・全体の上限）。
pub async fn claim_allowed(ip_hash: &str) -> laravel::Result<bool> {
    for (key, limit) in [
        ("rooms:global".to_owned(), Limit::per_hour(1000)),
        (format!("rooms:hour:{ip_hash}"), Limit::per_hour(30)),
        (format!("rooms:day:{ip_hash}"), Limit::per_day(150)),
    ] {
        if rate_limit::attempt(&key, limit).await?.is_err() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 書き込み・投票・合言葉など、部屋への操作の上限（IP 単位。学校の Wi-Fi を考えて緩め）。
pub async fn action_allowed(kind: &str, ip_hash: &str, per_hour: u32) -> laravel::Result<bool> {
    Ok(
        rate_limit::attempt(&format!("room-{kind}:{ip_hash}"), Limit::per_hour(per_hour))
            .await?
            .is_ok(),
    )
}

// ---------------------------------------------------------------------------
// 入力の検証（エラーは翻訳キー）
// ---------------------------------------------------------------------------

fn char_len(value: &str) -> usize {
    value.chars().count()
}

/// 前後の空白を落とし、空なら None。
pub fn clean(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

/// URL らしきもの（リンクのばらまき防止のため、手紙や寄せ書きには書けない）。
pub fn contains_url(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("www.")
        || lower.split(|c: char| c.is_whitespace()).any(|word| {
            let host = word.split(['/', '?', '#']).next().unwrap_or_default();
            let word = host.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            word.contains('.')
                && word.rsplit('.').next().is_some_and(|tld| {
                    (2..=6).contains(&tld.len()) && tld.chars().all(|c| c.is_ascii_alphabetic())
                })
                && word.split('.').all(|part| !part.is_empty())
        })
}

pub fn check_text(
    text: Option<&str>,
    max: usize,
    required: bool,
) -> Result<Option<String>, &'static str> {
    let Some(text) = clean(text) else {
        return if required {
            Err("Please write something.")
        } else {
            Ok(None)
        };
    };
    if char_len(&text) > max {
        return Err("That's too long.");
    }
    if text.lines().count() > 12 {
        return Err("Too many line breaks.");
    }
    if contains_url(&text) {
        return Err("Links can't go in text. Place a URL instead.");
    }
    Ok(Some(text))
}

pub fn check_stickers(stickers: &[String]) -> Result<Option<String>, &'static str> {
    let mut picked: Vec<&str> = Vec::new();
    for sticker in stickers {
        let Some(known) = STICKERS.iter().find(|s| **s == sticker.trim()) else {
            return Err("Pick stickers from the list.");
        };
        if !picked.contains(known) {
            picked.push(known);
        }
    }
    if picked.len() > MAX_STICKERS {
        return Err("Up to 3 stickers.");
    }
    Ok((!picked.is_empty()).then(|| picked.join(" ")))
}

/// 投票の選択肢（2〜4 個）。
pub fn check_options(options: &[Option<String>]) -> Result<Vec<String>, &'static str> {
    let mut labels = Vec::new();
    for option in options {
        if let Some(label) = clean(option.as_deref()) {
            if char_len(&label) > MAX_OPTION_CHARS {
                return Err("Each choice can be up to 30 characters.");
            }
            if contains_url(&label) {
                return Err("Links can't go in text. Place a URL instead.");
            }
            labels.push(label);
        }
    }
    if labels.len() < 2 {
        return Err("Add at least 2 choices.");
    }
    Ok(labels)
}

/// `datetime-local`（表示タイムゾーン）の開封日時。未来で、10 年以内。
pub fn check_opens_at(
    value: Option<&str>,
    settings: &Shortener,
) -> Result<Option<Timestamp>, &'static str> {
    let Some(value) = clean(value) else {
        return Ok(None);
    };
    let datetime: civil::DateTime = value.parse().map_err(|_| "Pick a valid date and time.")?;
    let at = datetime
        .to_zoned_datetime(settings.zone())
        .map_err(|_| "Pick a valid date and time.")?
        .timestamp();
    let now = Timestamp::now();
    if at <= now {
        return Err("The opening time has to be in the future.");
    }
    if at
        > now
            .checked_add(SignedDuration::from_hours(24 * 366 * 10))
            .unwrap_or(now)
    {
        return Err("The opening time has to be within 10 years.");
    }
    Ok(Some(at))
}

/// 合言葉は大文字小文字・前後と途中の空白を無視して比べる。保存するのはハッシュだけ。
pub fn secret_hash(answer: &str) -> String {
    let normalized: String = answer
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    let mut hasher = Sha256::new();
    hasher.update(
        laravel::config()
            .app
            .key
            .clone()
            .unwrap_or_default()
            .as_bytes(),
    );
    hasher.update(b"|secret|");
    hasher.update(normalized.as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

// ---------------------------------------------------------------------------
// 開け方（ゲート）
// ---------------------------------------------------------------------------

/// 中身を見る前に越えるもの。上から順に判定する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    /// タイムカプセル：開封日時まで見られない。
    Capsule,
    /// 合言葉：正解するまで見られない。
    Secret,
    /// 一度きり：まだ誰も開けていない（開封ボタン）。
    Unopened,
    /// 一度きり：もう誰かが開けた。
    AlreadyOpened,
}

pub fn gate(room: &Room, visitor: &str, session: &Session, code: &str) -> Option<Gate> {
    if room.opens_at.is_some_and(|at| at > Timestamp::now()) {
        return Some(Gate::Capsule);
    }
    if room.secret.is_some() && !unlocked(session, code) {
        return Some(Gate::Secret);
    }
    if room.once {
        return match &room.opener {
            None => Some(Gate::Unopened),
            Some(opener) if opener == visitor => None,
            Some(_) => Some(Gate::AlreadyOpened),
        };
    }
    None
}

pub fn unlocked(session: &Session, code: &str) -> bool {
    session
        .get::<Vec<String>>(UNLOCKED_KEY)
        .unwrap_or_default()
        .iter()
        .any(|c| c == code)
}

pub fn remember_unlocked(session: &Session, code: &str) {
    let mut codes: Vec<String> = session.get(UNLOCKED_KEY).unwrap_or_default();
    if !codes.iter().any(|c| c == code) {
        codes.push(code.to_owned());
        // セッション（cookie）を膨らませない。
        if codes.len() > 50 {
            codes.remove(0);
        }
        session.put(UNLOCKED_KEY, codes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn room_codes() {
        for ok in [
            "a",
            "sakura",
            "ゆいの誕プレ",
            "2026-卒業",
            "abc_123",
            "v1.0",
            "推し♡",
        ] {
            assert_eq!(valid_code(ok), ok != "推し♡", "{ok}");
        }
        for bad in [
            "",
            ".hidden",
            "a/b",
            "has space",
            "shorten",
            "UP",
            &"x".repeat(33),
        ] {
            assert!(!valid_code(bad), "{bad}");
        }
    }

    #[laravel::test]
    fn detects_links_in_text() {
        for text in [
            "see https://x.com",
            "www.example.com",
            "example.com",
            "go to bit.ly/x",
            "EXAMPLE.JP",
        ] {
            assert!(contains_url(text), "{text}");
        }
        for text in [
            "おめでとう！",
            "3.14 is pi",
            "v1.2 released",
            "ok...",
            "e.g. this",
        ] {
            assert!(!contains_url(text), "{text}");
        }
    }

    #[laravel::test]
    fn validates_stickers_and_options() {
        assert_eq!(check_stickers(&[]).unwrap(), None);
        assert_eq!(
            check_stickers(&["🎀".into(), "🎀".into(), "🍓".into()])
                .unwrap()
                .as_deref(),
            Some("🎀 🍓")
        );
        assert!(check_stickers(&["💩".into()]).is_err());
        assert!(check_stickers(&["🎀".into(), "🍓".into(), "🫧".into(), "🦋".into()]).is_err());

        assert!(check_options(&[Some("A".into()), None]).is_err());
        assert_eq!(
            check_options(&[Some(" A ".into()), Some("B".into()), Some(String::new())]).unwrap(),
            ["A", "B"]
        );
    }

    #[laravel::test]
    fn secrets_ignore_case_and_spaces(_app: laravel::Application) {
        assert_eq!(secret_hash("Hello World"), secret_hash(" helloworld "));
        assert_ne!(secret_hash("hello"), secret_hash("hallo"));
    }
}
