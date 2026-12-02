//! 部屋（`clk.jp/好きな言葉`）。保存・権限・開け方・上限・通報はここで共通に扱い、
//! 中身の検証はプラグイン（`crate::rooms`）に任せる。

use laravel::axum::http::{StatusCode, header};
use laravel::config::Section;
use laravel::db;
use laravel::http::{Redirect, Request, Response};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::session::Session;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use laravel::view::{data, view};
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::Shortener;
use crate::http::controllers::links::{gone, record_click};
use crate::http::resources::LinkResource;
use crate::models::{EMPTY, KIND_ROOM, Link, Report, Room, RoomEntry, RoomOpen};
use crate::rooms::{self, Ctx, EntryCtx, Input, Plugin, PluginInfo};
use crate::support::lang::{Locale, translate};
use crate::support::rooms::{
    self as rules, Gate, MAX_ENTRIES, REPORTS_TO_HIDE, STICKERS, check_opens_at, check_stickers,
    check_text, secret_hash,
};
use crate::support::{abuse, analytics};

/// フォーム入力。フィールドはプラグインごとに違うので、値は `f[名前]`、配列は `l[名前][]` で送る。
#[derive(Deserialize, laravel::validation::Validate)]
#[validate(anyone)]
pub struct FormInput {
    // 空欄はフレームワークが null にするので Option で受ける。
    #[serde(default)]
    pub f: HashMap<String, Option<String>>,
    #[serde(default)]
    pub l: HashMap<String, Vec<Option<String>>>,
}

impl FormInput {
    fn into_input(self) -> Input {
        let mut map = Map::new();
        for (key, value) in self.f {
            if let Some(value) = value {
                map.insert(key, Value::String(value));
            }
        }
        for (key, values) in self.l {
            map.insert(
                key,
                Value::Array(values.into_iter().flatten().map(Value::String).collect()),
            );
        }
        Input(map)
    }
}

fn locale_of(request: &Request) -> Locale {
    Locale::from_accept_language(request.header(header::ACCEPT_LANGUAGE))
}

/// パスに使える文字（RFC 3986 の unreserved）以外をエンコードする。
const PATH_SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// `/{code}` の Location 用（日本語などをパーセントエンコード）。
pub fn path_of(code: &str) -> String {
    format!(
        "/{}",
        percent_encoding::utf8_percent_encode(code, PATH_SEGMENT)
    )
}

/// 部屋のリンクを探す。
async fn room_link(code: &str) -> laravel::Result<Option<(Link, Room)>> {
    let Some(link) = Link::find_by_code(code).await?.filter(Link::is_room) else {
        return Ok(None);
    };
    Ok(Room::for_link(&link).await?.map(|room| (link, room)))
}

// ---------------------------------------------------------------------------
// 表示
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct EntryView {
    name: Option<String>,
    body: Option<String>,
    value: Option<i64>,
    sticker: Option<String>,
    mine: bool,
    created_at: Timestamp,
}

impl EntryView {
    fn of(entry: &RoomEntry, visitor: &str) -> Self {
        Self {
            mine: entry.author == visitor,
            name: entry.name.clone(),
            body: entry.body.clone(),
            value: entry.value,
            sticker: entry.sticker.clone(),
            created_at: entry.created_at,
        }
    }
}

/// 部屋の書き込み（寄せ書き・投票など）を、表示に使う形にまとめたもの。
#[derive(Default)]
struct Entries {
    /// 見せてよい書き込み（持ち主だけに見せるプラグインでは、持ち主以外は空）。
    entries: Vec<EntryView>,
    /// 自分の書き込み。
    my_entries: Vec<EntryView>,
    /// 自分の最初の書き込みの値（投票した選択肢など）。
    my_entry: Option<Option<i64>>,
    has_entry: bool,
    /// 値ごとの件数（投票の集計・くじの残りなど）。
    counts: Vec<i64>,
    value_sum: i64,
    entry_count: usize,
}

