//! SQLite を使った URL 短縮サービス（Laravel for Rust 製）。
//!
//! - `GET  /`                   … 短縮フォーム（`PUBLIC_SHORTEN=true` のとき）
//! - `GET  /{code}`             … 元の URL へリダイレクトし、クリックを記録
//! - `GET  /admin`              … 管理画面（`ADMIN_PASSWORD` でログイン）

use std::collections::BTreeMap;
use std::process::ExitCode;

use laravel::axum::extract::Query;
use laravel::config::Section;
use laravel::http::{Next, Redirect, Request, Response, middleware};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::time::Timestamp;
use laravel::validation::{Valid, invalid};
use laravel::view::{View, data, view};
use rand::Rng;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// 設定
// ---------------------------------------------------------------------------

/// `.env` から読み込むアプリ固有の設定。
pub struct Settings {
    admin_password: String,
    public_shorten: bool,
    timezone: String,
}

impl Settings {
    fn zone(&self) -> laravel::time::tz::TimeZone {
        laravel::time::tz::TimeZone::get(&self.timezone)
            .unwrap_or_else(|_| laravel::time::tz::TimeZone::fixed(laravel::time::tz::offset(9)))
    }
}

// ---------------------------------------------------------------------------
// モデル
// ---------------------------------------------------------------------------

