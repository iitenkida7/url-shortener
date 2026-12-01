//! アプリケーションの組み立て。`main.rs` と `testing.rs` の両方がここから始まる。

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::time::ToSpan;

use crate::config::Shortener;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        // `app` クレートの設定セクション（`#[derive(Section)]`）・`#[command]`・`#[singleton]` は
        // フレームワークが自動で見つけるので、ここで登録しない。
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_middleware(|middleware, config| {
            let settings = config.get::<Shortener>().cloned().unwrap_or_default();
            // Fly.io のエッジ経由の X-Forwarded-For を信じ、`request.ip()` を実際の利用者にする。
            middleware.trust_proxies(settings.trusted_proxies.iter().map(String::as_str));
            let own = Shortener::host_of(&config.app.url);
            let mut hosts = settings.trusted_hosts.clone();
            if !own.is_empty() {
                hosts.push(format!("*.{own}"));
                hosts.push(own);
            }
            middleware.trust_hosts(hosts);
            middleware.web(|web| {
                web.append(crate::http::middleware::localize);
                web.append(crate::http::middleware::security_headers);
            });
        })
        .with_ticks(|ticks, _| {
            ticks
                .every(6.hours(), || async {
                    crate::support::maintenance::prune_bot_clicks()
                        .await
                        .map(|_| ())
                })
                .name("prune-bot-clicks");
            ticks
                .every(6.hours(), || async {
                    crate::support::maintenance::prune_empty_rooms()
                        .await
                        .map(|_| ())
                })
                .name("prune-empty-rooms");
        })
        .with_views(|views, config| {
            let settings = config.get::<Shortener>().cloned().unwrap_or_default();
            let own = Shortener::host_of(&config.app.url);
            views.share(
                "host",
                if own.is_empty() {
                    config.app.url.clone()
                } else {
                    own
                },
            );
            views.share("abuse_contact", settings.abuse_contact());
            views.minijinja(|environment| {
                use crate::support::format;
                environment.add_function("__", format::translate);

                environment.add_filter("num", format::thousands);
                environment.add_filter(
                    "ago",
                    |state: &laravel::view::minijinja::State, value: String| {
                        format::ago(format::view_locale(state), &value)
                    },
                );
            });
        })
        .with_routing(|routing, config| {
            let settings = config.get::<Shortener>().cloned().unwrap_or_default();
            routing.health("/up");
            routing.web(move |route| routes::web::routes(route, &settings));
        })
}
