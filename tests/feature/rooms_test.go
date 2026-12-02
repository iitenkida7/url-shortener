package feature_test

import (
	"net/url"
	"strings"
	"testing"
	"time"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/rooms"
	"app/tests"
)

const browserAgent = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile Safari/604.1"

// visitor is a new browser that reads English.
func visitor(client *laraveltest.Client) *laraveltest.Client {
	return client.NewBrowser().WithHeader("User-Agent", browserAgent).WithHeader("Accept-Language", "en")
}

// bot is a new client with a crawler's User-Agent.
func bot(client *laraveltest.Client, agent string) *laraveltest.Client {
	return client.NewBrowser().WithHeader("User-Agent", agent)
}

// claim opens a room in a new browser, which makes that browser its owner.
func claim(client *laraveltest.Client, path string) *laraveltest.Client {
	owner := visitor(client)
	owner.Get(path).AssertOK()
	return owner
}

func findRoom(t *testing.T, client *laraveltest.Client, code string) *models.Room {
	t.Helper()
	_, room, err := rooms.FindRoom(client.Context(), code)
	if err != nil || room == nil {
		t.Fatalf("no room %q: %v", code, err)
	}
	return room
}

func lookupLink(t *testing.T, client *laraveltest.Client, code string) *models.Link {
	t.Helper()
	link, err := models.FindLink(client.Context(), code)
	if err != nil {
		t.Fatal(err)
	}
	return link
}

