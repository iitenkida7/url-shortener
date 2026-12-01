//! 部屋（`clk.jp/好きな言葉`）の機能テスト。

use app::models::{Link, Room, RoomOpen};
use laravel::Application;
use laravel::testing::{MakesHttpRequests, TestResponse};

const BROWSER: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile Safari/604.1";

/// 部屋を開いて持ち主になり、そのセッションのレスポンスを返す。
async fn claim(app: &Application, path: &str) -> TestResponse {
    app.get(path).header("user-agent", BROWSER).await
}

async fn room(code: &str) -> Room {
    let link = Link::find_by_code(code).await.unwrap().expect("link");
    Room::for_link(&link).await.unwrap().expect("room")
}

#[laravel::test]
async fn the_first_visitor_claims_an_empty_room(app: Application) -> laravel::Result<()> {
    let owner = claim(&app, "/sakura").await;
    owner.assert_ok().assert_see("You found this room first!");
    assert!(room("sakura").await.is_empty());

    // 別の人：誰かが先に見つけた
    app.get("/sakura")
        .header("user-agent", BROWSER)
        .await
        .assert_ok()
        .assert_see("Someone found this room first");

    // bot は部屋を作らない
    app.get("/crawled")
        .header("user-agent", "Twitterbot/1.0")
        .await
        .assert_ok()
        .assert_see("This room is empty!");
    assert!(Link::find_by_code("crawled").await?.is_none());

    // 日本語の部屋
    claim(
        &app,
        "/%E3%82%86%E3%81%84%E3%81%AE%E8%AA%95%E3%83%97%E3%83%AC",
    )
    .await
    .assert_ok();
    assert!(Link::find_by_code("ゆいの誕プレ").await?.is_some());

    // 部屋にできない名前
    app.get("/a.b%2Fc").await.assert_status(404);
    Ok(())
}

#[laravel::test]
async fn only_the_owner_places_and_it_is_locked_forever(app: Application) -> laravel::Result<()> {
    let owner = claim(&app, "/letter1").await;
    app.post("/letter1")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "ずっと言えなかったこと"),
            ("f[paper]", "mint"),
            ("l[stickers][]", "🎀"),
        ])
        .await
        .assert_redirect_to("/letter1");

    let placed = room("letter1").await;
    assert_eq!(placed.plugin, "letter");
    assert_eq!(placed.stickers.as_deref(), Some("🎀"));
    assert!(placed.locked_at.is_some());

    app.get("/letter1")
        .header("user-agent", BROWSER)
        .await
        .assert_ok()
        .assert_see("ずっと言えなかったこと");

    // 置いたら書き換えられない
    app.post("/letter1")
        .from("/letter1")
        .with_cookies_from(&owner)
        .form([("f[plugin]", "letter"), ("f[body]", "changed")])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
    assert_eq!(
        room("letter1").await.data_json()["body"],
        "ずっと言えなかったこと"
    );
    Ok(())
}

#[laravel::test]
async fn strangers_cannot_place(app: Application) {
    claim(&app, "/mine").await;
    app.post("/mine")
        .from("/mine")
        .form([("f[plugin]", "letter"), ("f[body]", "hi")])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
}

#[laravel::test]
async fn links_in_text_are_rejected(app: Application) {
    let owner = claim(&app, "/spam").await;
    app.post("/spam")
        .from("/spam")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "check out example.com/free"),
        ])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
}

#[laravel::test]
async fn a_url_room_redirects_unless_it_has_a_password(app: Application) -> laravel::Result<()> {
    let owner = claim(&app, "/wishlist").await;
    app.post("/wishlist")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "url"),
            ("f[url]", "https://example.com/wishlist"),
        ])
        .await
        .assert_redirect_to("/wishlist");
    app.get("/wishlist")
        .header("user-agent", BROWSER)
        .await
        .assert_status(302)
        .assert_header("location", "https://example.com/wishlist");

    let owner = claim(&app, "/secret-link").await;
    app.post("/secret-link")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "url"),
            ("f[url]", "https://example.com/s"),
            ("f[secret]", "Strawberry Milk"),
            ("f[hint]", "favorite drink"),
        ])
        .await;
    let visitor = app.get("/secret-link").header("user-agent", BROWSER).await;
    visitor
        .assert_ok()
        .assert_see("Say the password")
        .assert_see("favorite drink");

    app.post("/secret-link/unlock")
        .from("/secret-link")
        .with_cookies_from(&visitor)
        .form([("f[answer]", "nope")])
        .await
        .assert_redirect_back_with_errors(&["answer"]);
    let unlocked = app
        .post("/secret-link/unlock")
        .with_cookies_from(&visitor)
        .form([("f[answer]", " strawberrymilk ")])
        .await;
    unlocked.assert_redirect_to("/secret-link");
    app.get("/secret-link")
        .header("user-agent", BROWSER)
        .with_cookies_from(&unlocked)
        .await
        .assert_status(302)
        .assert_header("location", "https://example.com/s");
    Ok(())
}

