//! 全プラグインのスモークテスト：置く → 持ち主・訪問者が表示 → 書き込み。

use app::models::{Link, Room, RoomEntry};
use laravel::Application;
use laravel::testing::{MakesHttpRequests, TestResponse};

const BROWSER: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile Safari/604.1";

async fn place(app: &Application, code: &str, fields: &[(&str, &str)]) -> TestResponse {
    let owner = app
        .get(format!("/{code}"))
        .header("user-agent", BROWSER)
        .await;
    app.post(format!("/{code}"))
        .from(&format!("/{code}"))
        .with_cookies_from(&owner)
        .form(fields.to_vec())
        .await
        .assert_redirect_to(format!("/{code}"));
    let room = room(code).await;
    assert_ne!(room.plugin, "empty", "{code} was not placed");
    // 持ち主の表示
    app.get(format!("/{code}"))
        .with_cookies_from(&owner)
        .await
        .assert_ok();
    owner
}

async fn room(code: &str) -> Room {
    let link = Link::find_by_code(code).await.unwrap().expect("link");
    Room::for_link(&link).await.unwrap().expect("room")
}

async fn entries(code: &str) -> Vec<RoomEntry> {
    RoomEntry::query()
        .filter(RoomEntry::room_id.eq(room(code).await.id))
        .get()
        .await
        .unwrap()
}

async fn visit(app: &Application, code: &str) -> TestResponse {
    let response = app
        .get(format!("/{code}"))
        .header("user-agent", BROWSER)
        .await;
    response.assert_ok();
    response
}

#[laravel::test]
async fn every_plugin_appears_on_the_place_screen(app: Application) {
    let owner = visit(&app, "catalog").await;
    let page = app.get("/catalog").with_cookies_from(&owner).await;
    for id in [
        "letter",
        "affinity",
        "voice",
        "quiz",
        "guestbook",
        "poll",
        "lottery",
        "omikuji",
        "cracker",
        "countdown",
        "musicbox",
        "url",
    ] {
        page.assert_see(&format!("name=\"f[plugin]\" value=\"{id}\""));
    }
}

#[laravel::test]
async fn love_match(app: Application) {
    let owner = place(
        &app,
        "match",
        &[("f[plugin]", "affinity"), ("f[owner_name]", "ゆい")],
    )
    .await;
    let friend = visit(&app, "match").await;
    friend.assert_see("will see the name you enter");
    let after = app
        .post("/match/entry")
        .with_cookies_from(&friend)
        .form([("f[entry_name]", "Mio")])
        .await;
    after.assert_redirect_to("/match");
    let page = app.get("/match").with_cookies_from(&after).await;
    page.assert_see("ゆい × Mio").assert_see("%");
    // 名前は持ち主にだけ
    app.get("/match")
        .with_cookies_from(&owner)
        .await
        .assert_see("Who checked")
        .assert_see("Mio");
    visit(&app, "match").await.assert_dont_see("Who checked");
}

#[laravel::test]
async fn quiz(app: Application) {
    let mut fields = vec![("f[plugin]", "quiz"), ("f[quiz_title]", "Yui Test")];
    for i in 0..3 {
        fields.push((
            ["f[q0]", "f[q1]", "f[q2]"][i],
            ["Food?", "Color?", "Pet?"][i],
        ));
        let choices = ["l[q0_choices][]", "l[q1_choices][]", "l[q2_choices][]"][i];
        fields.push((choices, "A"));
        fields.push((choices, "B"));
        fields.push((["f[q0_answer]", "f[q1_answer]", "f[q2_answer]"][i], "1"));
    }
    place(&app, "quiz", &fields).await;
    let taker = visit(&app, "quiz").await;
    let after = app
        .post("/quiz/entry")
        .with_cookies_from(&taker)
        .form([
            ("f[a0]", "1"),
            ("f[a1]", "1"),
            ("f[a2]", "0"),
            ("f[entry_name]", "Mio"),
        ])
        .await;
    after.assert_redirect_to("/quiz");
    app.get("/quiz")
        .with_cookies_from(&after)
        .await
        .assert_see("66")
        .assert_see("Ranking")
        .assert_see("Mio");
}

#[laravel::test]
async fn quiz_needs_three_questions(app: Application) {
    let owner = visit(&app, "short-quiz").await;
    app.post("/short-quiz")
        .from("/short-quiz")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "quiz"),
            ("f[quiz_title]", "x"),
            ("f[q0]", "Q"),
            ("l[q0_choices][]", "A"),
            ("l[q0_choices][]", "B"),
        ])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
}