#[model]
pub struct Link {
    pub id: i64,
    pub code: String,
    pub url: String,
    pub title: Option<String>,
    #[default]
    pub clicks: i64,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Click {
    pub id: i64,
    pub link_id: i64,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

// ---------------------------------------------------------------------------
// 入力
// ---------------------------------------------------------------------------

#[laravel::input]
#[validate(anyone)]
pub struct ShortenInput {
    #[validate(required, url, max_length(2048))]
    pub url: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct LinkInput {
    #[validate(required, url, max_length(2048))]
    pub url: String,
    #[validate(alpha_dash, max_length(64))]
    pub code: Option<String>,
    #[validate(max_length(255))]
    pub title: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[validate(required)]
    pub password: String,
}

#[derive(Deserialize, Default)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
}

// ---------------------------------------------------------------------------
// ヘルパー
// ---------------------------------------------------------------------------

const CODE_CHARS: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const RESERVED: &[&str] = &["admin", "shorten", "up", "favicon.ico", "robots.txt"];

/// 未使用のランダムなコードを生成する。
async fn generate_code() -> laravel::Result<String> {
    for length in [6, 6, 6, 7, 8] {
        let code: String = {
            let mut rng = rand::thread_rng();
            (0..length)
                .map(|_| CODE_CHARS[rng.gen_range(0..CODE_CHARS.len())] as char)
                .collect()
        };
        if !code_taken(&code, None).await? {
            return Ok(code);
        }
    }
    Err(laravel::abort(500))
}

/// コードが（指定 ID 以外のリンクで）使われているか。
async fn code_taken(code: &str, except: Option<i64>) -> laravel::Result<bool> {
    if RESERVED.contains(&code.to_ascii_lowercase().as_str()) {
        return Ok(true);
    }
    let mut query = Link::query().filter(Link::code.eq(code));
    if let Some(id) = except {
        query = query.filter(Link::id.ne(id));
    }
    Ok(query.count().await? > 0)
}

fn blank_to_none(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn truncate(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

// ---------------------------------------------------------------------------
// 公開ページ
// ---------------------------------------------------------------------------

async fn home(settings: Section<Settings>) -> View {
    let public_shorten = settings.public_shorten;
    view("home", data! { public_shorten })
}

async fn shorten(
    settings: Section<Settings>,
    session: Session,
    Valid(input): Valid<ShortenInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(settings.public_shorten, 404)?;

    let code = generate_code().await?;
    let link = create!(Link { code: code, url: input.url }).await?;
    session.flash("created_code", &link.code);

    Ok(Redirect::to("/"))
}

async fn follow(mut link: Link, request: Request) -> laravel::Result<Redirect> {
    laravel::abort_unless(link.is_active, 404)?;

    let referer = request.header("referer").map(|v| truncate(v, 1024));
    let user_agent = request.header("user-agent").map(|v| truncate(v, 1024));
    let ip = Some(request.ip().to_string());

    link.increment(Link::clicks, 1).await?;
    create!(Click {
        link_id: link.id,
        referer: referer,
        user_agent: user_agent,
        ip: ip,
    })
    .await?;

    Ok(Redirect::to(link.url.clone()))
}

// ---------------------------------------------------------------------------
// 管理画面：認証
// ---------------------------------------------------------------------------

#[middleware]
async fn ensure_admin(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    if session.get::<bool>("admin") == Some(true) {
        Ok(next.run(request).await)
    } else {
        Ok(Redirect::to("/admin/login").into_response())
    }
}

async fn login_form(session: Session) -> laravel::Result<Response> {
    if session.get::<bool>("admin") == Some(true) {
        return Ok(Redirect::to("/admin").into_response());
    }
    Ok(view("admin.login", data! {}).into_response())
}

async fn login(
    settings: Section<Settings>,
    session: Session,
    Valid(input): Valid<LoginInput>,
) -> laravel::Result<Redirect> {
    let expected = settings.admin_password.as_bytes();
    let given = input.password.as_bytes();
    let matches = !expected.is_empty()
        && expected.len() == given.len()
        && expected.iter().zip(given).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0;

    if !matches {
        invalid!(password => "パスワードが正しくありません。");
    }

    session.regenerate()?;
    session.put("admin", true);
    Ok(Redirect::to("/admin"))
}

async fn logout(session: Session) -> laravel::Result<Redirect> {
    session.invalidate()?;
    Ok(Redirect::to("/admin/login"))
}

// ---------------------------------------------------------------------------
// 管理画面：リンク管理
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct Stats {
    links: u64,
    active: u64,
    clicks: i64,
    clicks_today: u64,
}

async fn dashboard(settings: Section<Settings>, Query(search): Query<SearchQuery>) -> laravel::Result<View> {
    let q = search.q.trim().to_owned();

    let mut query = Link::query();
    if !q.is_empty() {
        query = query.filter(Link::code.contains(&q) | Link::url.contains(&q) | Link::title.contains(&q));
    }
    let links = query.latest(Link::id).paginate(20).await?.with_query_string();

    let all: Vec<Link> = Link::query().get().await?;
    let today = Timestamp::now() - laravel::time::SignedDuration::from_hours(24);
    let stats = Stats {
        links: all.len() as u64,
        active: all.iter().filter(|l| l.is_active).count() as u64,
        clicks: all.iter().map(|l| l.clicks).sum(),
        clicks_today: Click::query().filter(Click::created_at.gt(today)).count().await?,
    };

    let tz = settings.timezone.clone();
    Ok(view("admin.index", data! { links, stats, q, tz }))
}

async fn create_form() -> View {
    let link: Option<Link> = None;
    view("admin.form", data! { link })
}

async fn store(session: Session, Valid(input): Valid<LinkInput>) -> laravel::Result<Redirect> {
    let code = match blank_to_none(input.code) {
        Some(code) => {
            if code_taken(&code, None).await? {
                invalid!(code => "このコードは既に使われています。");
            }
            code
        }
        None => generate_code().await?,
    };

    let link = create!(Link {
        code: code,
        url: input.url,
        title: blank_to_none(input.title),
    })
    .await?;

    session.flash("status", format!("/{} を作成しました。", link.code));
    Ok(Redirect::to(format!("/admin/links/{}", link.id)))
}

#[derive(Serialize)]
struct DailyCount {
    date: String,
    count: usize,
}

async fn show(settings: Section<Settings>, link: Link) -> laravel::Result<View> {
    let zone = settings.zone();
    let day_of = |t: Timestamp| t.to_zoned_datetime(zone.clone()).date().to_string();
    let clicks: Vec<Click> = Click::query()
        .filter(Click::link_id.eq(link.id))
        .latest(Click::id)
        .limit(100)
        .get()
        .await?;

    // 直近 14 日の日別クリック数（DISPLAY_TIMEZONE 基準）。
    let since = Timestamp::now() - laravel::time::SignedDuration::from_hours(24 * 15);
    let recent: Vec<Click> = Click::query()
        .filter(Click::link_id.eq(link.id) & Click::created_at.gt(since))
        .get()
        .await?;
    let mut by_day: BTreeMap<String, usize> = BTreeMap::new();
    for day in 0..14 {
        let date = Timestamp::now() - laravel::time::SignedDuration::from_hours(24 * day);
        by_day.insert(day_of(date), 0);
    }
    for click in &recent {
        *by_day.entry(day_of(click.created_at)).or_default() += 1;
    }
    let max = by_day.values().copied().max().unwrap_or(0).max(1);
    let daily: Vec<DailyCount> = by_day.into_iter().map(|(date, count)| DailyCount { date, count }).collect();

    let daily: Vec<DailyCount> = daily.into_iter().rev().take(14).rev().collect();
    let tz = settings.timezone.clone();
    Ok(view("admin.show", data! { link, clicks, daily, max, tz }))
}

async fn edit_form(link: Link) -> View {
    let link = Some(link);
    view("admin.form", data! { link })
}

async fn update_link(session: Session, mut link: Link, Valid(input): Valid<LinkInput>) -> laravel::Result<Redirect> {
    let code = blank_to_none(input.code).unwrap_or_else(|| link.code.clone());
    if code != link.code && code_taken(&code, Some(link.id)).await? {
        invalid!(code => "このコードは既に使われています。");
    }

    let id = link.id;
    let title = blank_to_none(input.title);
    update!(link { code: code, url: input.url, title: title }).await?;

    session.flash("status", "更新しました。");
    Ok(Redirect::to(format!("/admin/links/{id}")))
}

async fn toggle(session: Session, mut link: Link) -> laravel::Result<Redirect> {
    let id = link.id;
    let active = !link.is_active;
    update!(link { is_active: active }).await?;

    session.flash("status", if active { "有効にしました。" } else { "無効にしました。" });
    Ok(Redirect::to(format!("/admin/links/{id}")))
}

async fn destroy(session: Session, link: Link) -> laravel::Result<Redirect> {
    let code = link.code.clone();
    link.delete().await?;

    session.flash("status", format!("/{code} を削除しました。"));
    Ok(Redirect::to("/admin"))
}

// ---------------------------------------------------------------------------
// ルーティング & 起動
// ---------------------------------------------------------------------------

fn web(route: &mut Router) {
    route.get("/", home);
    route.post("/shorten", shorten);

    route.get("/admin/login", login_form);
    route.post("/admin/login", login);

    route.middleware(ensure_admin).prefix("/admin").group(|route| {
        route.get("/", dashboard);
        route.post("/logout", logout);
        route.get("/links/create", create_form);
        route.post("/links", store);
        route.get("/links/{link}", show);
        route.get("/links/{link}/edit", edit_form);
        route.post("/links/{link}", update_link);
        route.post("/links/{link}/toggle", toggle);
        route.post("/links/{link}/delete", destroy);
    });

    // 予約語以外の 1 セグメントはすべて短縮コード扱い。
    route.get("/{link:code}", follow);
}

fn main() -> ExitCode {
    Application::configure()
        .with_config(|config, env| {
            config.set(Settings {
                admin_password: env.get::<String>("ADMIN_PASSWORD").unwrap_or_default(),
                public_shorten: env.get::<bool>("PUBLIC_SHORTEN").unwrap_or(true),
                timezone: env.get::<String>("DISPLAY_TIMEZONE").unwrap_or_else(|| "Asia/Tokyo".to_owned()),
            });
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_routing(|routing, _| {
            routing.web(web);
        })
        .run()
}
