//! OG 画像（1200×630 の PNG）。SVG を組み立てて resvg で描く。ファイルには保存しない。
//!
//! X や LINE は SVG の OG 画像を表示しないので PNG にする。日本語は `resources/fonts` の
//! 丸ゴシック（Docker のビルド時に取得）で描く。フォントが無ければシステムのフォントで描く。

use std::sync::{Arc, LazyLock};

use resvg::{tiny_skia, usvg};

pub const WIDTH: u32 = 1200;
pub const HEIGHT: u32 = 630;

static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut db = usvg::fontdb::Database::new();
    let base = laravel::config().app.base_path.join("resources/fonts");
    db.load_fonts_dir(base);
    db.load_system_fonts();
    Arc::new(db)
});

/// カードに載せる内容。
pub struct Card {
    /// 上の小さなラベル（例：LETTER / 手紙）。
    pub eyebrow: String,
    /// 大きな見出し。
    pub title: String,
    /// 見出しの下の一言。
    pub subtitle: String,
    /// 下に出す URL（例：clk.jp/ゆいの誕プレ）。
    pub footer: String,
    /// 背景のグラデーション（2 色）。
    pub colors: (&'static str, &'static str),
}

/// 色のテーマ（プラグインごとに変える）。
pub fn theme(plugin: &str) -> (&'static str, &'static str) {
    match plugin {
        "letter" | "affinity" => ("#ff4f9a", "#ffa6cb"),
        "voice" | "musicbox" => ("#a98bff", "#ff8fc4"),
        "quiz" | "poll" => ("#ff4f9a", "#a98bff"),
        "guestbook" | "cracker" => ("#ff8a5c", "#ff4f9a"),
        "amida" | "lottery" | "omikuji" => ("#e8414f", "#ff9f5c"),
        "countdown" => ("#3fcfb4", "#a98bff"),
        "empty" => ("#a98bff", "#3fcfb4"),
        _ => ("#ff4f9a", "#a98bff"),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 表示幅（全角 = 2、半角 = 1）。
fn width(text: &str) -> usize {
    text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

/// 見出しを最大 2 行に折り返す。2 行になるときは、句読点や空白のあとで、2 行の長さが近くなる位置で切る
/// （「。」だけが次の行に落ちないように）。どうしても収まらなければ … で切る。
fn wrap(text: &str, max: usize) -> Vec<String> {
    if width(text) <= max {
        return vec![text.to_owned()];
    }
    let chars: Vec<char> = text.chars().collect();
    let total = width(text) as i64;
    let mut best: Option<(i64, usize)> = None;
    for i in 1..chars.len() {
        let head: String = chars[..i].iter().collect();
        let tail: String = chars[i..].iter().collect();
        if width(&head) > max || width(&tail) > max {
            continue;
        }
        // 行頭に来てはいけない文字。
        if "、。，．！？!?）」』】ー…・".contains(chars[i]) {
            continue;
        }
        let mut cost = (2 * width(&head) as i64 - total).abs();
        if " 、。，．！？!?,.・".contains(chars[i - 1]) {
            cost -= 12;
        } else if "のはをにがでともへ".contains(chars[i - 1])
            && !"ゃゅょっャュョッー".contains(chars[i])
        {
            // 助詞のあと（文節の切れ目）で切れやすく。
            cost -= 9;
        }
        if best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, i));
        }
    }
    if let Some((_, i)) = best {
        return vec![
            chars[..i].iter().collect::<String>().trim_end().to_owned(),
            chars[i..]
                .iter()
                .collect::<String>()
                .trim_start()
                .to_owned(),
        ];
    }
    // 2 行に収まらない：1 行目をいっぱいに、2 行目の最後を … にする。
    let mut lines = vec![String::new(), String::new()];
    let mut line = 0;
    for c in chars {
        if width(&lines[line]) + width(&c.to_string()) > max {
            if line == 1 {
                lines[1].pop();
                lines[1].push('…');
                break;
            }
            line = 1;
        }
        lines[line].push(c);
    }
    lines
}

/// 4 つ角のきらめき。
fn sparkle(x: f32, y: f32, r: f32, opacity: f32) -> String {
    format!(
        r##"<path d="M{x} {} Q{x} {y} {} {y} Q{x} {y} {x} {} Q{x} {y} {} {y} Q{x} {y} {x} {}Z" fill="#fff" opacity="{opacity}"/>"##,
        y - r,
        x + r,
        y + r,
        x - r,
        y - r
    )
}