#[laravel::test]
async fn one_time_messages_open_for_one_person(app: Application) {
    let owner = claim(&app, "/once").await;
    app.post("/once")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "only you"),
            ("f[once]", "1"),
        ])
        .await;

    let first = app.get("/once").header("user-agent", BROWSER).await;
    first
        .assert_see("Only the first person")
        .assert_dont_see("only you")
        // シェアされると他人に先に開けられるので、シェアボタンは出さない
        .assert_dont_see("Share this room")
        .assert_dont_see("Write back");
    let opened = app.post("/once/open").with_cookies_from(&first).await;
    app.get("/once")
        .with_cookies_from(&opened)
        .header("user-agent", BROWSER)
        .await
        .assert_see("only you")
        .assert_see("Write back");

    app.get("/once")
        .header("user-agent", BROWSER)
        .await
        .assert_see("Someone already opened it")
        .assert_dont_see("only you");
    // 持ち主はいつでも見られる
    app.get("/once")
        .with_cookies_from(&owner)
        .await
        .assert_see("only you");
}

#[laravel::test]
async fn time_capsules_stay_closed_until_the_date(app: Application) {
    let owner = claim(&app, "/capsule").await;
    app.post("/capsule")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "future me"),
            ("f[opens_at]", "2030-03-01T09:00"),
        ])
        .await
        .assert_redirect_to("/capsule");
    app.get("/capsule")
        .header("user-agent", BROWSER)
        .await
        .assert_see("Time capsule")
        .assert_dont_see("future me");

    // 過去の日時は置けない
    let owner = claim(&app, "/past").await;
    app.post("/past")
        .from("/past")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "x"),
            ("f[opens_at]", "2001-01-01T00:00"),
        ])
        .await
        .assert_redirect_back_with_errors(&["opens_at"]);
}

#[laravel::test]
async fn message_boards_take_one_line_per_person_until_closed(
    app: Application,
) -> laravel::Result<()> {
    let owner = claim(&app, "/bday").await;
    app.post("/bday")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "guestbook"),
            ("f[title]", "Happy birthday Yui"),
        ])
        .await;

    let friend = app.get("/bday").header("user-agent", BROWSER).await;
    app.post("/bday/entry")
        .from("/bday")
        .with_cookies_from(&friend)
        .form([
            ("f[entry_name]", "Mio"),
            ("f[entry_body]", "おめでとう！"),
            ("l[entry_sticker][]", "🎂"),
        ])
        .await
        .assert_redirect_back_with_errors(&["entry"]); // ステッカーは一覧から
    app.post("/bday/entry")
        .with_cookies_from(&friend)
        .form([
            ("f[entry_name]", "Mio"),
            ("f[entry_body]", "おめでとう！"),
            ("l[entry_sticker][]", "🎀"),
        ])
        .await
        .assert_redirect_to("/bday");
    app.post("/bday/entry")
        .from("/bday")
        .with_cookies_from(&friend)
        .form([("f[entry_body]", "twice")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);

    app.get("/bday")
        .header("user-agent", BROWSER)
        .await
        .assert_see("おめでとう！")
        .assert_see("Mio");

    // 他人は締め切れない、持ち主は締め切れる
    app.post("/bday/close").with_cookies_from(&friend).await;
    assert!(room("bday").await.closed_at.is_none());
    app.post("/bday/close").with_cookies_from(&owner).await;
    assert!(room("bday").await.closed_at.is_some());
    app.post("/bday/entry")
        .from("/bday")
        .form([("f[entry_body]", "late")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
    Ok(())
}

#[laravel::test]
async fn polls_take_one_vote_each_and_show_results_after_voting(app: Application) {
    let owner = claim(&app, "/lip").await;
    app.post("/lip")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "poll"),
            ("f[question]", "Which lip?"),
            ("l[choices][]", "Rose"),
            ("l[choices][]", "Coral"),
            ("l[choices][]", ""),
        ])
        .await
        .assert_redirect_to("/lip");

    let voter = app.get("/lip").header("user-agent", BROWSER).await;
    voter.assert_see("Vote to see the results.");
    app.post("/lip/entry")
        .with_cookies_from(&voter)
        .form([("f[entry_value]", "1")])
        .await
        .assert_redirect_to("/lip");
    app.get("/lip")
        .with_cookies_from(&voter)
        .await
        .assert_see("100%")
        .assert_dont_see("Vote to see the results.");
    app.post("/lip/entry")
        .from("/lip")
        .with_cookies_from(&voter)
        .form([("f[entry_value]", "0")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
    app.post("/lip/entry")
        .from("/lip")
        .form([("f[entry_value]", "7")])
        .await
        .assert_redirect_back_with_errors(&["entry"]);
}

#[laravel::test]
async fn voice_messages_store_text_and_voice_only(app: Application) {
    let owner = claim(&app, "/voice").await;
    app.post("/voice")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "voice"),
            ("f[voice_text]", "おはよう"),
            ("f[voice]", "robot"),
        ])
        .await
        .assert_redirect_to("/voice");
    let data = room("voice").await.data_json();
    assert_eq!(data["voice"], "robot");
    app.get("/voice")
        .header("user-agent", BROWSER)
        .await
        .assert_see("data-speak=\"おはよう\"");
}

