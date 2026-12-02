package og_test

import (
	"bytes"
	"slices"
	"strings"
	"testing"

	"app/support/og"
	"app/tests"
)

func TestDropsEmojiFromCardText(t *testing.T) {
	for in, want := range map[string]string{
		"You've got a letter 💌": "You've got a letter",
		"Put anything ✦ 手紙・ボイス": "Put anything 手紙・ボイス",
		"卒業式🌸":                  "卒業式",
	} {
		if got := og.Plain(in); got != want {
			t.Errorf("Plain(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestWrapsLongTitlesIntoTwoLines(t *testing.T) {
	cases := []struct {
		text  string
		limit int
		want  []string
	}{
		{"short", 20, []string{"short"}},
		{"URLのうしろに、なんでも置ける。", 26, []string{"URLのうしろに、", "なんでも置ける。"}},
		{"パーティーのリップどっちがいい？", 26, []string{"パーティーの", "リップどっちがいい？"}},
	}
	for _, c := range cases {
		if got := og.Wrap(c.text, c.limit); !slices.Equal(got, c.want) {
			t.Errorf("Wrap(%q) = %q, want %q", c.text, got, c.want)
		}
	}

	lines := og.Wrap(strings.Repeat("あ", 30), 20)
	if len(lines) != 2 || !strings.HasSuffix(lines[1], "…") {
		t.Errorf("long title wrapped as %q", lines)
	}
}

func TestRendersAPNG(t *testing.T) {
	client := tests.New(t)

	png, err := og.PNG(client.Context(), og.Card{
		Eyebrow:  "LETTER",
		Title:    "手紙が届いてるよ <&>",
		Subtitle: "URLを知ってる人だけが読める",
		Footer:   "clk.jp/ゆいの誕プレ",
		Colors:   og.Theme("letter"),
	})
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.HasPrefix(png, []byte("\x89PNG\r\n\x1a\n")) {
		t.Error("not a PNG")
	}
}
