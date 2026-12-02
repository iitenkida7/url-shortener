//! アクセス解析：User-Agent などの分類と、統計ページ用の集計。

use std::collections::HashMap;

use laravel::db;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::time::{SignedDuration, Timestamp};
use serde::Serialize;

use crate::config::Shortener;
use crate::support::lang::{self, Locale};

pub struct Visit {
    pub browser: &'static str,
    pub os: &'static str,
    pub device: &'static str,
    pub is_bot: bool,
}

const BOT_MARKERS: &[&str] = &[
    "bot",
    "crawl",
    "spider",
    "slurp",
    "preview",
    "facebookexternalhit",
    "embedly",
    "curl/",
    "wget",
    "python",
    "headless",
    "go-http",
    "java/",
    "okhttp",
    "axios",
    "node-fetch",
    "httpclient",
    "libwww",
    "scrapy",
    "phantomjs",
    "lighthouse",
    "pingdom",
    "uptime",
    "monitor",
    "fetcher",
    "whatsapp",
    "skypeuripreview",
    "vkshare",
];

pub fn classify(user_agent: &str) -> Visit {
    let ua = user_agent;
    let lower = ua.to_ascii_lowercase();
    let is_bot = lower.trim().is_empty() || BOT_MARKERS.iter().any(|m| lower.contains(m));

    let device = if ua.contains("iPad")
        || ua.contains("Tablet")
        || (ua.contains("Android") && !ua.contains("Mobile"))
    {
        "tablet"
    } else if ua.contains("Mobi")
        || ua.contains("iPhone")
        || ua.contains("iPod")
        || ua.contains("Android")
    {
        "mobile"
    } else {
        "desktop"
    };

    let os = if ua.contains("iPhone") || ua.contains("iPad") || ua.contains("iPod") {
        "iOS"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("CrOS") {
        "ChromeOS"
    } else if ua.contains("Mac OS X") || ua.contains("Macintosh") {
        "macOS"
    } else if ua.contains("Linux") {
        "Linux"
    } else {
        "Other"
    };

    let browser = if ua.contains(" Line/") || ua.contains("Line/") {
        "LINE"
    } else if ua.contains("Instagram") {
        "Instagram"
    } else if ua.contains("FBAN") || ua.contains("FBAV") {
        "Facebook"
    } else if ua.contains("Edg/") || ua.contains("EdgiOS") || ua.contains("EdgA") {
        "Edge"
    } else if ua.contains("OPR/") || ua.contains("Opera") {
        "Opera"
    } else if ua.contains("SamsungBrowser") {
        "Samsung"
    } else if ua.contains("Firefox/") || ua.contains("FxiOS") {
        "Firefox"
    } else if ua.contains("CriOS") || ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "Other"
    };

    Visit {
        browser,
        os,
        device,
        is_bot,
    }
}

/// Referer をホスト名に要約する。直接アクセスは `None`。
pub fn referrer_host(referer: Option<&str>) -> Option<String> {
    let host = url::Url::parse(referer?)
        .ok()?
        .host_str()?
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    let own = Shortener::own_host();
    if !own.is_empty() && host == own {
        return None;
    }
    let host = match host.as_str() {
        "t.co" | "twitter.com" | "mobile.twitter.com" => "x.com".to_owned(),
        "l.facebook.com" | "lm.facebook.com" | "m.facebook.com" => "facebook.com".to_owned(),
        "l.instagram.com" => "instagram.com".to_owned(),
        h if h.starts_with("google.") => "google".to_owned(),
        _ => host,
    };
    Some(host.chars().take(255).collect())
}

/// Accept-Language の先頭の言語（例: `ja`, `en`）。
pub fn language(accept_language: Option<&str>) -> Option<String> {
    let first = accept_language?
        .split(',')
        .next()?
        .split(';')
        .next()?
        .trim();
    let primary = first.split('-').next()?.to_ascii_lowercase();
    (!primary.is_empty() && primary.len() <= 8 && primary != "*").then_some(primary)
}

// ---------------------------------------------------------------------------
// 集計
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Bar {
    pub label: String,
    pub hint: String,
    pub count: i64,
    pub pct: f64,
}

#[derive(Serialize)]
pub struct Item {
    pub name: String,
    pub count: i64,
    /// 棒の長さ（最大値 = 100）。
    pub pct: f64,
    /// 全体に占める割合（%）。
    pub share: f64,
}

#[derive(Serialize)]
pub struct Report {
    pub total: i64,
    pub unique: i64,
    pub today: i64,
    pub last_7_days: i64,
    pub bots: i64,
    pub last_click: Option<String>,
    pub peak_day: Option<String>,
    pub peak_count: i64,
    pub daily: Vec<Bar>,
    pub hours: Vec<Bar>,
    pub referrers: Vec<Item>,
    pub browsers: Vec<Item>,
    pub os: Vec<Item>,
    pub devices: Vec<Item>,
    pub languages: Vec<Item>,
    pub countries: Vec<Item>,
}