#[laravel::test]
async fn three_reports_hide_a_room(app: Application) -> laravel::Result<()> {
    let owner = claim(&app, "/bad").await;
    app.post("/bad")
        .with_cookies_from(&owner)
        .form([("f[plugin]", "letter"), ("f[body]", "mean words")])
        .await;
    for _ in 0..3 {
        let visitor = app.get("/bad").header("user-agent", BROWSER).await;
        app.post("/bad/report")
            .with_cookies_from(&visitor)
            .await
            .assert_redirect_to("/bad");
    }
    app.get("/bad").await.assert_status(410);
    Ok(())
}

#[laravel::test]
async fn the_go_box_opens_a_room(app: Application) {
    app.get("/go?code=%E3%81%99%E3%81%8D")
        .await
        .assert_redirect_to("/%E3%81%99%E3%81%8D");
    app.get("/go?code=bad%20word")
        .await
        .assert_redirect_to("/#rooms");
}

#[laravel::test]
async fn shared_rooms_have_og_cards(app: Application) {
    let owner = claim(&app, "/og-letter").await;
    app.post("/og-letter")
        .with_cookies_from(&owner)
        .form([("f[plugin]", "letter"), ("f[body]", "top secret body")])
        .await;
    // クローラー（言語指定なし）
    let page = app
        .get("/og-letter")
        .header("user-agent", "Twitterbot/1.0")
        .await;
    page.assert_ok()
        .assert_see("<meta property=\"og:image\" content=\"https://clk.test/og-letter/og.png\">")
        .assert_see("summary_large_image");
    app.get("/og-letter/og.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get("/og.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get("/never-opened/og.png").await.assert_ok();
    // 日本語の部屋は言語指定がなくても日本語のカード
    app.get("/%E3%81%99%E3%81%8D")
        .header("user-agent", "Twitterbot/1.0")
        .await
        .assert_see("og:locale\" content=\"ja_JP\"");
    // 中身は OG に出さない
    page.assert_dont_see("top secret body\">");
}

#[laravel::test]
async fn make_it_first_then_name_the_url(app: Application) -> laravel::Result<()> {
    let browser = app.get("/new/letter").header("user-agent", BROWSER).await;
    browser
        .assert_ok()
        .assert_see("Write a letter")
        .assert_see("name=\"f[code]\"");

    // 名前を指定してつくる（日本語も可）
    let made = app
        .post("/new/letter")
        .with_cookies_from(&browser)
        .form([("f[body]", "hello"), ("f[code]", "clk.jp/すき")])
        .await;
    made.assert_redirect_to("/%E3%81%99%E3%81%8D");
    assert_eq!(room("すき").await.plugin, "letter");
    app.get("/%E3%81%99%E3%81%8D")
        .with_cookies_from(&browser)
        .header("accept-language", "en")
        .await
        .assert_see("This is your room")
        .assert_see("hello");

    // 使われている言葉は使えない
    app.post("/new/poll")
        .from("/new/poll")
        .form([
            ("f[question]", "Q?"),
            ("l[choices][]", "A"),
            ("l[choices][]", "B"),
            ("f[code]", "すき"),
        ])
        .await
        .assert_redirect_back_with_errors(&["code"]);

    // 空欄ならランダムな言葉
    let random = app
        .post("/new/poll")
        .form([
            ("f[question]", "Q?"),
            ("l[choices][]", "A"),
            ("l[choices][]", "B"),
        ])
        .await;
    random.assert_redirect();
    assert_eq!(Room::query().count().await?, 2);

    // 入力ミスなら部屋はつくられない
    app.post("/new/letter")
        .from("/new/letter")
        .form([("f[body]", ""), ("f[code]", "typo-room")])
        .await
        .assert_redirect_back_with_errors(&["plugin"]);
    assert!(Link::find_by_code("typo-room").await?.is_none());

    // 存在しないプラグイン
    app.get("/new/nope").await.assert_status(404);
    Ok(())
}

#[laravel::test]
async fn previews_and_prefetches_never_open_a_one_time_message(app: Application) {
    let owner = claim(&app, "/only-you").await;
    app.post("/only-you")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "secret confession"),
            ("f[once]", "1"),
        ])
        .await;

    // SNS のプレビュー取得・先読み・リンク巡回は GET だけ。何度来ても開封されず、本文も返さない。
    for agent in [
        "Twitterbot/1.0",
        "facebookexternalhit/1.1",
        "Mozilla/5.0 (compatible; Line/14.0)",
        "Slackbot-LinkExpanding 1.0",
        BROWSER,
    ] {
        app.get("/only-you")
            .header("user-agent", agent)
            .await
            .assert_dont_see("secret confession");
        app.get("/only-you/og.png")
            .header("user-agent", agent)
            .await
            .assert_ok();
    }
    let opened = RoomOpen::query()
        .filter(RoomOpen::room_id.eq(room("only-you").await.id))
        .count()
        .await
        .unwrap();
    assert_eq!(opened, 0, "GET must never open it");

    // ボタン（POST）を押した人が最初の 1 人。
    let reader = app.get("/only-you").header("user-agent", BROWSER).await;
    app.post("/only-you/open").with_cookies_from(&reader).await;
    app.get("/only-you")
        .with_cookies_from(&reader)
        .await
        .assert_see("secret confession");
    let opened = RoomOpen::query()
        .filter(RoomOpen::room_id.eq(room("only-you").await.id))
        .count()
        .await
        .unwrap();
    assert_eq!(opened, 1);
}