/// 絵文字・装飾記号を落とす（フォントに無いと空白や豆腐になるので、カードの文字には使わない）。
fn plain(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !(u >= 0x1F000
                || (0x2600..=0x27BF).contains(&u)
                || (0x2B00..=0x2BFF).contains(&u)
                || u == 0xFE0F
                || u == 0x200D)
        })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn svg(card: &Card) -> String {
    let card = &Card {
        eyebrow: plain(&card.eyebrow),
        title: plain(&card.title),
        subtitle: plain(&card.subtitle),
        footer: card.footer.clone(),
        colors: card.colors,
    };
    let (c1, c2) = card.colors;
    let title_size = if width(&card.title) <= 16 {
        96
    } else if width(&card.title) <= 24 {
        78
    } else {
        64
    };
    let max_width = (1900 / title_size).max(10);
    let lines = wrap(&card.title, max_width);
    let first_y = if lines.len() == 1 { 318 } else { 268 };
    let title: String = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            format!(
                r##"<text x="110" y="{}" font-size="{title_size}" font-weight="900" fill="#3a1d48">{}</text>"##,
                first_y + i as i32 * (title_size as i32 + 14),
                escape(line)
            )
        })
        .collect();
    let subtitle = escape(&card.subtitle.chars().take(40).collect::<String>());
    let eyebrow = escape(&card.eyebrow);
    let eyebrow_width = 40 + width(&card.eyebrow) as i32 * 15;
    let footer = escape(&card.footer.chars().take(40).collect::<String>());

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" font-family="Zen Maru Gothic, Hiragino Maru Gothic ProN, Noto Sans CJK JP, sans-serif">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient>
    <linearGradient id="logo" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff5fa2"/><stop offset="1" stop-color="#a78bfa"/></linearGradient>
  </defs>
  <rect width="{WIDTH}" height="{HEIGHT}" fill="url(#bg)"/>
  <circle cx="1120" cy="70" r="170" fill="#fff" opacity=".14"/>
  <circle cx="60" cy="600" r="140" fill="#fff" opacity=".12"/>
  {s1}{s2}{s3}{s4}
  <rect x="60" y="60" width="1080" height="510" rx="48" fill="#fff8fc"/>
  <rect x="60" y="60" width="1080" height="510" rx="48" fill="none" stroke="#fff" stroke-width="6" opacity=".7"/>
  <g transform="translate(110 112)">
    <rect width="54" height="54" rx="18" fill="url(#logo)" transform="rotate(-6 27 27)"/>
    <path d="M21 33a7 7 0 0 1 0-10l5-5a7 7 0 0 1 10 10l-2.4 2.4M33 21a7 7 0 0 1 0 10l-5 5a7 7 0 0 1-10-10l2.4-2.4" stroke="#fff" stroke-width="5" fill="none" stroke-linecap="round"/>
    <text x="74" y="40" font-size="38" font-weight="900" fill="#3a1d48">clk.jp</text>
  </g>
  <rect x="{ex}" y="114" width="{eyebrow_width}" height="50" rx="25" fill="#ffe0ee"/>
  <text x="{tx}" y="148" font-size="26" font-weight="900" fill="#ff4f9a" text-anchor="middle">{eyebrow}</text>
  {title}
  <text x="110" y="{sy}" font-size="36" font-weight="700" fill="#6a4c78">{subtitle}</text>
  <rect x="110" y="482" width="{fw}" height="52" rx="26" fill="url(#logo)"/>
  <text x="{fx}" y="517" font-size="27" font-weight="900" fill="#fff" text-anchor="middle">{footer}</text>
</svg>"##,
        s1 = sparkle(1030.0, 200.0, 26.0, 0.95),
        s2 = sparkle(1080.0, 262.0, 14.0, 0.8),
        s3 = sparkle(150.0, 40.0, 16.0, 0.85),
        s4 = sparkle(980.0, 600.0, 18.0, 0.8),
        ex = 1090 - eyebrow_width,
        tx = 1090 - eyebrow_width / 2,
        sy = (first_y + lines.len() as i32 * (title_size as i32 + 14) + 22).min(440),
        fw = (60 + width(&card.footer).min(40) as i32 * 16).min(980),
        fx = 110 + (60 + width(&card.footer).min(40) as i32 * 16).min(980) / 2,
    )
}

/// PNG にする。
pub fn png(card: &Card) -> laravel::Result<Vec<u8>> {
    let options = usvg::Options {
        fontdb: FONTS.clone(),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(&svg(card), &options)
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    let mut pixmap =
        tiny_skia::Pixmap::new(WIDTH, HEIGHT).ok_or_else(|| laravel::Error::msg("pixmap"))?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| laravel::Error::msg(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test]
    fn drops_emoji_from_card_text() {
        assert_eq!(plain("You've got a letter 💌"), "You've got a letter");
        assert_eq!(
            plain("Put anything ✦ 手紙・ボイス"),
            "Put anything 手紙・ボイス"
        );
        assert_eq!(plain("卒業式🌸"), "卒業式");
    }

    #[laravel::test]
    fn wraps_long_titles_into_two_lines() {
        assert_eq!(wrap("short", 20), ["short"]);
        assert_eq!(
            wrap("URLのうしろに、なんでも置ける。", 26),
            ["URLのうしろに、", "なんでも置ける。"]
        );
        let lines = wrap(&"あ".repeat(30), 20);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
        assert_eq!(
            wrap("パーティーのリップどっちがいい？", 26),
            ["パーティーの", "リップどっちがいい？"]
        );
    }

    #[laravel::test]
    fn renders_a_png(_app: laravel::Application) {
        let card = Card {
            eyebrow: "LETTER".into(),
            title: "手紙が届いてるよ <&>".into(),
            subtitle: "URLを知ってる人だけが読める".into(),
            footer: "clk.jp/ゆいの誕プレ".into(),
            colors: theme("letter"),
        };
        let png = png(&card).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
