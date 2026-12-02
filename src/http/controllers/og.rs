//! OG 画像の配信。部屋の中身（手紙の本文、開け方で隠したもの）は出さず、予告だけを載せる。

use laravel::axum::http::header;
use laravel::http::Response;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::time::{Timestamp, tz::TimeZone};
use serde_json::Value;

use crate::config::Shortener;
use crate::models::{Link, Room};
use crate::support::og::{self, Card};

fn japanese(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff | 0xff00..=0xffef))
}

/// 日本語の部屋（名前か中身に日本語がある）なら日本語、そうでなければ英語。
fn pick(ja: bool, en: &str, jp: &str) -> String {
    if ja { jp.to_owned() } else { en.to_owned() }
}

fn image(card: &Card, max_age: u32) -> laravel::Result<Response> {
    let png = og::png(card)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png".to_owned()),
            (header::CACHE_CONTROL, format!("public, max-age={max_age}")),
        ],
        png,
    )
        .into_response())
}

/// プラグインごとの予告（ラベル・見出し・一言）。中身そのものは出さない。
fn teaser(
    plugin: &str,
    data: &Value,
    code: &str,
    ja: bool,
    gated: bool,
) -> (String, String, String) {
    let text = |key: &str| data[key].as_str().unwrap_or_default().to_owned();
    match plugin {
        "letter" => (
            pick(ja, "LETTER", "手紙"),
            pick(ja, "You've got a letter 💌", "手紙が届いてるよ"),
            pick(
                ja,
                "Only people with the link can read it",
                "URLを知ってる人だけが読める",
            ),
        ),
        "voice" => (
            pick(ja, "VOICE MESSAGE", "ボイスメッセージ"),
            pick(
                ja,
                "You've got a voice message",
                "ボイスメッセージが届いてるよ",
            ),
            pick(ja, "Tap to play 🎙", "タップして再生してね"),
        ),
        "affinity" => (
            pick(ja, "LOVE MATCH", "相性診断"),
            pick(
                ja,
                &format!("How compatible are you with {}?", text("name")),
                &format!("{}との相性は？", text("name")),
            ),
            pick(
                ja,
                "Type your name and find out 💘",
                "名前を入れて診断してみて",
            ),
        ),
        "quiz" => {
            let count = data["questions"].as_array().map_or(0, Vec::len);
            (
                pick(ja, "QUIZ", "クイズ"),
                text("title"),
                pick(
                    ja,
                    &format!("{count} questions. How many can you get?"),
                    &format!("全{count}問。何点とれる？"),
                ),
            )
        }
        "guestbook" => (
            pick(ja, "MESSAGE BOARD", "寄せ書き"),
            text("title"),
            pick(ja, "Write one line ✍️", "ひとこと書いてね"),
        ),
        "poll" => {
            let choices: Vec<&str> = data["choices"]
                .as_array()
                .map_or_default(|c| c.iter().filter_map(Value::as_str).collect());
            (
                pick(ja, "POLL", "投票"),
                text("question"),
                choices.join(" / "),
            )
        }
        "amida" => {
            let lines = data["goals"].as_array().map_or(0, Vec::len);
            (
                pick(ja, "AMIDAKUJI", "あみだくじ"),
                data["title"]
                    .as_str()
                    .map_or_else(|| pick(ja, "Pick a line!", "どの線にする？"), str::to_owned),
                pick(
                    ja,
                    &format!("{lines} lines. Where will you end up?"),
                    &format!("全{lines}本。どこに着く？"),
                ),
            )
        }
        "lottery" => (
            pick(ja, "LUCKY DRAW", "くじ引き"),
            pick(ja, "What will you draw?", "なにが出るかな？"),
            pick(ja, "Everyone gets one draw 🎲", "1人1回引けるよ"),
        ),
        "omikuji" => (
            pick(ja, "FORTUNE", "おみくじ"),
            data["title"].as_str().map_or_else(
                || pick(ja, "Today's fortune", "今日のおみくじ"),
                str::to_owned,
            ),
            pick(ja, "One draw a day 🔮", "1日1回引けるよ"),
        ),
        "cracker" => (
            pick(ja, "CONGRATS", "お祝い"),
            pick(
                ja,
                &format!("Congrats, {}!", text("honoree")),
                &format!("{} おめでとう！", text("honoree")),
            ),
            pick(
                ja,
                "Mash the popper to celebrate 🎉",
                "みんなでクラッカーを鳴らそう",
            ),
        ),
        "countdown" => {
            let at = text("at").parse::<Timestamp>().ok().map(|at| {
                let zoned =
                    at.to_zoned_datetime(TimeZone::get("Asia/Tokyo").unwrap_or(TimeZone::UTC));
                if ja {
                    format!("{}年{}月{}日", zoned.year(), zoned.month(), zoned.day())
                } else {
                    format!("{}-{:02}-{:02}", zoned.year(), zoned.month(), zoned.day())
                }
            });
            (
                pick(ja, "COUNTDOWN", "カウントダウン"),
                text("title"),
                at.unwrap_or_default(),
            )
        }
        "musicbox" => (
            pick(ja, "MUSIC BOX", "オルゴール"),
            if gated {
                pick(ja, "A melody is waiting", "メロディが届いてるよ")
            } else {
                data["title"].as_str().map_or_else(
                    || pick(ja, "A melody is waiting", "メロディが届いてるよ"),
                    str::to_owned,
                )
            },
            pick(ja, "Turn your sound on 🎵", "音を出して聞いてね"),
        ),
        "url" => (
            pick(ja, "LINK", "リンク"),
            pick(
                ja,
                "This room leads somewhere",
                "この部屋はどこかにつながってる",
            ),
            pick(ja, "Open it to see where", "開いてたしかめて"),
        ),
        _ => (String::new(), format!("clk.jp/{code}"), String::new()),
    }
}

