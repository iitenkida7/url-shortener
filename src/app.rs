//! アプリケーションの組み立て。`main.rs` と `testing.rs` の両方がここから始まる。

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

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
                environment.add_filter("num", crate::support::format::thousands);
                environment.add_filter("ago", crate::support::format::ago);
            });
        })
        .with_routing(|routing, config| {
            let settings = config.get::<Shortener>().cloned().unwrap_or_default();
            routing.health("/up");
            routing.web(move |route| routes::web::routes(route, &settings));
        })
}