func roomOpens(t *testing.T, client *laraveltest.Client, room *models.Room) int {
	t.Helper()
	count, err := model.Query[models.RoomOpen]().WhereEq("room_id", room.ID).Count(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	return count
}

func TestTheFirstVisitorClaimsAnEmptyRoom(t *testing.T) {
	client := tests.New(t)

	claim(client, "/sakura").Get("/sakura").AssertSee("You found this room first!")
	if !findRoom(t, client, "sakura").IsEmpty() {
		t.Error("expected an empty room")
	}

	visitor(client).Get("/sakura").AssertOK().AssertSee("Someone found this room first")

	bot(client, "Twitterbot/1.0").Get("/crawled").AssertOK().AssertSee("This room is empty!")
	if lookupLink(t, client, "crawled") != nil {
		t.Error("bots must not create rooms")
	}

	claim(client, "/%E3%82%86%E3%81%84%E3%81%AE%E8%AA%95%E3%83%97%E3%83%AC")
	if lookupLink(t, client, "ゆいの誕プレ") == nil {
		t.Error("expected the Japanese room")
	}

	client.Get("/a.b%2Fc").AssertNotFound()
	client.Get("/has%20space").AssertNotFound()
}

func TestOnlyTheOwnerPlacesAndItIsLockedForever(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/letter1")

	owner.Post("/letter1", url.Values{
		"f[plugin]":     {"letter"},
		"f[body]":       {"ずっと言えなかったこと"},
		"f[paper]":      {"mint"},
		"l[stickers][]": {"🎀"},
	}).AssertRedirect("/letter1")

	placed := findRoom(t, client, "letter1")
	if placed.Plugin != "letter" || placed.Stickers == nil || *placed.Stickers != "🎀" || placed.LockedAt == nil {
		t.Fatalf("unexpected room: %+v", placed)
	}
	visitor(client).Get("/letter1").AssertOK().AssertSee("ずっと言えなかったこと")

	owner.From("/letter1").Post("/letter1", url.Values{"f[plugin]": {"letter"}, "f[body]": {"changed"}}).
		AssertRedirectBackWithErrors("plugin")
	if findRoom(t, client, "letter1").DataMap()["body"] != "ずっと言えなかったこと" {
		t.Error("a placed room must never change")
	}
}

func TestStrangersCannotPlace(t *testing.T) {
	client := tests.New(t)
	claim(client, "/mine")

	visitor(client).From("/mine").Post("/mine", url.Values{"f[plugin]": {"letter"}, "f[body]": {"hi"}}).
		AssertRedirectBackWithErrors("plugin")
}

func TestLinksInTextAreRejected(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/spam")

	owner.From("/spam").Post("/spam", url.Values{"f[plugin]": {"letter"}, "f[body]": {"check out example.com/free"}}).
		AssertRedirectBackWithErrors("plugin").
		AssertInvalidMessage("plugin", "Links can't go in text. Place a URL instead.")
}

func TestAURLRoomRedirectsUnlessItHasAPassword(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/wishlist")
	owner.WithoutRedirects().Post("/wishlist", url.Values{"f[plugin]": {"url"}, "f[url]": {"https://example.com/wishlist"}}).
		AssertRedirect("/wishlist")
	visitor(client).WithoutRedirects().Get("/wishlist").
		AssertStatus(302).
		AssertHeader("Location", "https://example.com/wishlist")

	owner = claim(client, "/secret-link")
	owner.Post("/secret-link", url.Values{
		"f[plugin]": {"url"},
		"f[url]":    {"https://example.com/s"},
		"f[secret]": {"Strawberry Milk"},
		"f[hint]":   {"favorite drink"},
	})
	guest := visitor(client)
	guest.Get("/secret-link").AssertOK().AssertSee("Say the password").AssertSee("favorite drink")

	guest.From("/secret-link").Post("/secret-link/unlock", url.Values{"f[answer]": {"nope"}}).
		AssertRedirectBackWithErrors("answer")
	guest.WithoutRedirects().Post("/secret-link/unlock", url.Values{"f[answer]": {" strawberrymilk "}}).
		AssertRedirect("/secret-link")
	guest.WithoutRedirects().Get("/secret-link").
		AssertStatus(302).
		AssertHeader("Location", "https://example.com/s")
}

func TestOneTimeMessagesOpenForOnePerson(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/once")
	owner.Post("/once", url.Values{"f[plugin]": {"letter"}, "f[body]": {"only you"}, "f[once]": {"1"}})

	first := visitor(client)
	first.Get("/once").
		AssertSee("Only the first person").
		AssertDontSee("only you").
		AssertDontSee("Share this room").
		AssertDontSee("Write back")
	first.Post("/once/open", nil).AssertRedirect("/once").AssertSee("only you").AssertSee("Write back")

	visitor(client).Get("/once").AssertSee("Someone already opened it").AssertDontSee("only you")
	owner.Get("/once").AssertSee("only you")
}

func TestTimeCapsulesStayClosedUntilTheDate(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/capsule")
	owner.Post("/capsule", url.Values{"f[plugin]": {"letter"}, "f[body]": {"future me"}, "f[opens_at]": {"2030-03-01T09:00"}}).
		AssertRedirect("/capsule")
	visitor(client).Get("/capsule").
		AssertSee("Time capsule").
		AssertSee("This opens on Mar 1, 2030 09:00.").
		AssertSee(`data-countdown="2030-03-01T00:00:00Z"`).
		AssertDontSee("future me")

	owner = claim(client, "/past")
	owner.From("/past").Post("/past", url.Values{"f[plugin]": {"letter"}, "f[body]": {"x"}, "f[opens_at]": {"2001-01-01T00:00"}}).
		AssertRedirectBackWithErrors("opens_at")
}

func TestMessageBoardsTakeOneLinePerPersonUntilClosed(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/bday")
	owner.Post("/bday", url.Values{"f[plugin]": {"guestbook"}, "f[title]": {"Happy birthday Yui"}})

	friend := visitor(client)
	friend.Get("/bday")
	friend.From("/bday").Post("/bday/entry", url.Values{
		"f[entry_name]": {"Mio"}, "f[entry_body]": {"おめでとう！"}, "l[entry_sticker][]": {"🎂"},
	}).AssertRedirectBackWithErrors("entry")
	friend.Post("/bday/entry", url.Values{
		"f[entry_name]": {"Mio"}, "f[entry_body]": {"おめでとう！"}, "l[entry_sticker][]": {"🎀"},
	}).AssertRedirect("/bday")
	friend.From("/bday").Post("/bday/entry", url.Values{"f[entry_body]": {"twice"}}).
		AssertRedirectBackWithErrors("entry")

	visitor(client).Get("/bday").AssertSee("おめでとう！").AssertSee("Mio")

	friend.Post("/bday/close", nil)
	if findRoom(t, client, "bday").ClosedAt != nil {
		t.Error("only the owner closes a board")
	}
	owner.Post("/bday/close", nil)
	if findRoom(t, client, "bday").ClosedAt == nil {
		t.Error("the owner closes the board")
	}
	visitor(client).From("/bday").Post("/bday/entry", url.Values{"f[entry_body]": {"late"}}).
		AssertRedirectBackWithErrors("entry")
}

func TestPollsTakeOneVoteEachAndShowResultsAfterVoting(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/lip")
	owner.Post("/lip", url.Values{
		"f[plugin]": {"poll"}, "f[question]": {"Which lip?"}, "l[choices][]": {"Rose", "Coral", ""},
	}).AssertRedirect("/lip")

	voter := visitor(client)
	voter.Get("/lip").AssertSee("Vote to see the results.")
	voter.Post("/lip/entry", url.Values{"f[entry_value]": {"1"}}).
		AssertRedirect("/lip").
		AssertSee("100%").
		AssertSee(`style="width: 100.0%"`).
		AssertDontSee("Vote to see the results.")
	voter.From("/lip").Post("/lip/entry", url.Values{"f[entry_value]": {"0"}}).AssertRedirectBackWithErrors("entry")
	visitor(client).From("/lip").Post("/lip/entry", url.Values{"f[entry_value]": {"7"}}).AssertRedirectBackWithErrors("entry")
}

func TestVoiceMessagesStoreTextAndVoiceOnly(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/voice")
	owner.Post("/voice", url.Values{"f[plugin]": {"voice"}, "f[voice_text]": {"おはよう"}, "f[voice]": {"robot"}}).
		AssertRedirect("/voice")

	if findRoom(t, client, "voice").DataMap()["voice"] != "robot" {
		t.Error("expected the robot voice")
	}
	visitor(client).Get("/voice").AssertSee(`data-speak="おはよう"`).AssertSee(`data-pitch="0.1"`)
}

func TestThreeReportsHideARoom(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/bad")
	owner.Post("/bad", url.Values{"f[plugin]": {"letter"}, "f[body]": {"mean words"}})

	for range 3 {
		reporter := visitor(client)
		reporter.Get("/bad")
		reporter.WithoutRedirects().Post("/bad/report", nil).AssertRedirect("/bad")
	}
	client.Get("/bad").AssertStatus(410)
}

func TestTheGoBoxOpensARoom(t *testing.T) {
	client := tests.New(t)

	client.WithoutRedirects().Get("/go?code=%E3%81%99%E3%81%8D").AssertRedirect("/%E3%81%99%E3%81%8D")
	client.WithoutRedirects().Get("/go?code=bad%20word").AssertRedirect("/#rooms")
}

func TestSharedRoomsHaveOGCards(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/og-letter")
	owner.Post("/og-letter", url.Values{"f[plugin]": {"letter"}, "f[body]": {"top secret body"}})

	bot(client, "Twitterbot/1.0").Get("/og-letter").AssertOK().
		AssertSeeHTML(`<meta property="og:image" content="http://localhost/og-letter/og.png">`).
		AssertSee("summary_large_image").
		AssertDontSee(`top secret body">`)
	bot(client, "Twitterbot/1.0").Get("/%E3%81%99%E3%81%8D").AssertSeeHTML(`og:locale" content="ja_JP"`)
}

func TestMakeItFirstThenNameTheURL(t *testing.T) {
	client := tests.New(t)
	browser := visitor(client)
	browser.Get("/new/letter").AssertOK().AssertSee("Write a letter").AssertSeeHTML(`name="f[code]"`)

	browser.WithoutRedirects().Post("/new/letter", url.Values{"f[body]": {"hello"}, "f[code]": {"clk.jp/すき"}}).
		AssertRedirect("/%E3%81%99%E3%81%8D")
	if findRoom(t, client, "すき").Plugin != "letter" {
		t.Error("expected a letter")
	}
	browser.Get("/%E3%81%99%E3%81%8D").AssertSee("This is your room").AssertSee("hello")

	stranger := visitor(client)
	stranger.From("/new/poll").Post("/new/poll", url.Values{
		"f[question]": {"Q?"}, "l[choices][]": {"A", "B"}, "f[code]": {"すき"},
	}).AssertRedirectBackWithErrors("code")

	stranger.WithoutRedirects().Post("/new/poll", url.Values{"f[question]": {"Q?"}, "l[choices][]": {"A", "B"}}).AssertFound()
	client.AssertDatabaseCount("rooms", 2)

	stranger.From("/new/letter").Post("/new/letter", url.Values{"f[body]": {""}, "f[code]": {"typo-room"}}).
		AssertRedirectBackWithErrors("plugin")
	if lookupLink(t, client, "typo-room") != nil {
		t.Error("a mistake must not leave a room behind")
	}

	client.Get("/new/nope").AssertNotFound()
}

func TestPreviewsAndPrefetchesNeverOpenAOneTimeMessage(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/only-you")
	owner.Post("/only-you", url.Values{"f[plugin]": {"letter"}, "f[body]": {"secret confession"}, "f[once]": {"1"}})

	for _, agent := range []string{"Twitterbot/1.0", "facebookexternalhit/1.1", "Mozilla/5.0 (compatible; Line/14.0)", "Slackbot-LinkExpanding 1.0", browserAgent} {
		bot(client, agent).Get("/only-you").AssertDontSee("secret confession")
		bot(client, agent).Get("/only-you/og.png").AssertOK()
	}
	room := findRoom(t, client, "only-you")
	if opened := roomOpens(t, client, room); opened != 0 {
		t.Fatalf("GET must never open it, got %d opens", opened)
	}

	reader := visitor(client)
	reader.Get("/only-you")
	reader.Post("/only-you/open", nil).AssertSee("secret confession")
	if opened := roomOpens(t, client, room); opened != 1 {
		t.Errorf("expected 1 open, got %d", opened)
	}
}

func TestLettersShowTheSenderAndOfferAReplyInsteadOfSharing(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/from-yui")
	owner.Post("/from-yui", url.Values{"f[plugin]": {"letter"}, "f[body]": {"happy birthday"}, "f[from]": {"Yui"}})
	visitor(client).Get("/from-yui").
		AssertSee("— Yui").
		AssertSee("Write back").
		AssertSeeHTML(`href="/new/letter"`).
		AssertDontSee("Share this room").
		AssertDontSee("Make your own room")

	owner = claim(client, "/no-name")
	owner.Post("/no-name", url.Values{"f[plugin]": {"letter"}, "f[body]": {"guess who"}})
	visitor(client).Get("/no-name").AssertSee("a secret someone")
	if page := owner.Get("/no-name").Body; strings.Count(page, "data-share-box>") != 1 {
		t.Errorf("the owner should see one share box, got %d", strings.Count(page, "data-share-box>"))
	}

	owner = claim(client, "/vote-me")
	owner.Post("/vote-me", url.Values{"f[plugin]": {"poll"}, "f[question]": {"Red or pink?"}, "l[choices][]": {"Red", "Pink"}})
	visitor(client).Get("/vote-me").AssertSee("Share this room").AssertDontSee("Write back")
}

func TestEmptyRoomsSuggestThreeThingsFromTheName(t *testing.T) {
	client := tests.New(t)
	page := claim(client, "/class-party").Get("/class-party").Body

	if !strings.Contains(page, "Picks for this room") || !strings.Contains(page, "More ideas (8)") {
		t.Fatal("expected the picks and the folded ideas")
	}
	if strings.Index(page, `value="poll"`) > strings.Index(page, `value="letter"`) {
		t.Error("expected the poll first for a party")
	}
}

func TestFirstComeRoomsOpenForTheFirstNPeople(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/first-three")
	owner.Post("/first-three", url.Values{
		"f[plugin]": {"letter"}, "f[body]": {"for the early birds"}, "f[who]": {"first"}, "f[open_limit]": {"3"},
	})
	if limit := findRoom(t, client, "first-three").OpenLimit; limit == nil || *limit != 3 {
		t.Fatalf("expected an open limit of 3, got %v", limit)
	}

	for _, left := range []string{"3", "2", "1"} {
		guest := visitor(client)
		guest.Get("/first-three").
			AssertSee("First 3 people only").
			AssertSee(left + " of 3 spots left").
			AssertDontSee("for the early birds")
		guest.Post("/first-three/open", nil).AssertSee("for the early birds")
	}

	late := visitor(client)
	late.Get("/first-three").AssertSee("All 3 spots are taken")
	late.Post("/first-three/open", nil).AssertDontSee("for the early birds")

	owner = claim(client, "/anyone")
	owner.Post("/anyone", url.Values{"f[plugin]": {"letter"}, "f[body]": {"hello all"}, "f[who]": {"anyone"}, "f[open_limit]": {"5"}})
	if findRoom(t, client, "anyone").OpenLimit != nil {
		t.Error("anyone means no limit")
	}
	visitor(client).Get("/anyone").AssertSee("hello all")

	owner = claim(client, "/too-many")
	owner.From("/too-many").Post("/too-many", url.Values{
		"f[plugin]": {"letter"}, "f[body]": {"x"}, "f[who]": {"first"}, "f[open_limit]": {"101"},
	}).AssertRedirectBackWithErrors("open_limit")
}

func TestTheWordCheckSaysFreeTakenOrYours(t *testing.T) {
	client := tests.New(t)
	client.Get("/check?f%5Bcode%5D=brand-new").AssertOK().
		AssertSeeHTML(`data-status="free"`).
		AssertSee("clk.jp/brand-new is free!")

	owner := claim(client, "/mine-now")
	owner.Get("/check?code=mine-now").AssertSeeHTML(`data-status="yours"`)
	visitor(client).Get("/check?code=https://clk.jp/mine-now").AssertSeeHTML(`data-status="taken"`).AssertSee("already taken")
	visitor(client).Get("/check?code=mine-now&ctx=peek").AssertSee("Take a peek")
	client.Get("/check?code=a%2Fb").AssertSeeHTML(`data-status="invalid"`)
	client.Get("/check?code=check").AssertSeeHTML(`data-status="invalid"`)
	client.Get("/check").AssertSeeHTML(`data-status="blank"`)

	if lookupLink(t, client, "brand-new") != nil {
		t.Error("checking a word must not create a room")
	}
}

func TestTheRightPasswordAlsoTakesASpot(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/pw-first")
	owner.Post("/pw-first", url.Values{
		"f[plugin]": {"letter"}, "f[body]": {"behind two doors"}, "f[secret]": {"pudding"}, "f[who]": {"first"}, "f[open_limit]": {"1"},
	})

	friend := visitor(client)
	friend.Get("/pw-first")
	friend.Post("/pw-first/unlock", url.Values{"f[answer]": {"pudding"}}).AssertSee("behind two doors")
}

func TestOwnersSeeASharePreviewAndDoNotLeaveFootprints(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/my-board")
	owner.Post("/my-board", url.Values{"f[plugin]": {"guestbook"}, "f[title]": {"Congrats!"}})

	for range 3 {
		owner.Get("/my-board").
			AssertSee("This is how it looks when shared").
			AssertSee("/my-board/og.png").
			AssertDontSee("Make your own room")
	}
	before := lookupLink(t, client, "my-board").Clicks
	visitor(client).Get("/my-board")
	after := lookupLink(t, client, "my-board").Clicks
	if before != 0 || after != 1 {
		t.Errorf("only visitors leave footprints: before %d, after %d", before, after)
	}
}

func TestAnExpiredClaimGoesToTheNextPerson(t *testing.T) {
	client := tests.New(t)
	claim(client, "/lapsed")

	client.Travel(models.ClaimHours*time.Hour + time.Minute)
	next := visitor(client)
	next.Get("/lapsed").AssertSee("You found this room first!")
	bot(client, "Twitterbot/1.0").Get("/lapsed")
	next.Get("/lapsed").AssertSee("You found this room first!")
}