#[laravel::test]
async fn lucky_draw_while_supplies_last(app: Application) {
    place(
        &app,
        "draw",
        &[
            ("f[plugin]", "lottery"),
            ("l[items][]", "Winner"),
            ("l[items][]", "Safe"),
            ("f[mode]", "deck"),
        ],
    )
    .await;
    for _ in 0..2 {
        let v = visit(&app, "draw").await;
        app.post("/draw/entry")
            .with_cookies_from(&v)
            .form([("f[entry_name]", "x")])
            .await
            .assert_redirect_to("/draw");
    }
    let mut drawn: Vec<i64> = entries("draw")
        .await
        .iter()
        .filter_map(|e| e.value)
        .collect();
    drawn.sort();
    assert_eq!(drawn, [0, 1], "each item is drawn once");
    let v = visit(&app, "draw").await;
    app.post("/draw/entry")
        .from("/draw")
        .with_cookies_from(&v)
        .form([("f[entry_name]", "late")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
}

#[laravel::test]
async fn fortune_slips_are_the_same_all_day(app: Application) {
    place(
        &app,
        "omikuji",
        &[
            ("f[plugin]", "omikuji"),
            ("l[fortunes][]", "You will see your fave"),
            ("f[luck]", "cursed"),
        ],
    )
    .await;
    let v = visit(&app, "omikuji").await;
    let first = v.text();
    let again = app.get("/omikuji").with_cookies_from(&v).await;
    let slip = |html: &str| {
        html.lines()
            .find(|l| l.contains("text-[40px]"))
            .map(str::to_owned)
    };
    assert_eq!(slip(&first), slip(&again.text()));
    assert!(
        again.text().contains("urse"),
        "cursed mode only draws curses"
    );
}

#[laravel::test]
async fn party_popper_adds_up(app: Application) {
    place(
        &app,
        "pop",
        &[("f[plugin]", "cracker"), ("f[honoree]", "Yui")],
    )
    .await;
    let v = visit(&app, "pop").await;
    app.post("/pop/entry")
        .with_cookies_from(&v)
        .form([("f[entry_value]", "30"), ("f[entry_name]", "Mio")])
        .await;
    app.post("/pop/entry")
        .with_cookies_from(&v)
        .form([("f[entry_value]", "999")])
        .await;
    let rows = entries("pop").await;
    assert_eq!(rows.len(), 1, "one row per person");
    assert_eq!(rows[0].value, Some(80), "taps add up, 50 max per post");
    app.get("/pop")
        .with_cookies_from(&v)
        .await
        .assert_see("Top celebrators")
        .assert_see("Mio");
}

#[laravel::test]
async fn countdown(app: Application) {
    place(
        &app,
        "grad",
        &[
            ("f[plugin]", "countdown"),
            ("f[cd_title]", "Graduation"),
            ("f[cd_at]", "2030-03-01T09:00"),
        ],
    )
    .await;
    let v = visit(&app, "grad").await;
    app.post("/grad/entry")
        .with_cookies_from(&v)
        .form([("f[entry_name]", "Mio")])
        .await
        .assert_redirect_to("/grad");
    app.get("/grad")
        .with_cookies_from(&v)
        .await
        .assert_see("1 waiting together");
}

#[laravel::test]
async fn music_box(app: Application) {
    place(
        &app,
        "song",
        &[
            ("f[plugin]", "musicbox"),
            ("f[notes]", "C4 E4 G4 - C5"),
            ("f[song_title]", "For you"),
        ],
    )
    .await;
    visit(&app, "song")
        .await
        .assert_see("data-music=\"C4 E4 G4 - C5\"");

    let owner = visit(&app, "bad-song").await;
    app.post("/bad-song")
        .from("/bad-song")
        .with_cookies_from(&owner)
        .form([("f[plugin]", "musicbox"), ("f[notes]", "<script>")])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
}

#[laravel::test]
async fn letter_voice_board_poll_and_link_render(app: Application) {
    place(
        &app,
        "l",
        &[
            ("f[plugin]", "letter"),
            ("f[body]", "hi"),
            ("f[paper]", "night"),
        ],
    )
    .await;
    visit(&app, "l").await.assert_see("hi");
    place(
        &app,
        "v",
        &[
            ("f[plugin]", "voice"),
            ("f[voice_text]", "yo"),
            ("f[voice]", "cute"),
        ],
    )
    .await;
    visit(&app, "v").await.assert_see("data-speak=\"yo\"");
    place(
        &app,
        "g",
        &[("f[plugin]", "guestbook"), ("f[title]", "Bday")],
    )
    .await;
    visit(&app, "g").await.assert_see("Bday");
    place(
        &app,
        "p",
        &[
            ("f[plugin]", "poll"),
            ("f[question]", "Q?"),
            ("l[choices][]", "A"),
            ("l[choices][]", "B"),
        ],
    )
    .await;
    visit(&app, "p").await.assert_see("Q?");
    let owner = visit(&app, "u").await;
    app.post("/u")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "url"),
            ("f[url]", "example.com"),
            ("f[once]", "1"),
        ])
        .await;
    visit(&app, "u").await.assert_see("Only the first person");
}
