use laravel::http::middleware::Throttle;
use laravel::routing::Router;

use crate::config::Shortener;
use crate::http::controllers::{home, links, og, rooms};

pub fn routes(route: &mut Router, settings: &Shortener) {
    let per_minute = settings.requests_per_minute.max(1);

    // ページは IP 単位の上限（DoS 対策）。超えると 429。
    route
        .middleware(Throttle::per_minute(per_minute))
        .group(|route| {
            route.get("/", home::show);
            // 作成の上限は画面上で丁寧に伝える（abuse::creation_limit）。これは bot 向けの最後の砦。
            route.post("/shorten", home::store).middleware(
                Throttle::per_minute(settings.create_per_minute.max(1) * 4).bucket("shorten"),
            );
            route.get("/robots.txt", links::robots);
            // シェアされたときの OG 画像（PNG を都度生成、ファイルには保存しない）。
            route.get("/og.png", og::site);
            route.get("/{code}/og.png", og::room);
            route.get("/go", rooms::go);
            // 言葉が空いているかを入力中に確かめる（htmx）。
            route
                .get("/check", rooms::check)
                .middleware(Throttle::per_minute(per_minute.saturating_mul(3)).bucket("check"));
            // やりたいことから始める：/new/letter など。
            route.get("/new/{plugin}", rooms::new_room);
            route.post("/new/{plugin}", rooms::create_room);
            // 部屋への操作（置く・書き込む・開封・合言葉・締め切り・通報）。
            route.post("/{code}", rooms::place);
            route.post("/{code}/entry", rooms::entry);
            route.post("/{code}/open", rooms::open);
            route.post("/{code}/unlock", rooms::unlock);
            route.post("/{code}/close", rooms::close);
            route.post("/{code}/report", rooms::report);
            route.get("/{code}/qr.svg", links::qr);
        });

    // 転送（と `/{code}+` の解析）は別枠で緩める。SNS のプレビュー取得 bot は少数の IP から
    // 大量に来るため、ページと同じ上限だと転送先の OGP カードが出なくなる。
    // クリックの水増しは訪問者ごとの連打除外（abuse::should_count_click）で防いでいる。
    route
        .get("/{code}", links::show)
        .middleware(Throttle::per_minute(per_minute.saturating_mul(10)).bucket("redirect"));
}