impl Entries {
    async fn load(room: &Room, visitor: &str, show_all: bool) -> laravel::Result<Self> {
        let rows: Vec<RoomEntry> = RoomEntry::query()
            .filter(RoomEntry::room_id.eq(room.id))
            .latest(RoomEntry::id)
            .limit(500)
            .get()
            .await?;
        let mine: Vec<&RoomEntry> = rows.iter().filter(|e| e.author == visitor).collect();
        Ok(Self {
            my_entry: mine.first().map(|e| e.value),
            has_entry: !mine.is_empty(),
            my_entries: mine.iter().map(|e| EntryView::of(e, visitor)).collect(),
            counts: value_counts(&rows),
            value_sum: rows.iter().filter_map(|e| e.value).sum(),
            entry_count: rows.len(),
            entries: if show_all {
                rows.iter().map(|e| EntryView::of(e, visitor)).collect()
            } else {
                Vec::new()
            },
        })
    }
}

/// 存在しないコード：bot 以外の最初のアクセスで部屋を作り、その人を持ち主にする。
pub async fn show_new(
    settings: &Shortener,
    session: &Session,
    code: &str,
    request: &Request,
) -> laravel::Result<Response> {
    let visitor = rules::visitor(session);
    let user_agent = request.header(header::USER_AGENT).unwrap_or_default();
    let ip_hash = abuse::fingerprint(&request.ip().to_string());

    if !analytics::classify(user_agent).is_bot && rules::claim_allowed(&ip_hash).await? {
        let created = create!(Link {
            code: code,
            url: "",
            host: "",
            creator: ip_hash.clone(),
            kind: KIND_ROOM,
        })
        .await;
        let link = match created {
            Ok(link) => Some(link),
            // 同時に開かれた：先に作られた方を使う。
            Err(_) => Link::find_by_code(code).await?,
        };
        if let Some(link) = link {
            if Room::for_link(&link).await?.is_none() {
                create!(Room {
                    link: &link,
                    plugin: EMPTY,
                    owner: visitor.clone(),
                    claimed_at: laravel::now().timestamp()
                })
                .await?;
            }
            return show(settings, session, link, request).await;
        }
    }

    // bot・上限超え：作らずに「空いてる」とだけ見せる（ブラウザで開けば作れる）。
    let code = code.to_owned();
    let short_url = Shortener::short_url(&code);
    let path = path_of(&code);
    let state = "unclaimed";
    render(
        view("rooms.show", data! { code, short_url, path, state }),
        StatusCode::OK,
    )
}

pub async fn show(
    settings: &Shortener,
    session: &Session,
    mut link: Link,
    request: &Request,
) -> laravel::Result<Response> {
    if !link.is_active {
        return Ok(gone());
    }
    let Some(mut room) = Room::for_link(&link).await? else {
        return Err(laravel::abort(404));
    };
    let visitor = rules::visitor(session);
    let user_agent = request.header(header::USER_AGENT).unwrap_or_default();

    // 空き部屋の確保期限切れ：次に開いた人のものになる。
    if room.claim_expired() && room.owner != visitor && !analytics::classify(user_agent).is_bot {
        let now = laravel::now().timestamp();
        let id = room.id;
        update!(room {
            owner: visitor.clone(),
            claimed_at: now
        })
        .await?;
        room = Room::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    }

    // 足あとは持ち主以外の訪問だけ。
    let is_owner = rules::is_owner(&room, &visitor);
    if !is_owner && let Err(error) = record_click(settings, &mut link, request).await {
        laravel::report(error);
    }

    let code = link.code.clone();
    let plugin = rooms::find(&room.plugin);

    // 開け方の付いていない URL はそのまま転送（SNS の OGP も転送先のものになる）。
    // 持ち主は自分の部屋の中身をいつでも見られる（一度きりも消費しない）。
    let gate = if plugin.is_some_and(Plugin::gated) && !is_owner {
        rules::gate(&room, &visitor, session, &code).await?
    } else {
        None
    };
    if room.plugin == "url" && gate.is_none() {
        return super::links::redirect_response(&link.url);
    }

    let state = if room.is_empty() {
        if is_owner { "place" } else { "taken" }
    } else {
        "placed"
    };

    let Entries {
        entries,
        my_entries,
        my_entry,
        has_entry,
        counts,
        value_sum,
        entry_count,
    } = if plugin.is_some_and(Plugin::accepts_entries) && gate.is_none() {
        let show_all = plugin.is_some_and(Plugin::entries_public) || is_owner;
        Entries::load(&room, &visitor, show_all).await?
    } else {
        Entries::default()
    };
    // 訪問者・部屋・日付（表示タイムゾーン）で決まる数。おみくじなど「1 日 1 回」の結果に使う。
    let today = laravel::now()
        .timestamp()
        .to_zoned_datetime(settings.zone())
        .date()
        .to_string();
    let daily_seed = u32::from_str_radix(
        &abuse::fingerprint(&format!("{visitor}|{}|{today}", room.id))[..8],
        16,
    )
    .unwrap_or(0);
    let data = room.data_json();
    let stickers = room.sticker_list();
    let plugin = plugin.map(PluginInfo::from);
    let catalog = rooms::catalog_for(&code);
    let sticker_choices = STICKERS;
    let footprints = link.clicks;
    let short_url = Shortener::short_url(&code);
    let path = path_of(&code);
    let closed = room.closed_at.is_some();
    let opens_at = room.opens_at;
    let hint = room.hint.clone();
    let has_secret = room.secret.is_some();
    let open_limit = room.open_limit;
    let opens_left = match open_limit {
        Some(limit) => Some(
            u64::try_from(limit)
                .unwrap_or(0)
                .saturating_sub(rules::opens(&room).await?),
        ),
        None => None,
    };
    let locked_at = room.locked_at;
    let claimed_until = room
        .claimed_at
        .checked_add(laravel::time::SignedDuration::from_hours(
            crate::models::CLAIM_HOURS,
        ))
        .ok();
    let destination = (room.plugin == "url").then(|| link.url.clone());
    let link = LinkResource::from(link);
    let tz = settings.timezone.clone();

    render(
        view(
            "rooms.show",
            data! {
                code, short_url, path, state, is_owner, gate, data, stickers, entries, entry_count, my_entry,
                has_entry, counts, value_sum, my_entries, daily_seed, closed, opens_at, hint, has_secret, open_limit, opens_left, locked_at, claimed_until,
                footprints, destination, tz, catalog, sticker_choices, link, plugin,
            },
        ),
        StatusCode::OK,
    )
}