/// サイト全体の OG 画像。
pub async fn site() -> laravel::Result<Response> {
    image(
        &Card {
            eyebrow: "FIRST COME, FIRST SERVED".into(),
            title: "やりたいこと、URLにして送ろう。".into(),
            subtitle: "手紙・クイズ・相性診断・お祝い・ボイス…".into(),
            footer: format!("{}/好きな言葉", Shortener::display_host()),
            colors: og::theme("site"),
        },
        86_400,
    )
}

/// 部屋（または短縮 URL）の OG 画像。
pub async fn room(Params(code): Params<String>) -> laravel::Result<Response> {
    let footer = format!("{}/{code}", Shortener::display_host());
    let link = Link::find_by_code(&code).await?;
    let room = match &link {
        Some(link) if link.is_room() => Room::for_link(link).await?,
        _ => None,
    };

    let Some(room) = room.filter(|r| !r.is_empty()) else {
        // 空き部屋（またはまだ誰も開いていない部屋）。
        let ja = japanese(&code);
        let taken = link.as_ref().is_some_and(Link::is_room);
        let card = Card {
            eyebrow: pick(ja, "EMPTY ROOM", "空き部屋"),
            title: format!("clk.jp/{code}"),
            subtitle: if taken {
                pick(
                    ja,
                    "Someone found it first… still empty 🫧",
                    "誰かが見つけたけど、まだ空っぽ",
                )
            } else {
                pick(
                    ja,
                    "Still empty. First to open it owns it 👀",
                    "まだ空いてる。最初に開いた人のもの",
                )
            },
            footer,
            colors: og::theme("empty"),
        };
        return image(&card, 300);
    };

    let data = room.data_json();
    let ja = japanese(&code) || japanese(&data.to_string());
    let gated = room
        .opens_at
        .is_some_and(|at| at > laravel::now().timestamp())
        || room.secret.is_some()
        || room.open_limit.is_some();

    let (eyebrow, title, mut subtitle) = teaser(&room.plugin, &data, &code, ja, gated);

    // 開け方の予告（中身は出さない）。
    if room.secret.is_some() {
        subtitle = pick(ja, "🔐 You need the password", "合言葉がないと開けられない");
    } else if let Some(at) = room.opens_at.filter(|at| *at > laravel::now().timestamp()) {
        let zoned = at.to_zoned_datetime(TimeZone::get("Asia/Tokyo").unwrap_or(TimeZone::UTC));
        subtitle = pick(
            ja,
            &format!(
                "⏳ Opens {}-{:02}-{:02}",
                zoned.year(),
                zoned.month(),
                zoned.day()
            ),
            &format!(
                "{}月{}日まで開けられないタイムカプセル",
                zoned.month(),
                zoned.day()
            ),
        );
    } else if let Some(limit) = room.open_limit {
        subtitle = if limit == 1 {
            pick(
                ja,
                "💣 Only the first person can see it",
                "最初に開けた1人だけが見られる",
            )
        } else {
            pick(
                ja,
                &format!("Only the first {limit} people can see it"),
                &format!("先着{limit}人だけが見られる"),
            )
        };
    }

    let title = if title.trim().is_empty() {
        format!("clk.jp/{code}")
    } else {
        title
    };
    image(
        &Card {
            eyebrow,
            title,
            subtitle,
            footer,
            colors: og::theme(&room.plugin),
        },
        86_400,
    )
}