pub const DAYS: i64 = 30;

const LANGUAGE_NAMES: &[(&str, &str)] = &[
    ("ja", "Japanese"),
    ("en", "English"),
    ("zh", "Chinese"),
    ("ko", "Korean"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("pt", "Portuguese"),
    ("it", "Italian"),
    ("ru", "Russian"),
    ("th", "Thai"),
    ("vi", "Vietnamese"),
    ("id", "Indonesian"),
];

/// 保存しているキー（`mobile` など）を表示名にして訳す。
fn label(locale: Locale, column: &str, raw: &str) -> String {
    let name = match (column, raw) {
        (_, "") => match column {
            "referrer" => "Direct / app",
            "country" | "language" => "Unknown",
            _ => "Other",
        },
        ("device", "mobile") => "Mobile",
        ("device", "desktop") => "Desktop",
        ("device", "tablet") => "Tablet",
        ("language", code) => LANGUAGE_NAMES
            .iter()
            .find(|(c, _)| *c == code)
            .map_or(code, |(_, n)| *n),
        (_, other) => other,
    };
    lang::translate(locale, name)
}

async fn grouped(
    locale: Locale,
    link_id: i64,
    column: &str,
    limit: i64,
) -> laravel::Result<Vec<Item>> {
    let sql = format!(
        "SELECT COALESCE({column}, '') AS k, COUNT(*) AS c FROM clicks \
         WHERE link_id = ? AND is_bot = 0 GROUP BY k ORDER BY c DESC LIMIT {limit}"
    );
    let conn = db::default_connection()?;
    let rows = conn
        .query(AssertSqlSafe(sql))
        .bind(link_id)
        .select()
        .await?;
    let mut items = Vec::new();
    for row in &rows {
        let key: String = row.try_get("k")?;
        let count: i64 = row.try_get("c")?;
        let name = label(locale, column, &key);
        items.push(Item {
            name,
            count,
            pct: 0.0,
            share: 0.0,
        });
    }
    let total: i64 = conn
        .query("SELECT COUNT(*) FROM clicks WHERE link_id = ? AND is_bot = 0")
        .bind(link_id)
        .scalar::<i64>()
        .await?
        .unwrap_or(0_i64)
        .max(1);
    let max = items.iter().map(|i| i.count).max().unwrap_or(0).max(1);
    for item in &mut items {
        item.pct = (item.count as f64 / max as f64 * 100.0).round();
        item.share = (item.count as f64 / total as f64 * 1000.0).round() / 10.0;
    }
    Ok(items)
}

pub async fn report(settings: &Shortener, locale: Locale, link_id: i64) -> laravel::Result<Report> {
    let conn = db::default_connection()?;
    let modifier = format!("{:+} seconds", settings.utc_offset_seconds());
    let zone = settings.zone();
    let today = Timestamp::now().to_zoned_datetime(zone.clone()).date();
    let start = Timestamp::now()
        .checked_sub(SignedDuration::from_hours(24 * (DAYS - 1)))
        .unwrap_or(Timestamp::now())
        .to_zoned_datetime(zone.clone())
        .date();
    let week_start = Timestamp::now()
        .checked_sub(SignedDuration::from_hours(24 * 6))
        .unwrap_or(Timestamp::now())
        .to_zoned_datetime(zone.clone())
        .date();

    let totals = conn
        .query(
            "SELECT \
           COALESCE(SUM(CASE WHEN is_bot = 0 THEN 1 ELSE 0 END), 0) AS total, \
           COUNT(DISTINCT CASE WHEN is_bot = 0 THEN visitor END) AS uniq, \
           COALESCE(SUM(CASE WHEN is_bot = 1 THEN 1 ELSE 0 END), 0) AS bots, \
           MAX(CASE WHEN is_bot = 0 THEN created_at END) AS last_click \
         FROM clicks WHERE link_id = ?",
        )
        .bind(link_id)
        .select_one()
        .await?;
    let (total, unique, bots, last_click) = match &totals {
        Some(row) => (
            row.try_get::<i64>("total")?,
            row.try_get::<i64>("uniq")?,
            row.try_get::<i64>("bots")?,
            row.try_get::<Option<String>>("last_click").unwrap_or(None),
        ),
        None => (0, 0, 0, None),
    };

    // 日別（表示タイムゾーン基準）。
    let rows = conn
        .query(AssertSqlSafe(
            "SELECT date(created_at, ?) AS d, COUNT(*) AS c FROM clicks \
         WHERE link_id = ? AND is_bot = 0 AND date(created_at, ?) >= ? GROUP BY d"
                .to_owned(),
        ))
        .bind(modifier.clone())
        .bind(link_id)
        .bind(modifier.clone())
        .bind(start.to_string())
        .select()
        .await?;
    let mut by_day: HashMap<String, i64> = HashMap::new();
    for row in &rows {
        by_day.insert(row.try_get("d")?, row.try_get("c")?);
    }
    let weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let mut daily = Vec::new();
    let mut date = start;
    loop {
        let key = date.to_string();
        let count = by_day.get(&key).copied().unwrap_or(0);
        let weekday = lang::translate(
            locale,
            weekdays[usize::try_from(date.weekday().to_monday_zero_offset()).unwrap_or(0)],
        );
        daily.push(Bar {
            label: format!("{}/{}", date.month(), date.day()),
            hint: lang::trans(
                locale,
                ":date (:weekday)",
                &[
                    ("date", format!("{}/{}", date.month(), date.day())),
                    ("weekday", weekday),
                ],
            ),
            count,
            pct: 0.0,
        });
        if date >= today {
            break;
        }
        date = date.tomorrow().unwrap_or(today);
    }
    let today_count = daily.last().map_or(0, |b| b.count);
    let last_7_days: i64 = by_day
        .iter()
        .filter(|(d, _)| d.as_str() >= week_start.to_string().as_str())
        .map(|(_, c)| c)
        .sum();
    let peak = daily.iter().max_by_key(|b| b.count).filter(|b| b.count > 0);
    let (peak_day, peak_count) = peak.map_or((None, 0), |b| (Some(b.hint.clone()), b.count));
    scale(&mut daily);

    // 時間帯別。
    let rows = conn
        .query(
            "SELECT CAST(strftime('%H', created_at, ?) AS INTEGER) AS h, COUNT(*) AS c FROM clicks \
         WHERE link_id = ? AND is_bot = 0 GROUP BY h",
        )
        .bind(modifier.clone())
        .bind(link_id)
        .select()
        .await?;
    let mut by_hour = [0i64; 24];
    for row in &rows {
        let hour: i64 = row.try_get("h")?;
        if let Some(slot) = usize::try_from(hour).ok().and_then(|h| by_hour.get_mut(h)) {
            *slot = row.try_get("c")?;
        }
    }
    let mut hours: Vec<Bar> = by_hour
        .iter()
        .enumerate()
        .map(|(h, &count)| Bar {
            label: h.to_string(),
            hint: lang::trans(locale, ":hour:00", &[("hour", h.to_string())]),
            count,
            pct: 0.0,
        })
        .collect();
    scale(&mut hours);

    Ok(Report {
        total,
        unique,
        today: today_count,
        last_7_days,
        bots,
        last_click,
        peak_day,
        peak_count,
        daily,
        hours,
        referrers: grouped(locale, link_id, "referrer", 8).await?,
        browsers: grouped(locale, link_id, "browser", 6).await?,
        os: grouped(locale, link_id, "os", 6).await?,
        devices: grouped(locale, link_id, "device", 3).await?,
        languages: grouped(locale, link_id, "language", 6).await?,
        countries: grouped(locale, link_id, "country", 6).await?,
    })
}

fn scale(bars: &mut [Bar]) {
    let max = bars.iter().map(|b| b.count).max().unwrap_or(0);
    for bar in bars {
        bar.pct = if max == 0 {
            0.0
        } else {
            (bar.count as f64 / max as f64 * 100.0).round()
        };
    }
}

#[cfg(test)]
mod tests {
    use laravel::Application;

    use super::*;

    #[laravel::test]
    fn classifies_user_agents() {
        let iphone = classify(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
        );
        assert_eq!(
            (iphone.browser, iphone.os, iphone.device, iphone.is_bot),
            ("Safari", "iOS", "mobile", false)
        );

        let line = classify(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Safari Line/14.1.0",
        );
        assert_eq!(line.browser, "LINE");

        let windows = classify(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
        );
        assert_eq!(
            (windows.browser, windows.os, windows.device),
            ("Edge", "Windows", "desktop")
        );

        let tablet = classify(
            "Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        );
        assert_eq!((tablet.os, tablet.device), ("Android", "tablet"));

        for bot in [
            "Twitterbot/1.0",
            "Slackbot-LinkExpanding 1.0",
            "facebookexternalhit/1.1",
            "curl/8.5.0",
            "",
        ] {
            assert!(classify(bot).is_bot, "{bot:?} should be a bot");
        }
    }

    #[laravel::test]
    fn summarizes_referrers(_app: Application) {
        assert_eq!(
            referrer_host(Some("https://t.co/abc")).as_deref(),
            Some("x.com")
        );
        assert_eq!(
            referrer_host(Some("https://www.google.co.jp/")).as_deref(),
            Some("google")
        );
        assert_eq!(
            referrer_host(Some("https://www.example.com/page")).as_deref(),
            Some("example.com")
        );
        assert_eq!(referrer_host(Some("https://clk.test/abc+")), None);
        assert_eq!(referrer_host(None), None);
    }

    #[laravel::test]
    fn reads_the_primary_language() {
        assert_eq!(language(Some("ja,en-US;q=0.9")).as_deref(), Some("ja"));
        assert_eq!(language(Some("en-US,en;q=0.9")).as_deref(), Some("en"));
        assert_eq!(language(Some("*")), None);
        assert_eq!(language(None), None);
    }
}