fn render(view: laravel::view::View, status: StatusCode) -> laravel::Result<Response> {
    let mut response = view.into_response();
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "private, no-store".parse()?);
    response
        .headers_mut()
        .insert("x-robots-tag", "noindex".parse()?);
    Ok(response)
}

/// トップの「clk.jp/[____]」から部屋へ。
#[derive(Deserialize)]
pub struct GoQuery {
    #[serde(default)]
    code: String,
}

pub async fn go(
    laravel::axum::extract::Query(query): laravel::axum::extract::Query<GoQuery>,
) -> Redirect {
    let code = query.code.trim().trim_start_matches('/').to_owned();
    if code.is_empty() || !rules::valid_code(&code) {
        return Redirect::to("/#rooms");
    }
    Redirect::to(path_of(&code))
}

// ---------------------------------------------------------------------------
// 操作
// ---------------------------------------------------------------------------

fn back(code: &str) -> Redirect {
    Redirect::to(path_of(code))
}

/// 置く（持ち主だけ、空き部屋のときだけ）。置いたら書き換えられない。
pub async fn place(
    settings: Section<Shortener>,
    session: Session,
    Params(code): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = locale_of(&request);
    let ip_hash = abuse::fingerprint(&request.ip().to_string());
    let form: FormInput = request.validate().await?;
    let input = form.into_input();
    let t = |key: &str| translate(locale, key);

    let Some((mut link, room)) = room_link(&code).await? else {
        return Err(laravel::abort(404));
    };
    let visitor = rules::visitor(&session);
    if !room.is_empty() {
        invalid!(plugin => t("Something is already in this room. It can't be changed."));
    }
    if !rules::is_owner(&room, &visitor) {
        invalid!(plugin => t("Only the person who found this room first can place something."));
    }
    let placement = validate_placement(&settings, &input, locale, &ip_hash).await?;
    if !write_placement(&mut link, &room, placement).await? {
        invalid!(plugin => t("Something is already in this room. It can't be changed."));
    }

    session.flash("placed", true);
    Ok(back(&code))
}

/// 検証済みの「置くもの」。
pub struct Placement {
    plugin: &'static dyn rooms::Plugin,
    data: String,
    redirect: Option<(String, String)>,
    stickers: Option<String>,
    opens_at: Option<Timestamp>,
    open_limit: Option<i64>,
    secret: Option<String>,
    hint: Option<String>,
}

