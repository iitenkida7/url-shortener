//! 部屋に置けるもの（プラグイン）。
//!
//! **1 機能 = 1 プラグイン。** プラグインを足すときは次の 3 つだけ：
//!
//! 1. `src/rooms/plugins/<id>.rs` に [`Plugin`] を実装する
//! 2. `resources/views/rooms/plugins/<id>/form.html`（置くときのフォーム）と
//!    `view.html`（部屋の表示）を書く
//! 3. [`PLUGINS`] に登録し、文言を `lang/ja.json` に足す
//!
//! プラグインは DB に触らない。置くときの入力を検証して `data`（JSON）を返し、訪問者の書き込みを
//! 検証して [`NewEntry`] を返すだけ。保存・権限・開け方（タイムカプセル等）・上限・通報は
//! コントローラが共通で面倒を見る。

pub mod plugins;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::config::Shortener;
use crate::support::lang::Locale;

/// フォーム入力（キーはフィールド名、配列は `name[]`）。
pub struct Input(pub Map<String, Value>);

impl Input {
    /// 文字列フィールド。前後の空白を落とし、空なら None。
    pub fn text(&self, name: &str) -> Option<String> {
        let value = self.0.get(name)?;
        let text = match value {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => return None,
        };
        let text = text.trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    /// 配列フィールド（`name[]` でも `name` でも読む）。空の要素は落とす。
    pub fn list(&self, name: &str) -> Vec<String> {
        let value = self
            .0
            .get(&format!("{name}[]"))
            .or_else(|| self.0.get(name));
        match value {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
                .filter(|s| !s.is_empty())
                .collect(),
            Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_owned()],
            _ => Vec::new(),
        }
    }

    pub fn flag(&self, name: &str) -> bool {
        matches!(
            self.text(name).as_deref(),
            Some("1" | "on" | "true" | "yes")
        )
    }

    pub fn number(&self, name: &str) -> Option<i64> {
        self.text(name)?.parse().ok()
    }
}

pub struct Ctx<'a> {
    pub settings: &'a Shortener,
    pub locale: Locale,
}

/// 置いた結果。
pub struct Placed {
    /// プラグイン固有の設定（`rooms.data`）。
    pub data: Value,
    /// URL プラグインのときだけ：転送先とホスト。
    pub redirect: Option<(String, String)>,
}

impl Placed {
    pub fn data(data: Value) -> Self {
        Self {
            data,
            redirect: None,
        }
    }
}

/// 書き込みの検証に使える部屋の状況。
pub struct EntryCtx {
    /// `value` ごとの件数（くじの残り枚数など）。
    pub counts: Vec<i64>,
    pub entry_count: u64,
}

/// 訪問者の書き込み（寄せ書きの 1 行、投票など）。
#[derive(Default)]
pub struct NewEntry {
    pub name: Option<String>,
    pub body: Option<String>,
    pub value: Option<i64>,
    pub sticker: Option<String>,
}

/// 部屋に置けるもの。エラーはすべて翻訳キー（英語の原文）。
pub trait Plugin: Sync {
    /// URL・テンプレート・DB で使う ID（`[a-z_]+`）。
    fn id(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    /// 名前（翻訳キー）。
    fn name(&self) -> &'static str;
    /// 一言説明（翻訳キー）。
    fn tagline(&self) -> &'static str;
    /// トップの「なにする？」に出す、やりたいこと（翻訳キー。例：Write a letter）。
    fn action(&self) -> &'static str;

    /// 新しく置けるか。`false` は引退したプラグイン（置いてある部屋は今までどおり表示する）。
    fn listed(&self) -> bool {
        true
    }

    /// 開け方（タイムカプセル・一度きり・合言葉）を付けられるか。
    fn gated(&self) -> bool {
        true
    }

    /// 置くときの入力を検証する。
    fn place(&self, input: &Input, ctx: &Ctx) -> Result<Placed, &'static str>;

    /// 訪問者が書き込めるか（寄せ書き・投票など）。
    fn accepts_entries(&self) -> bool {
        false
    }
    /// 1 人 1 回までか。
    fn one_entry_per_visitor(&self) -> bool {
        true
    }
    /// 書き込みの上限数。
    fn max_entries(&self) -> u64 {
        300
    }
    /// 持ち主が締め切れるか。
    fn closable(&self) -> bool {
        self.accepts_entries()
    }
    /// 書き込みの一覧を持ち主以外にも見せるか（質問箱などは持ち主だけ）。
    fn entries_public(&self) -> bool {
        true
    }
    /// 同じ人の 2 回目以降の書き込みを、新しい行ではなく `value` の加算にする（クラッカーの連打など）。
    fn accumulates(&self) -> bool {
        false
    }
    /// 訪問者の書き込みを検証する。
    fn entry(
        &self,
        _data: &Value,
        _input: &Input,
        _ctx: &EntryCtx,
    ) -> Result<NewEntry, &'static str> {
        Err("This room doesn't take entries.")
    }
}

