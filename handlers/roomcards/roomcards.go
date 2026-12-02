// Package roomcards serves a room's share image, /{code}/og.png. It teases what's inside without showing it:
// never a letter's text, and nothing more than the opening rule for a gated room.
package roomcards

import (
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/web"

	"app/models"
	"app/support/og"
)

func Show(r *web.Request) *web.Response {
	code := r.PathValue("code")
	footer := og.DisplayHost(r) + "/" + code
	link, err := models.FindLink(r, code)
	if err != nil {
		return web.Fail(err)
	}
	var room *models.Room
	if link != nil && link.IsRoom() {
		if room, err = models.RoomFor(r, link); err != nil {
			return web.Fail(err)
		}
	}

	if room == nil || room.IsEmpty() {
		ja := isJapanese(code)
		subtitle := pick(ja, "Still empty. First to open it owns it 👀", "まだ空いてる。最初に開いた人のもの")
		if link != nil && link.IsRoom() {
			subtitle = pick(ja, "Someone found it first… still empty 🫧", "誰かが見つけたけど、まだ空っぽ")
		}
		return og.Image(r, og.Card{
			Eyebrow:  pick(ja, "EMPTY ROOM", "空き部屋"),
			Title:    "clk.jp/" + code,
			Subtitle: subtitle,
			Footer:   footer,
			Colors:   og.Theme("empty"),
		}, 300)
	}

	data := room.DataMap()
	encoded, _ := json.Marshal(data)
	ja := isJapanese(code) || isJapanese(string(encoded))
	now := date.Now(r)
	opensLater := room.OpensAt != nil && room.OpensAt.After(now)
	gated := opensLater || room.Secret != nil || room.OpenLimit != nil

	t := teaser(room.Plugin, data, code, ja, gated)
	switch {
	case room.Secret != nil:
		t.subtitle = pick(ja, "🔐 You need the password", "合言葉がないと開けられない")
	case opensLater:
		at := room.OpensAt.In(tokyo())
		t.subtitle = pick(ja, fmt.Sprintf("⏳ Opens %d-%02d-%02d", at.Year(), at.Month(), at.Day()),
			fmt.Sprintf("%d月%d日まで開けられないタイムカプセル", at.Month(), at.Day()))
	case room.OpenLimit != nil && *room.OpenLimit == 1:
		t.subtitle = pick(ja, "💣 Only the first person can see it", "最初に開けた1人だけが見られる")
	case room.OpenLimit != nil:
		limit := *room.OpenLimit
		t.subtitle = pick(ja, fmt.Sprintf("Only the first %d people can see it", limit), fmt.Sprintf("先着%d人だけが見られる", limit))
	}
	if strings.TrimSpace(t.title) == "" {
		t.title = "clk.jp/" + code
	}

	return og.Image(r, og.Card{
		Eyebrow:  t.eyebrow,
		Title:    t.title,
		Subtitle: t.subtitle,
		Footer:   footer,
		Colors:   og.Theme(room.Plugin),
	}, 86_400)
}

type card struct{ eyebrow, title, subtitle string }

