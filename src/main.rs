//! clk.jp — SQLite と Laravel for Rust で動く URL 短縮サービス。
//!
//! - `GET  /`             LP 兼 短縮 URL 生成ページ（誰でも使える）
//! - `POST /shorten`      短縮 URL を作成（乱用対策つき）
//! - `GET  /{code}`       元の URL へ転送し、クリックを記録
//! - `GET  /{code}+`      誰でも見られるアクセス解析
//! - `GET  /{code}/qr.svg` QR コード

use std::process::ExitCode;

use laravel::prelude::*;

mod analytics;
mod commands;
mod guard;
mod handlers;
mod models;
mod settings;

use settings::Settings;

fn web(route: &mut Router) {
    route.get("/", handlers::home);
    route.post("/shorten", handlers::shorten);
    route.get("/robots.txt", handlers::robots);
    route.get("/{code}/qr.svg", handlers::qr);
    route.get("/{code}", handlers::resolve);
}

fn main() -> ExitCode {
    Application::configure()
        .with_config(|config, env| {
            config.set(Settings::from_env(env));
        })
        .with_views(|views, _| {
            views.minijinja(|environment| {
                // 3 桁区切り（12480 → 12,480）。
                environment.add_filter("num", |value: i64| {
                    let digits = value.unsigned_abs().to_string();
                    let mut out = String::new();
                    for (i, ch) in digits.chars().enumerate() {
                        if i > 0 && (digits.len() - i) % 3 == 0 {
                            out.push(',');
                        }
                        out.push(ch);
                    }
                    if value < 0 { format!("-{out}") } else { out }
                });
                // 相対時刻（「3 分前」など）。
                environment.add_filter("ago", |value: String| {
                    let Ok(then) = value.parse::<laravel::time::Timestamp>() else {
                        return String::new();
                    };
                    let seconds = (laravel::time::Timestamp::now().as_second() - then.as_second()).max(0);
                    match seconds {
                        0..60 => "たった今".to_owned(),
                        60..3600 => format!("{} 分前", seconds / 60),
                        3600..86400 => format!("{} 時間前", seconds / 3600),
                        86400..2_592_000 => format!("{} 日前", seconds / 86400),
                        2_592_000..31_536_000 => format!("{} か月前", seconds / 2_592_000),
                        _ => format!("{} 年前", seconds / 31_536_000),
                    }
                });
            });
        })
        .with_middleware(|middleware, config| {
            // APP_URL のホストに加え、Fly のデフォルトホストと TRUSTED_HOSTS を許可する。
            let settings = config.get::<Settings>();
            let mut hosts = vec!["*.fly.dev".to_owned()];
            if let Some(own) = settings.map(|s| s.own_host.clone()).filter(|h| !h.is_empty()) {
                hosts.push(own.clone());
                hosts.push(format!("*.{own}"));
            }
            if let Ok(extra) = std::env::var("TRUSTED_HOSTS") {
                hosts.extend(extra.split(',').map(|h| h.trim().to_owned()).filter(|h| !h.is_empty()));
            }
            middleware.trust_hosts(hosts);
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_commands(|commands, _| {
            commands.add::<commands::Block>();
            commands.add::<commands::Unblock>();
            commands.add::<commands::Recent>();
        })
        .with_routing(|routing, _| {
            routing.health("/up");
            routing.web(web);
        })
        .run()
}