#[laravel::test]
async fn letters_show_the_sender_and_offer_a_reply_instead_of_sharing(app: Application) {
    let owner = claim(&app, "/from-yui").await;
    app.post("/from-yui")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "happy birthday"),
            ("f[from]", "Yui"),
        ])
        .await;
    app.get("/from-yui")
        .header("user-agent", BROWSER)
        .await
        .assert_see("— Yui")
        .assert_see("Write back")
        .assert_see(r#"href="/new/letter""#)
        .assert_dont_see("Share this room")
        .assert_dont_see("Make your own room");

    // 差出人なしは「ひみつ」。持ち主にはシェアが 1 か所だけ出る
    let owner = claim(&app, "/no-name").await;
    app.post("/no-name")
        .with_cookies_from(&owner)
        .form([("f[plugin]", "letter"), ("f[body]", "guess who")])
        .await;
    app.get("/no-name")
        .header("user-agent", BROWSER)
        .await
        .assert_see("a secret someone");
    let page = app.get("/no-name").with_cookies_from(&owner).await.text();
    assert_eq!(page.matches("data-share-box>").count(), 1);

    // みんなで使うもの（投票）は、受け取った人もシェアできる
    let owner = claim(&app, "/vote-me").await;
    app.post("/vote-me")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "poll"),
            ("f[question]", "Red or pink?"),
            ("l[choices][]", "Red"),
            ("l[choices][]", "Pink"),
        ])
        .await;
    app.get("/vote-me")
        .header("user-agent", BROWSER)
        .await
        .assert_see("Share this room")
        .assert_dont_see("Write back");
}

