package home

import (
	"go.laravel.com/web"

	"app/lang"
	"app/models"
	"app/rooms"
	"app/services"
	"app/support/abuse"
)

type Page struct {
	Catalog          []rooms.Info
	Created          *models.Link
	Recent           []models.Link
	TurnstileSiteKey string
	HeroStickers     []HeroSticker
	Ideas            []string
	Openers          []Opener
	Steps            []Step
	FAQ              []Question
}

type HeroSticker struct{ Icon, Style string }
type Opener struct{ Icon, Name, Desc string }
type Step struct{ Icon, Title, Text string }
type Question struct{ Q, A string }

func Show(r *web.Request) *web.Response {
	abuse.MarkFormShown(r)

	createdCode, _ := r.Session().Value[string]("created")
	created, err := models.FindLink(r, createdCode)
	if err != nil {
		return web.Fail(err)
	}

	recent := []models.Link{}
	codes, _ := r.Session().Value[[]string]("recent")
	for _, code := range codes {
		if code == createdCode {
			continue
		}
		link, err := models.FindLink(r, code)
		if err != nil {
			return web.Fail(err)
		}
		if link != nil && link.IsActive {
			recent = append(recent, *link)
		}
	}

	shortener := services.From(r).Shortener
	siteKey := ""
	if shortener.Turnstile() {
		siteKey = shortener.TurnstileSiteKey
	}

	return web.View("home", Page{
		Catalog:          rooms.Catalog(),
		Created:          created,
		Recent:           recent,
		TurnstileSiteKey: siteKey,
		HeroStickers:     heroStickers,
		Ideas:            ideas(lang.From(r)),
		Openers:          openers,
		Steps:            steps,
		FAQ:              faq,
	})
}

var heroStickers = []HeroSticker{
	{"🎀", "top:6%; left:6%; --r: -10deg; animation: floaty 3s ease-in-out infinite"},
	{"💌", "top:14%; right:7%; --r: 8deg; animation: floaty 4s ease-in-out infinite"},
	{"🫧", "top:52%; left:3%; --r: -4deg; animation: floaty 5s ease-in-out infinite"},
	{"🍓", "top:60%; right:4%; --r: 12deg; animation: floaty 3s ease-in-out infinite"},
	{"⭐", "top:2%; left:46%; --r: -6deg; animation: floaty 4s ease-in-out infinite"},
}

func ideas(locale lang.Locale) []string {
	if locale == lang.Ja {
		return []string{"ゆいの誕プレ", "3年B組の寄せ書き", "秘密の手紙", "どっちのリップ", "推しの生誕祭"}
	}
	return []string{"yui-birthday", "class-of-2026", "secret-letter", "which-lip", "my-crush-quiz"}
}

var openers = []Opener{
	{"⏳", "Time capsule", "Can't be opened until the date you pick."},
	{"🎟", "First N people", "Only the first few people can see it — you pick how many."},
	{"🔐", "Password", "Only people who answer your riddle get in."},
}

var steps = []Step{
	{"🔤", "Pick a word", "Type anything after clk.jp/ — Japanese works too. If nobody has opened it yet, it's yours."},
	{"📦", "Put something inside", "Choose a letter, voice, poll, board or link. Once placed, it can't be changed."},
	{"📮", "Send the link", "Share it with your bestie, your class, or your crush. Only people with the link can see it."},
}

var faq = []Question{
	{"Is it really free with no sign-up?", "Yes. No account or login. Your browser remembers which rooms are yours, so use the same browser to manage them."},
	{"Who owns a room?", "The first person to open clk.jp/your-word in a browser. They have 24 hours to put something inside; if they don't, the next person to open it gets the room."},
	{"Can I change or delete what I placed?", "No — once it's placed, nobody can change it, not even you. That's the point, so think before you place it."},
	{"Who can see my room?", "Anyone who knows the URL. Rooms aren't listed anywhere, but don't put anything you'd hate to see screenshotted."},
	{"What if someone posts something mean?", "Tap “Report this room”. When several people report a room it's hidden automatically, and we take down rooms that break the rules."},
	{"Which clicks are counted?", "Only clicks by people. Bots such as search engines and social previews, and rapid repeat clicks by the same person, are excluded. IP addresses are never stored — they’re turned into an irreversible hash used only to count unique visitors."},
}
