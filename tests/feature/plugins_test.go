package feature_test

import (
	"encoding/json"
	"net/url"
	"slices"
	"strings"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

// place claims a room in a new browser and places something in it as its owner.
func place(t *testing.T, client *laraveltest.Client, code string, fields url.Values) *laraveltest.Client {
	t.Helper()
	owner := claim(client, "/"+code)
	owner.From("/"+code).Post("/"+code, fields).AssertRedirect("/" + code).AssertOK()
	if findRoom(t, client, code).IsEmpty() {
		t.Fatalf("%s was not placed", code)
	}
	return owner
}

func roomEntries(t *testing.T, client *laraveltest.Client, code string) []models.RoomEntry {
	t.Helper()
	entries, err := model.Query[models.RoomEntry]().WhereEq("room_id", findRoom(t, client, code).ID).OrderBy("id").Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	return entries
}

// legacyRoom turns a fresh room into one of a retired plugin, as placed before it retired.
func legacyRoom(t *testing.T, client *laraveltest.Client, code, plugin string, data map[string]any) {
	t.Helper()
	claim(client, "/"+code)
	encoded, _ := json.Marshal(data)
	err := model.Update(client.Context(), findRoom(t, client, code), db.Values{"plugin": plugin, "data": string(encoded), "locked_at": client.Now()})
	if err != nil {
		t.Fatal(err)
	}
}

func TestEveryPluginAppearsOnThePlaceScreen(t *testing.T) {
	client := tests.New(t)
	page := claim(client, "/catalog").Get("/catalog")

	for _, id := range []string{"letter", "affinity", "voice", "quiz", "guestbook", "poll", "amida", "cracker", "countdown", "musicbox", "url"} {
		page.AssertSeeHTML(`name="f[plugin]" value="` + id + `"`)
	}
	for _, id := range []string{"lottery", "omikuji"} {
		page.AssertDontSeeHTML(`name="f[plugin]" value="` + id + `"`)
	}
}

func TestLoveMatch(t *testing.T) {
	client := tests.New(t)
	owner := place(t, client, "match", url.Values{"f[plugin]": {"affinity"}, "f[owner_name]": {"ゆい"}})

	friend := visitor(client)
	friend.Get("/match").AssertSee("will see the name you enter")
	friend.Post("/match/entry", url.Values{"f[entry_name]": {"Mio"}}).
		AssertRedirect("/match").
		AssertSee("ゆい × Mio").
		AssertSee("%")
	owner.Get("/match").AssertSee("Who checked").AssertSee("Mio")
	visitor(client).Get("/match").AssertDontSee("Who checked")
}

func TestQuiz(t *testing.T) {
	client := tests.New(t)
	fields := url.Values{"f[plugin]": {"quiz"}, "f[quiz_title]": {"Yui Test"}}
	for i, q := range []string{"Food?", "Color?", "Pet?"} {
		n := string(rune('0' + i))
		fields.Set("f[q"+n+"]", q)
		fields["l[q"+n+"_choices][]"] = []string{"A", "B"}
		fields.Set("f[q"+n+"_answer]", "1")
	}
	place(t, client, "quiz", fields)

	taker := visitor(client)
	taker.Get("/quiz")
	taker.Post("/quiz/entry", url.Values{"f[a0]": {"1"}, "f[a1]": {"1"}, "f[a2]": {"0"}, "f[entry_name]": {"Mio"}}).
		AssertRedirect("/quiz").
		AssertSee("66").
		AssertSee("Ranking").
		AssertSee("Mio")
}

func TestQuizNeedsThreeQuestions(t *testing.T) {
	client := tests.New(t)
	owner := claim(client, "/short-quiz")

	owner.From("/short-quiz").Post("/short-quiz", url.Values{
		"f[plugin]": {"quiz"}, "f[quiz_title]": {"x"}, "f[q0]": {"Q"}, "l[q0_choices][]": {"A", "B"},
	}).AssertRedirectBackWithErrors("plugin")
}

func TestRetiredLotteryAndFortuneRoomsStillWork(t *testing.T) {
	client := tests.New(t)
	legacyRoom(t, client, "old-draw", "lottery", map[string]any{"items": []string{"Winner", "Safe"}, "deck": true})
	for range 2 {
		v := visitor(client)
		v.Get("/old-draw")
		v.Post("/old-draw/entry", url.Values{"f[entry_name]": {"x"}}).AssertRedirect("/old-draw")
	}
	var drawn []int64
	for _, e := range roomEntries(t, client, "old-draw") {
		drawn = append(drawn, *e.Value)
	}
	slices.Sort(drawn)
	if !slices.Equal(drawn, []int64{0, 1}) {
		t.Errorf("each item is drawn once, got %v", drawn)
	}

	table := make([]int, 100)
	for i := range table {
		table[i] = 5
	}
	legacyRoom(t, client, "old-fortune", "omikuji", map[string]any{
		"title": nil, "fortunes": []string{"You will see your fave"}, "luck": "cursed",
		"ranks": []string{"Great blessing", "Middle blessing", "Small blessing", "Blessing", "Future blessing", "Curse", "Great curse"},
		"table": table,
	})
	visitor(client).Get("/old-fortune").AssertSee("You will see your fave").AssertSee("Curse")

	owner := claim(client, "/new-draw")
	owner.From("/new-draw").Post("/new-draw", url.Values{"f[plugin]": {"lottery"}, "l[items][]": {"a", "b"}}).
		AssertRedirectBackWithErrors("plugin")
	client.Get("/new/omikuji").AssertNotFound()
}

func TestAmidakujiOneLinePerPerson(t *testing.T) {
	client := tests.New(t)
	place(t, client, "amida", url.Values{
		"f[plugin]": {"amida"}, "f[amida_title]": {"Who buys ice cream?"}, "l[goals][]": {"Pays", "Safe", "Safe too"},
	})
	data := findRoom(t, client, "amida").DataMap()
	if data["free"] != false || len(data["rungs"].([]any)) == 0 {
		t.Fatalf("unexpected ladder: %v", data)
	}

	first := visitor(client)
	first.Get("/amida").
		AssertSee("Who buys ice cream?").
		AssertSeeHTML(`name="f[line]" value="2"`).
		AssertDontSee("Pays")
	first.Post("/amida/entry", url.Values{"f[entry_name]": {"Yui"}, "f[line]": {"1"}}).AssertRedirect("/amida")
	mine := roomEntries(t, client, "amida")[0]
	if *mine.Value != 1 {
		t.Fatalf("expected line 1, got %d", *mine.Value)
	}
	goals := []string{"Pays", "Safe", "Safe too"}
	goal := goals[int((*mine.Body)[0]-'0')]
	first.Get("/amida").AssertSee("You got…").AssertSee(goal)

	second := visitor(client)
	second.Get("/amida").AssertDontSeeHTML(`name="f[line]" value="1"`).AssertSee("Yui")
	second.From("/amida").Post("/amida/entry", url.Values{"f[line]": {"1"}}).AssertRedirectBackWithErrors("entry")
	second.From("/amida").Post("/amida/entry", url.Values{"f[line]": {"9"}}).AssertRedirectBackWithErrors("entry")

	for _, line := range []string{"0", "2"} {
		v := visitor(client)
		v.Get("/amida")
		v.Post("/amida/entry", url.Values{"f[line]": {line}})
	}
	var reached []string
	for _, e := range roomEntries(t, client, "amida") {
		reached = append(reached, *e.Body)
	}
	slices.Sort(reached)
	if !slices.Equal(reached, []string{"0", "1", "2"}) {
		t.Errorf("every line reaches a different goal, got %v", reached)
	}
	late := visitor(client)
	late.Get("/amida").AssertSee("0 lines left").AssertSee("Pays")
	late.From("/amida").Post("/amida/entry", url.Values{"f[line]": {"0"}}).AssertRedirectBackWithErrors("entry")
}

func TestAmidakujiAnyoneAnyLineShowsOnlyYourResult(t *testing.T) {
	client := tests.New(t)
	place(t, client, "fortune", url.Values{"f[plugin]": {"amida"}, "l[goals][]": {"Great luck", "Bad luck"}, "f[mode]": {"free"}})

	a := visitor(client)
	a.Get("/fortune")
	a.WithoutRedirects().Post("/fortune/entry", url.Values{"f[line]": {"0"}}).AssertRedirect("/fortune")

	b := visitor(client)
	b.Get("/fortune").
		AssertSeeHTML(`name="f[line]" value="0"`).
		AssertDontSee("Great luck").
		AssertDontSee("Bad luck")
	b.WithoutRedirects().Post("/fortune/entry", url.Values{"f[line]": {"0"}}).AssertRedirect("/fortune")

	all := roomEntries(t, client, "fortune")
	if len(all) != 2 || *all[0].Body != *all[1].Body {
		t.Fatalf("same line, same result: %+v", all)
	}
	b.From("/fortune").Post("/fortune/entry", url.Values{"f[line]": {"1"}}).AssertRedirectBackWithErrors("entry")
}

func TestPartyPopperAddsUp(t *testing.T) {
	client := tests.New(t)
	place(t, client, "pop", url.Values{"f[plugin]": {"cracker"}, "f[honoree]": {"Yui"}})

	v := visitor(client)
	v.Get("/pop")
	v.Post("/pop/entry", url.Values{"f[entry_value]": {"30"}, "f[entry_name]": {"Mio"}})
	v.Post("/pop/entry", url.Values{"f[entry_value]": {"999"}})

	rows := roomEntries(t, client, "pop")
	if len(rows) != 1 || *rows[0].Value != 80 {
		t.Fatalf("taps add up on one row, 50 max per post: %+v", rows)
	}
	v.Get("/pop").AssertSee("Top celebrators").AssertSee("Mio")
}

func TestCountdown(t *testing.T) {
	client := tests.New(t)
	place(t, client, "grad", url.Values{"f[plugin]": {"countdown"}, "f[cd_title]": {"Graduation"}, "f[cd_at]": {"2030-03-01T09:00"}})

	v := visitor(client)
	v.Get("/grad").AssertSee("Mar 1, 2030 09:00").AssertSeeHTML(`data-cd="2030-03-01T00:00:00Z"`)
	v.Post("/grad/entry", url.Values{"f[entry_name]": {"Mio"}}).AssertRedirect("/grad").AssertSee("1 waiting together")
}

func TestMusicBox(t *testing.T) {
	client := tests.New(t)
	place(t, client, "song", url.Values{"f[plugin]": {"musicbox"}, "f[notes]": {"C4 E4 G4 - C5"}, "f[song_title]": {"For you"}})
	visitor(client).Get("/song").AssertSeeHTML(`data-music="C4 E4 G4 - C5"`)

	owner := claim(client, "/bad-song")
	owner.From("/bad-song").Post("/bad-song", url.Values{"f[plugin]": {"musicbox"}, "f[notes]": {"<script>"}}).
		AssertRedirectBackWithErrors("plugin")
}

func TestLetterVoiceBoardPollAndLinkRender(t *testing.T) {
	client := tests.New(t)
	place(t, client, "l", url.Values{"f[plugin]": {"letter"}, "f[body]": {"hi"}, "f[paper]": {"night"}})
	visitor(client).Get("/l").AssertSee("hi").AssertSeeHTML("background: #2a1838; color: #fff0fa;")

	place(t, client, "v", url.Values{"f[plugin]": {"voice"}, "f[voice_text]": {"yo"}, "f[voice]": {"cute"}})
	visitor(client).Get("/v").AssertSeeHTML(`data-speak="yo" data-pitch="1.8" data-rate="1.1"`)

	place(t, client, "g", url.Values{"f[plugin]": {"guestbook"}, "f[title]": {"Bday"}})
	visitor(client).Get("/g").AssertSee("Bday")

	place(t, client, "p", url.Values{"f[plugin]": {"poll"}, "f[question]": {"Q?"}, "l[choices][]": {"A", "B"}})
	visitor(client).Get("/p").AssertSee("Q?")

	owner := claim(client, "/u")
	owner.Post("/u", url.Values{"f[plugin]": {"url"}, "f[url]": {"example.com"}, "f[once]": {"1"}})
	visitor(client).Get("/u").AssertSee("Only the first person")
}

func TestEveryPluginFormRendersOnTheNewPage(t *testing.T) {
	client := tests.New(t)
	for _, id := range []string{"letter", "affinity", "voice", "quiz", "guestbook", "poll", "amida", "cracker", "countdown", "musicbox", "url"} {
		page := visitor(client).Get("/new/" + id).AssertOK().Body
		if strings.Contains(page, "ZgotmplZ") {
			t.Errorf("/new/%s escaped a value away", id)
		}
	}
}