#[laravel::test]
async fn empty_rooms_suggest_three_things_from_the_name(app: Application) {
    let page = claim(&app, "/class-party").await.text();
    assert!(page.contains("Picks for this room"));
    assert!(page.contains("More ideas (9)"));
    let first = page.find(r#"value="poll""#).unwrap();
    assert!(first < page.find(r#"value="letter""#).unwrap());
}

#[laravel::test]
async fn first_come_rooms_open_for_the_first_n_people(app: Application) {
    let owner = claim(&app, "/first-three").await;
    app.post("/first-three")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "for the early birds"),
            ("f[who]", "first"),
            ("f[open_limit]", "3"),
        ])
        .await;
    assert_eq!(room("first-three").await.open_limit, Some(3));

    for left in [3, 2, 1] {
        let visitor = app.get("/first-three").header("user-agent", BROWSER).await;
        visitor
            .assert_see("First 3 people only")
            .assert_see(&format!("{left} of 3 spots left"))
            .assert_dont_see("for the early birds");
        app.post("/first-three/open")
            .with_cookies_from(&visitor)
            .await;
        app.get("/first-three")
            .with_cookies_from(&visitor)
            .header("user-agent", BROWSER)
            .await
            .assert_see("for the early birds");
    }

    // 4 人目は見られない（ボタンを押しても）
    let late = app.get("/first-three").header("user-agent", BROWSER).await;
    late.assert_see("All 3 spots are taken");
    app.post("/first-three/open").with_cookies_from(&late).await;
    app.get("/first-three")
        .with_cookies_from(&late)
        .header("user-agent", BROWSER)
        .await
        .assert_dont_see("for the early birds");

    // 「誰でも」なら開封ボタンなしで見られる。人数は 1〜100 まで
    let owner = claim(&app, "/anyone").await;
    app.post("/anyone")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "hello all"),
            ("f[who]", "anyone"),
            ("f[open_limit]", "5"),
        ])
        .await;
    assert_eq!(room("anyone").await.open_limit, None);
    app.get("/anyone")
        .header("user-agent", BROWSER)
        .await
        .assert_see("hello all");

    let owner = claim(&app, "/too-many").await;
    app.post("/too-many")
        .from("/too-many")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "x"),
            ("f[who]", "first"),
            ("f[open_limit]", "101"),
        ])
        .await
        .assert_redirect_back_with_errors(&["open_limit"]);
}

#[laravel::test]
async fn the_word_check_says_free_taken_or_yours(app: Application) {
    app.get("/check?f%5Bcode%5D=brand-new")
        .await
        .assert_ok()
        .assert_see(r#"data-status="free""#)
        .assert_see("clk.jp/brand-new is free!");

    let owner = claim(&app, "/mine-now").await;
    app.get("/check?code=mine-now")
        .with_cookies_from(&owner)
        .await
        .assert_see(r#"data-status="yours""#);
    app.get("/check?code=https://clk.jp/mine-now")
        .header("user-agent", BROWSER)
        .await
        .assert_see(r#"data-status="taken""#)
        .assert_see("already taken");

    app.get("/check?code=mine-now&ctx=peek")
        .header("user-agent", BROWSER)
        .await
        .assert_see("Take a peek");
    app.get("/check?code=a%2Fb")
        .await
        .assert_see(r#"data-status="invalid""#);
    app.get("/check?code=check")
        .await
        .assert_see(r#"data-status="invalid""#);
    app.get("/check").await.assert_see(r#"data-status="blank""#);
    // 確かめるだけでは部屋はできない
    assert!(Link::find_by_code("brand-new").await.unwrap().is_none());
}

#[laravel::test]
async fn the_right_password_also_takes_a_spot(app: Application) {
    let owner = claim(&app, "/pw-first").await;
    app.post("/pw-first")
        .with_cookies_from(&owner)
        .form([
            ("f[plugin]", "letter"),
            ("f[body]", "behind two doors"),
            ("f[secret]", "pudding"),
            ("f[who]", "first"),
            ("f[open_limit]", "1"),
        ])
        .await;
    let friend = app.get("/pw-first").header("user-agent", BROWSER).await;
    app.post("/pw-first/unlock")
        .with_cookies_from(&friend)
        .form([("f[answer]", "pudding")])
        .await;
    // 合言葉が合えば、もう一度「開ける」を押さなくても読める
    app.get("/pw-first")
        .with_cookies_from(&friend)
        .header("user-agent", BROWSER)
        .await
        .assert_see("behind two doors");
}

#[laravel::test]
async fn owners_see_a_share_preview_and_do_not_leave_footprints(
    app: Application,
) -> laravel::Result<()> {
    let owner = claim(&app, "/my-board").await;
    app.post("/my-board")
        .with_cookies_from(&owner)
        .form([("f[plugin]", "guestbook"), ("f[title]", "Congrats!")])
        .await;
    for _ in 0..3 {
        app.get("/my-board")
            .with_cookies_from(&owner)
            .header("user-agent", BROWSER)
            .await
            .assert_see("This is how it looks when shared")
            .assert_see("/my-board/og.png")
            .assert_dont_see("Make your own room");
    }
    let before = Link::find_by_code("my-board").await?.unwrap().clicks;
    app.get("/my-board").header("user-agent", BROWSER).await;
    let after = Link::find_by_code("my-board").await?.unwrap().clicks;
    assert_eq!(after, before + 1, "only visitors leave footprints");
    assert_eq!(before, 0, "the owner's own visits are not counted");
    Ok(())
}
