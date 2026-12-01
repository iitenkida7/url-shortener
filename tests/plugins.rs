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
        "amida",
        "cracker",
        "countdown",
        "musicbox",
        "url",
    ] {
        page.assert_see(&format!("name=\"f[plugin]\" value=\"{id}\""));
    }
    // 引退したプラグインは新しく置けない
    for id in ["lottery", "omikuji"] {
        page.assert_dont_see(&format!("name=\"f[plugin]\" value=\"{id}\""));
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

/// 引退したプラグインの部屋（あみだくじに統合する前に置かれたもの）を DB に直接つくる。
async fn legacy_room(app: &Application, code: &str, plugin: &str, data: serde_json::Value) {
    visit(app, code).await;
    let mut room = room(code).await;
    laravel::model::update!(room {
        plugin: plugin,
        data: Some(data.to_string()),
        locked_at: Some(laravel::now().timestamp())
    })
    .await
    .unwrap();
}

#[laravel::test]
async fn retired_lottery_and_fortune_rooms_still_work(app: Application) {
    legacy_room(
        &app,
        "old-draw",
        "lottery",
        serde_json::json!({ "items": ["Winner", "Safe"], "deck": true }),
    )
    .await;
    for _ in 0..2 {
        let v = visit(&app, "old-draw").await;
        app.post("/old-draw/entry")
            .with_cookies_from(&v)
            .form([("f[entry_name]", "x")])
            .await
            .assert_redirect_to("/old-draw");
    }
    let mut drawn: Vec<i64> = entries("old-draw")
        .await
        .iter()
        .filter_map(|e| e.value)
        .collect();
    drawn.sort();
    assert_eq!(drawn, [0, 1], "each item is drawn once");

    legacy_room(
        &app,
        "old-fortune",
        "omikuji",
        serde_json::json!({
            "title": null, "fortunes": ["You will see your fave"], "luck": "cursed",
            "ranks": ["Great blessing", "Middle blessing", "Small blessing", "Blessing", "Future blessing", "Curse", "Great curse"],
            "table": vec![5u8; 100],
        }),
    )
    .await;
    visit(&app, "old-fortune")
        .await
        .assert_see("You will see your fave");

    // 新しくは置けない
    let owner = visit(&app, "new-draw").await;
    app.post("/new-draw")
        .from("/new-draw")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "lottery"),
            ("l[items][]", "a"),
            ("l[items][]", "b"),
        ])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
    app.get("/new/omikuji").await.assert_status(404);
}

#[laravel::test]
async fn amidakuji_one_line_per_person(app: Application) {
    place(
        &app,
        "amida",
        &[
            ("f[plugin]", "amida"),
            ("f[amida_title]", "Who buys ice cream?"),
            ("l[goals][]", "Pays"),
            ("l[goals][]", "Safe"),
            ("l[goals][]", "Safe too"),
        ],
    )
    .await;
    let data = room("amida").await.data_json();
    assert_eq!(data["free"], false);
    assert!(!data["rungs"].as_array().unwrap().is_empty());

    let first = visit(&app, "amida").await;
    first
        .assert_see("Who buys ice cream?")
        .assert_see(r#"name="f[line]" value="2""#)
        .assert_dont_see("Pays"); // 結果は選ぶまで隠す
    app.post("/amida/entry")
        .with_cookies_from(&first)
        .form([("f[entry_name]", "Yui"), ("f[line]", "1")])
        .await
        .assert_redirect_to("/amida");
    let mine = &entries("amida").await[0];
    assert_eq!(mine.value, Some(1));
    let goal: usize = mine.body.as_deref().unwrap().parse().unwrap();
    let goals = ["Pays", "Safe", "Safe too"];
    app.get("/amida")
        .with_cookies_from(&first)
        .await
        .assert_see("You got…")
        .assert_see(goals[goal]);

    // 同じ線はもう選べない
    let second = visit(&app, "amida").await;
    second.assert_dont_see(r#"name="f[line]" value="1""#);
    app.post("/amida/entry")
        .from("/amida")
        .with_cookies_from(&second)
        .form([("f[line]", "1")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
    // 範囲外の線
    app.post("/amida/entry")
        .from("/amida")
        .with_cookies_from(&second)
        .form([("f[line]", "9")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
    // 1 本 1 人なら、誰かが着いた結果はみんなに見える
    second.assert_see("Yui");

    // 全部選ばれたら終わり。行き先はすべて違う
    for line in ["0", "2"] {
        let v = visit(&app, "amida").await;
        app.post("/amida/entry")
            .with_cookies_from(&v)
            .form([("f[line]", line)])
            .await;
    }
    let mut reached: Vec<String> = entries("amida")
        .await
        .into_iter()
        .filter_map(|e| e.body)
        .collect();
    reached.sort();
    assert_eq!(reached, ["0", "1", "2"]);
    let late = visit(&app, "amida").await;
    late.assert_see("0 lines left").assert_see("Pays");
    app.post("/amida/entry")
        .from("/amida")
        .with_cookies_from(&late)
        .form([("f[line]", "0")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
}

#[laravel::test]
async fn amidakuji_anyone_any_line_shows_only_your_result(app: Application) {
    place(
        &app,
        "fortune",
        &[
            ("f[plugin]", "amida"),
            ("l[goals][]", "Great luck"),
            ("l[goals][]", "Bad luck"),
            ("f[mode]", "free"),
        ],
    )
    .await;
    let a = visit(&app, "fortune").await;
    app.post("/fortune/entry")
        .with_cookies_from(&a)
        .form([("f[line]", "0")])
        .await
        .assert_redirect_to("/fortune");
    // ほかの人も同じ線を選べる。でも他人の結果は見えない
    let b = visit(&app, "fortune").await;
    b.assert_see(r#"name="f[line]" value="0""#)
        .assert_dont_see("Great luck")
        .assert_dont_see("Bad luck");
    app.post("/fortune/entry")
        .with_cookies_from(&b)
        .form([("f[line]", "0")])
        .await
        .assert_redirect_to("/fortune");
    let all = entries("fortune").await;
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].body, all[1].body, "same line, same result");
    // 2 回目は引けない
    app.post("/fortune/entry")
        .from("/fortune")
        .with_cookies_from(&b)
        .form([("f[line]", "1")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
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