/// 登録されているプラグイン。並び順がそのまま「置く」画面の並び順になる。
pub static PLUGINS: &[&dyn Plugin] = &[
    &plugins::letter::Letter,
    &plugins::affinity::Affinity,
    &plugins::voice::Voice,
    &plugins::quiz::Quiz,
    &plugins::guestbook::Guestbook,
    &plugins::poll::Poll,
    &plugins::amida::Amida,
    &plugins::cracker::Cracker,
    &plugins::countdown::Countdown,
    &plugins::musicbox::MusicBox,
    &plugins::url::Url,
    // 引退（あみだくじに統合）。置いてある部屋の表示と書き込みのためだけに残す。
    &plugins::lottery::Lottery,
    &plugins::omikuji::Omikuji,
];

pub fn find(id: &str) -> Option<&'static dyn Plugin> {
    PLUGINS.iter().copied().find(|p| p.id() == id)
}

/// 新しく置けるプラグイン。
pub fn find_listed(id: &str) -> Option<&'static dyn Plugin> {
    find(id).filter(|p| p.listed())
}

/// テンプレート向けのプラグイン情報。
#[derive(Serialize)]
pub struct PluginInfo {
    pub id: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    pub tagline: &'static str,
    pub action: &'static str,
    pub gated: bool,
    pub accepts_entries: bool,
    pub closable: bool,
    pub entries_public: bool,
}

impl From<&dyn Plugin> for PluginInfo {
    fn from(p: &dyn Plugin) -> Self {
        Self {
            id: p.id(),
            icon: p.icon(),
            name: p.name(),
            tagline: p.tagline(),
            action: p.action(),
            gated: p.gated(),
            accepts_entries: p.accepts_entries(),
            closable: p.closable(),
            entries_public: p.entries_public(),
        }
    }
}

pub fn catalog() -> Vec<PluginInfo> {
    PLUGINS
        .iter()
        .filter(|p| p.listed())
        .map(|p| PluginInfo::from(*p))
        .collect()
}

/// 部屋の名前から、置くものを 3 つおすすめする（言葉にふくまれるキーワードで決める）。
pub fn suggest(code: &str) -> [&'static str; 3] {
    let code = code.to_lowercase();
    const RULES: &[(&[&str], [&str; 3])] = &[
        (
            &["誕", "birthday", "bday", "おめでと", "祝", "congrats"],
            ["guestbook", "cracker", "letter"],
        ),
        (
            &["卒業", "寄せ書き", "ありがと", "thank", "送別", "引退"],
            ["guestbook", "letter", "countdown"],
        ),
        (
            &[
                "打ち上げ",
                "どっち",
                "which",
                "vote",
                "投票",
                "決め",
                "席",
                "おごり",
                "party",
            ],
            ["poll", "amida", "guestbook"],
        ),
        (
            &[
                "くじ",
                "抽選",
                "lottery",
                "罰ゲーム",
                "当番",
                "あみだ",
                "amida",
            ],
            ["amida", "poll", "guestbook"],
        ),
        (
            &["占", "運勢", "おみくじ", "fortune", "相性", "love"],
            ["amida", "affinity", "quiz"],
        ),
        (
            &["クイズ", "quiz", "わたしのこと", "私のこと", "知ってる"],
            ["quiz", "affinity", "poll"],
        ),
        (
            &[
                "まで",
                "カウント",
                "countdown",
                "ライブ",
                "live",
                "受験",
                "テスト",
                "旅行",
            ],
            ["countdown", "guestbook", "poll"],
        ),
        (
            &[
                "秘密",
                "ひみつ",
                "secret",
                "告白",
                "好き",
                "手紙",
                "letter",
                "へ",
            ],
            ["letter", "voice", "musicbox"],
        ),
        (
            &[
                "声",
                "ボイス",
                "voice",
                "歌",
                "曲",
                "song",
                "music",
                "メロディ",
            ],
            ["voice", "musicbox", "letter"],
        ),
    ];
    RULES
        .iter()
        .find(|(words, _)| words.iter().any(|w| code.contains(w)))
        .map_or(["letter", "poll", "guestbook"], |(_, ids)| *ids)
}

/// おすすめ順に並べたカタログ（おすすめ 3 つが先頭）。
pub fn catalog_for(code: &str) -> Vec<PluginInfo> {
    let picks = suggest(code);
    let mut list = catalog();
    list.sort_by_key(|p| {
        picks
            .iter()
            .position(|id| *id == p.id)
            .unwrap_or(picks.len())
    });
    list
}

#[cfg(test)]
mod suggest_tests {
    use super::*;

    #[test]
    fn suggests_by_words_in_the_room_name() {
        assert_eq!(suggest("2年B組の打ち上げ"), ["poll", "amida", "guestbook"]);
        assert_eq!(suggest("ゆいの誕プレ"), ["guestbook", "cracker", "letter"]);
        assert_eq!(suggest("xyz"), ["letter", "poll", "guestbook"]);
        let ids: Vec<_> = catalog_for("卒業式").iter().map(|p| p.id).collect();
        assert_eq!(&ids[..3], ["guestbook", "letter", "countdown"]);
        assert_eq!(ids.len(), PLUGINS.iter().filter(|p| p.listed()).count());
        assert!(!ids.contains(&"lottery") && !ids.contains(&"omikuji"));
    }
}