/// 置く内容（プラグイン・ステッカー・開け方）を検証する。DB には書かない。
async fn validate_placement(
    settings: &Shortener,
    input: &Input,
    locale: Locale,
    ip_hash: &str,
) -> laravel::Result<Placement> {
    let t = |key: &str| translate(locale, key);
    let Some(plugin) = input.text("plugin").and_then(|id| rooms::find_listed(&id)) else {
        invalid!(plugin => t("Choose what to place."));
    };
    let ctx = Ctx { settings, locale };
    let placed = match plugin.place(input, &ctx) {
        Ok(placed) => placed,
        Err(message) => invalid!(plugin => t(message)),
    };
    let stickers = match check_stickers(&input.list("stickers")) {
        Ok(s) => s,
        Err(message) => invalid!(plugin => t(message)),
    };

    // 開け方（プラグインが対応しているときだけ）。
    let (mut opens_at, mut open_limit, mut secret, mut hint) = (None, None, None, None);
    if plugin.gated() {
        opens_at = match check_opens_at(input.text("opens_at").as_deref(), settings) {
            Ok(at) => at,
            Err(message) => invalid!(opens_at => t(message)),
        };
        // 誰が見られるか：誰でも（既定）か、先着 N 人。`once` は旧フォーム（先着 1 人）。
        open_limit = if input.text("who").as_deref() == Some("first") {
            match input.number("open_limit") {
                Some(n) if (1..=rules::MAX_OPEN_LIMIT).contains(&n) => Some(n),
                _ => invalid!(open_limit => t("Choose how many people (1–100).")),
            }
        } else if input.flag("once") {
            Some(1)
        } else {
            None
        };
        if let Some(answer) = input.text("secret") {
            if answer.chars().count() > rules::MAX_SECRET_CHARS {
                invalid!(secret => t("That's too long."));
            }
            secret = Some(secret_hash(&answer));
            hint = match check_text(input.text("hint").as_deref(), rules::MAX_HINT_CHARS, false) {
                Ok(h) => h,
                Err(message) => invalid!(secret => t(message)),
            };
        }
    }

    if placed.redirect.is_some()
        && let Some(message) = abuse::creation_limit(settings, ip_hash).await?
    {
        invalid!(plugin => t(message));
    }

    Ok(Placement {
        plugin,
        data: placed.data.to_string(),
        redirect: placed.redirect,
        stickers,
        opens_at,
        open_limit,
        secret,
        hint,
    })
}

/// 検証済みの内容を空き部屋に書き込む。部屋がもう空でなければ何もせず `false`
/// （二重送信や同時の送信で、置いたものが上書きされないように）。
async fn write_placement(
    link: &mut Link,
    room: &Room,
    placement: Placement,
) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();
    let written = update!(Room::query().filter(Room::id.eq(room.id) & Room::plugin.eq(EMPTY)) {
        plugin: placement.plugin.id(),
        data: Some(placement.data),
        stickers: placement.stickers,
        opens_at: placement.opens_at,
        open_limit: placement.open_limit,
        secret: placement.secret,
        hint: placement.hint,
        locked_at: Some(now),
    })
    .await?;
    if written == 0 {
        return Ok(false);
    }
    if let Some((url, host)) = placement.redirect {
        update!(link {
            url: url,
            host: host
        })
        .await?;
    }
    Ok(true)
}

// ---------------------------------------------------------------------------
// やりたいことから始める：中身をつくって、最後に URL の言葉を決める
// ---------------------------------------------------------------------------

/// `/new/{plugin}`：そのプラグインの中身と URL の言葉を入れる画面。
pub async fn new_room(
    session: Session,
    Params(id): Params<String>,
) -> laravel::Result<laravel::view::View> {
    let Some(plugin) = rooms::find_listed(&id) else {
        return Err(laravel::abort(404));
    };
    // 持ち主の印（訪問者トークン）を、つくる前から用意しておく。
    rules::visitor(&session);
    let p = PluginInfo::from(plugin);
    let sticker_choices = STICKERS;
    let catalog = rooms::catalog();
    Ok(view("rooms.new", data! { p, sticker_choices, catalog }))
}

/// 入力された言葉（`clk.jp/` や `/` が付いていても可）。空なら None。
fn wanted_code(input: &Input) -> Option<String> {
    normalize_code(&input.text("code")?)
}

