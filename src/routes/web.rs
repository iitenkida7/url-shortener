use laravel::http::middleware::Throttle;
use laravel::routing::Router;

use crate::config::Shortener;
use crate::http::controllers::{home, links};

pub fn routes(route: &mut Router, settings: &Shortener) {
    // IP 単位の全体上限（DoS・クリック水増し対策）。超えると 429。
    route
        .middleware(Throttle::per_minute(settings.requests_per_minute.max(1)))
        .group(|route| {
            route.get("/", home::show);
            // 作成の上限は画面上で丁寧に伝える（abuse::creation_limit）。これは bot 向けの最後の砦。
            route.post("/shorten", home::store).middleware(
                Throttle::per_minute(settings.create_per_minute.max(1) * 4).bucket("shorten"),
            );
            route.get("/robots.txt", links::robots);
            route.get("/{code}/qr.svg", links::qr);
            route.get("/{code}", links::show);
        });
}