func teaser(plugin string, data map[string]any, code string, ja, gated bool) card {
	text := func(key string) string {
		s, _ := data[key].(string)
		return s
	}
	textOr := func(key, en, jp string) string {
		if s, ok := data[key].(string); ok {
			return s
		}
		return pick(ja, en, jp)
	}
	count := func(key string) int {
		list, _ := data[key].([]any)
		return len(list)
	}

	switch plugin {
	case "letter":
		return card{pick(ja, "LETTER", "手紙"), pick(ja, "You've got a letter 💌", "手紙が届いてるよ"),
			pick(ja, "Only people with the link can read it", "URLを知ってる人だけが読める")}
	case "voice":
		return card{pick(ja, "VOICE MESSAGE", "ボイスメッセージ"), pick(ja, "You've got a voice message", "ボイスメッセージが届いてるよ"),
			pick(ja, "Tap to play 🎙", "タップして再生してね")}
	case "affinity":
		return card{pick(ja, "LOVE MATCH", "相性診断"),
			pick(ja, fmt.Sprintf("How compatible are you with %s?", text("name")), fmt.Sprintf("%sとの相性は？", text("name"))),
			pick(ja, "Type your name and find out 💘", "名前を入れて診断してみて")}
	case "quiz":
		n := count("questions")
		return card{pick(ja, "QUIZ", "クイズ"), text("title"),
			pick(ja, fmt.Sprintf("%d questions. How many can you get?", n), fmt.Sprintf("全%d問。何点とれる？", n))}
	case "guestbook":
		return card{pick(ja, "MESSAGE BOARD", "寄せ書き"), text("title"), pick(ja, "Write one line ✍️", "ひとこと書いてね")}
	case "poll":
		var choices []string
		list, _ := data["choices"].([]any)
		for _, choice := range list {
			if s, ok := choice.(string); ok {
				choices = append(choices, s)
			}
		}
		return card{pick(ja, "POLL", "投票"), text("question"), strings.Join(choices, " / ")}
	case "amida":
		n := count("goals")
		return card{pick(ja, "AMIDAKUJI", "あみだくじ"), textOr("title", "Pick a line!", "どの線にする？"),
			pick(ja, fmt.Sprintf("%d lines. Where will you end up?", n), fmt.Sprintf("全%d本。どこに着く？", n))}
	case "lottery":
		return card{pick(ja, "LUCKY DRAW", "くじ引き"), pick(ja, "What will you draw?", "なにが出るかな？"),
			pick(ja, "Everyone gets one draw 🎲", "1人1回引けるよ")}
	case "omikuji":
		return card{pick(ja, "FORTUNE", "おみくじ"), textOr("title", "Today's fortune", "今日のおみくじ"),
			pick(ja, "One draw a day 🔮", "1日1回引けるよ")}
	case "cracker":
		return card{pick(ja, "CONGRATS", "お祝い"),
			pick(ja, fmt.Sprintf("Congrats, %s!", text("honoree")), fmt.Sprintf("%s おめでとう！", text("honoree"))),
			pick(ja, "Mash the popper to celebrate 🎉", "みんなでクラッカーを鳴らそう")}
	case "countdown":
		when := ""
		if at, err := time.Parse(time.RFC3339, text("at")); err == nil {
			at = at.In(tokyo())
			when = pick(ja, fmt.Sprintf("%d-%02d-%02d", at.Year(), at.Month(), at.Day()), fmt.Sprintf("%d年%d月%d日", at.Year(), at.Month(), at.Day()))
		}
		return card{pick(ja, "COUNTDOWN", "カウントダウン"), text("title"), when}
	case "musicbox":
		title := pick(ja, "A melody is waiting", "メロディが届いてるよ")
		if !gated {
			title = textOr("title", "A melody is waiting", "メロディが届いてるよ")
		}
		return card{pick(ja, "MUSIC BOX", "オルゴール"), title, pick(ja, "Turn your sound on 🎵", "音を出して聞いてね")}
	case "url":
		return card{pick(ja, "LINK", "リンク"), pick(ja, "This room leads somewhere", "この部屋はどこかにつながってる"),
			pick(ja, "Open it to see where", "開いてたしかめて")}
	}
	return card{"", "clk.jp/" + code, ""}
}

// pick chooses Japanese for a room whose name or content is Japanese, English otherwise.
func pick(ja bool, en, jp string) string {
	if ja {
		return jp
	}
	return en
}

func isJapanese(text string) bool {
	for _, c := range text {
		if (c >= 0x3040 && c <= 0x30ff) || (c >= 0x3400 && c <= 0x9fff) || (c >= 0xff00 && c <= 0xffef) {
			return true
		}
	}
	return false
}

func tokyo() *time.Location {
	if zone, err := time.LoadLocation("Asia/Tokyo"); err == nil {
		return zone
	}
	return time.UTC
}