/// 入力された言葉から `https://clk.jp/` などを外す。空なら None。
fn normalize_code(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let raw = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .unwrap_or(raw);
    let raw = raw
        .strip_prefix("clk.jp")
        .unwrap_or(raw)
        .trim_start_matches('/');
    (!raw.is_empty()).then(|| raw.to_owned())
}

/// 言葉が使えるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    /// まだ誰も使っていない（期限切れの空き部屋も含む）。
    Free,
    /// 自分が確保した空き部屋。
    Yours,
    /// もう使われている（中身がある、誰かが確保中、短縮 URL）。
    Taken,
}

pub async fn availability(code: &str, visitor: &str) -> laravel::Result<Availability> {
    Ok(match room_link(code).await? {
        None if Link::find_by_code(code).await?.is_none() => Availability::Free,
        None => Availability::Taken,
        Some((_, room)) if room.is_empty() && rules::is_owner(&room, visitor) => {
            Availability::Yours
        }
        Some((_, room)) if room.is_empty() && room.claim_expired() => Availability::Free,
        Some(_) => Availability::Taken,
    })
}

#[derive(Deserialize)]
pub struct CheckQuery {
    /// 部屋をつくる画面（`f[code]`）と、トップの「部屋をのぞく」（`code`）の両方から来る。
    #[serde(rename = "f[code]", default)]
    form_code: String,
    #[serde(default)]
    code: String,
    /// `peek`：トップの「部屋をのぞく」（埋まっていても中を見られる）。
    #[serde(default)]
    ctx: String,
}

/// `GET /check`：言葉が空いているかを入力中に返す（htmx で差し替える小さな HTML）。
pub async fn check(
    session: Session,
    laravel::axum::extract::Query(query): laravel::axum::extract::Query<CheckQuery>,
) -> laravel::Result<laravel::view::View> {
    let raw = if query.form_code.is_empty() {
        query.code
    } else {
        query.form_code
    };
    let code = normalize_code(&raw);
    let status = match &code {
        None => "blank",
        Some(code) if !rules::valid_code(code) => "invalid",
        Some(code) => match availability(code, &rules::visitor(&session)).await? {
            Availability::Free => "free",
            Availability::Yours => "yours",
            Availability::Taken => "taken",
        },
    };
    let code = code.unwrap_or_default();
    let peek = query.ctx == "peek";
    Ok(view(
        "rooms.partials.code_status",
        data! { status, code, peek },
    ))
}

/// `POST /new/{plugin}`：中身を検証してから部屋をつくり、置いて鍵をかける。
pub async fn create_room(
    settings: Section<Shortener>,
    session: Session,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = locale_of(&request);
    let ip_hash = abuse::fingerprint(&request.ip().to_string());
    let form: FormInput = request.validate().await?;
    let mut input = form.into_input();
    let t = |key: &str| translate(locale, key);
    if rooms::find_listed(&id).is_none() {
        return Err(laravel::abort(404));
    }
    input.0.insert("plugin".to_owned(), Value::String(id));
    let visitor = rules::visitor(&session);

    // 言葉：指定があればそれ、なければランダム。
    let code = match wanted_code(&input) {
        Some(code) if rules::valid_code(&code) => code,
        Some(_) => invalid!(code => t("Use letters, numbers, - _ or . (up to 32 characters).")),
        None => Link::generate_code().await?,
    };

    if availability(&code, &visitor).await? == Availability::Taken {
        invalid!(code => t("That word is already taken. Try another one!"));
    }
    let existing = room_link(&code).await?;

    // 中身を全部検証してから部屋をつくる（入力ミスで空き部屋を残さない）。
    let placement = validate_placement(&settings, &input, locale, &ip_hash).await?;

    // リンク・部屋・中身はまとめて書く。途中で失敗したら全部なかったことにする（空き部屋を残さない）。
    if existing.is_none() && !rules::claim_allowed(&ip_hash).await? {
        invalid!(code => t("You're making rooms too fast. Please wait a bit."));
    }
    let placed = db::transaction(async |_| {
        let (mut link, room) = if let Some((link, mut room)) = existing {
            let now = laravel::now().timestamp();
            update!(room {
                owner: visitor.clone(),
                claimed_at: now
            })
            .await?;
            (link, room)
        } else {
            let Ok(link) = create!(Link {
                code: code.clone(),
                url: "",
                host: "",
                creator: ip_hash.clone(),
                kind: KIND_ROOM
            })
            .await
            else {
                return Ok(false);
            };
            let room = create!(Room {
                link: &link,
                plugin: EMPTY,
                owner: visitor.clone(),
                claimed_at: laravel::now().timestamp()
            })
            .await?;
            (link, room)
        };
        write_placement(&mut link, &room, placement).await
    })
    .await?;
    if !placed {
        invalid!(code => t("That word is already taken. Try another one!"));
    }

    session.flash("placed", true);
    Ok(back(&code))
}

/// 訪問者の書き込み（寄せ書き・投票など）。
pub async fn entry(
    session: Session,
    Params(code): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = locale_of(&request);
    let ip_hash = abuse::fingerprint(&request.ip().to_string());
    let form: FormInput = request.validate().await?;
    let input = form.into_input();
    let t = |key: &str| translate(locale, key);

    let Some((link, room)) = room_link(&code).await? else {
        return Err(laravel::abort(404));
    };
    if !link.is_active {
        return Err(laravel::abort(410));
    }
    let Some(plugin) = rooms::find(&room.plugin).filter(|p| p.accepts_entries()) else {
        return Err(laravel::abort(404));
    };
    let visitor = rules::visitor(&session);
    if plugin.gated()
        && rules::gate(&room, &visitor, &session, &code)
            .await?
            .is_some()
    {
        return Ok(back(&code));
    }
    if room.closed_at.is_some() {
        invalid!(entry => t("This room is closed."));
    }
    // 連打型（クラッカー）は回数が多いので上限を広げる。
    let per_hour = if plugin.accumulates() { 1200 } else { 120 };
    if !rules::action_allowed("entry", &ip_hash, per_hour).await? {
        invalid!(entry => t("Too many posts. Please wait a bit."));
    }
    let all: Vec<RoomEntry> = RoomEntry::query()
        .filter(RoomEntry::room_id.eq(room.id))
        .get()
        .await?;
    let mine = all.iter().find(|e| e.author == visitor).cloned();
    if plugin.one_entry_per_visitor() && !plugin.accumulates() && mine.is_some() {
        invalid!(entry => t("You've already done this here."));
    }
    if mine.is_none() && all.len() as u64 >= plugin.max_entries().min(MAX_ENTRIES) {
        invalid!(entry => t("This room is full."));
    }
    let ctx = EntryCtx {
        counts: value_counts(&all),
        entry_count: all.len() as u64,
    };

    let new = match plugin.entry(&room.data_json(), &input, &ctx) {
        Ok(new) => new,
        Err(message) => invalid!(entry => t(message)),
    };
    // 加算型（クラッカーの連打など）：2 回目以降は自分の行に足す。
    if plugin.accumulates()
        && let Some(mut mine) = mine
    {
        let total = mine
            .value
            .unwrap_or(0)
            .saturating_add(new.value.unwrap_or(0));
        let name = mine.name.clone().or(new.name);
        update!(mine {
            value: Some(total),
            name: name
        })
        .await?;
        return Ok(back(&code));
    }
    create!(RoomEntry {
        room: &room,
        author: visitor,
        name: new.name,
        body: new.body,
        value: new.value,
        sticker: new.sticker,
    })
    .await?;
    Ok(back(&code))
}

/// 先着 N 人：開封ボタン。N 人を超えた分は記録しない。
pub async fn open(session: Session, Params(code): Params<String>) -> laravel::Result<Redirect> {
    let Some((_, room)) = room_link(&code).await? else {
        return Err(laravel::abort(404));
    };
    record_open(&room, &rules::visitor(&session), &session, &code).await?;
    Ok(back(&code))
}

/// 枠が残っていれば開けた人として記録する。同時に押されたら、先に記録された N 人だけを残す。
async fn record_open(
    room: &Room,
    visitor: &str,
    session: &Session,
    code: &str,
) -> laravel::Result<()> {
    let Some(limit) = room.open_limit else {
        return Ok(());
    };
    if !matches!(
        rules::gate(room, visitor, session, code).await?,
        Some(Gate::Unopened)
    ) {
        return Ok(());
    }
    if create!(RoomOpen {
        room_id: room.id,
        visitor: visitor.to_owned()
    })
    .await
    .is_err()
    {
        return Ok(());
    }
    let first: Vec<RoomOpen> = RoomOpen::query()
        .filter(RoomOpen::room_id.eq(room.id))
        .oldest(RoomOpen::id)
        .limit(u64::try_from(limit).unwrap_or(0))
        .get()
        .await?;
    if !first.iter().any(|o| o.visitor == visitor) {
        RoomOpen::query()
            .filter(RoomOpen::room_id.eq(room.id) & RoomOpen::visitor.eq(visitor.to_owned()))
            .delete()
            .await?;
    }
    Ok(())
}

/// 合言葉。
pub async fn unlock(
    session: Session,
    Params(code): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let locale = locale_of(&request);
    let ip_hash = abuse::fingerprint(&request.ip().to_string());
    let form: FormInput = request.validate().await?;
    let input = form.into_input();
    let Some((_, room)) = room_link(&code).await? else {
        return Err(laravel::abort(404));
    };
    if !rules::action_allowed("unlock", &format!("{ip_hash}:{}", room.id), 20).await? {
        invalid!(answer => translate(locale, "Too many tries. Please wait a bit."));
    }
    let answer = input.text("answer").unwrap_or_default();
    if room.secret.as_deref() == Some(secret_hash(&answer).as_str()) {
        rules::remember_unlocked(&session, &code);
        // 先着 N 人の部屋なら、合言葉が合った時点で開けたことにする（もう一度押させない）。
        record_open(&room, &rules::visitor(&session), &session, &code).await?;
        Ok(back(&code))
    } else {
        invalid!(answer => translate(locale, "That's not it. Try again!"));
    }
}

/// 持ち主が書き込みを締め切る。
pub async fn close(session: Session, Params(code): Params<String>) -> laravel::Result<Redirect> {
    let Some((_, mut room)) = room_link(&code).await? else {
        return Err(laravel::abort(404));
    };
    let closable = rooms::find(&room.plugin).is_some_and(Plugin::closable);
    if closable && rules::is_owner(&room, &rules::visitor(&session)) && room.closed_at.is_none() {
        let now = laravel::now().timestamp();
        update!(room {
            closed_at: Some(now)
        })
        .await?;
    }
    Ok(back(&code))
}

/// 通報。3 人から通報されたら自動で非公開にする（運営が `links:unblock` で戻せる）。
pub async fn report(session: Session, Params(code): Params<String>) -> laravel::Result<Redirect> {
    let Some((mut link, _)) = room_link(&code).await? else {
        return Err(laravel::abort(404));
    };
    let reporter = rules::visitor(&session);
    let already = Report::query()
        .filter(Report::link_id.eq(link.id) & Report::reporter.eq(reporter.clone()))
        .exists()
        .await?;
    if !already {
        create!(Report {
            link_id: link.id,
            reporter: reporter
        })
        .await?;
        let reports = Report::query()
            .filter(Report::link_id.eq(link.id))
            .count()
            .await?;
        if reports >= REPORTS_TO_HIDE {
            update!(link { is_active: false }).await?;
        }
    }
    session.flash("reported", true);
    Ok(back(&code))
}

/// `/{code}+`：持ち主には解析、それ以外は部屋へ。
pub async fn stats_or_room(
    settings: &Shortener,
    session: &Session,
    link: &Link,
    locale: Locale,
) -> laravel::Result<Response> {
    let Some(room) = Room::for_link(link).await? else {
        return Err(laravel::abort(404));
    };
    if room.plugin == "url" || rules::is_owner(&room, &rules::visitor(session)) {
        return super::stats::show(settings, locale, &link.code).await;
    }
    Ok(back(&link.code).into_response())
}

/// `value` ごとの件数（0〜63）。
fn value_counts(entries: &[RoomEntry]) -> Vec<i64> {
    let mut counts: Vec<i64> = Vec::new();
    for entry in entries {
        // 選択肢の番号として使う値（0〜63）だけを数える。
        if let Some(v) = entry
            .value
            .and_then(|v| usize::try_from(v).ok())
            .filter(|v| *v < 64)
        {
            if counts.len() <= v {
                counts.resize(v + 1, 0);
            }
            counts[v] += 1;
        }
    }
    counts
}
