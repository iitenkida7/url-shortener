package rooms

import (
	"strings"
	"testing"
	"time"
)

func TestRoomCodes(t *testing.T) {
	for _, code := range []string{"a", "sakura", "ゆいの誕プレ", "2026-卒業", "abc_123", "v1.0"} {
		if !ValidCode(code) {
			t.Errorf("%q should be a valid room", code)
		}
	}
	for _, code := range []string{"", ".hidden", "a/b", "has space", "shorten", "UP", "check", "推し♡", strings.Repeat("x", 33)} {
		if ValidCode(code) {
			t.Errorf("%q should not be a room", code)
		}
	}
}

func TestPathsEncodeEverythingButUnreservedCharacters(t *testing.T) {
	if got := Path("すき"); got != "/%E3%81%99%E3%81%8D" {
		t.Errorf("got %s", got)
	}
	if got := Path("a-b_c.d~e"); got != "/a-b_c.d~e" {
		t.Errorf("got %s", got)
	}
}

func TestDetectsLinksInText(t *testing.T) {
	for _, text := range []string{"see https://x.com", "www.example.com", "example.com", "go to bit.ly/x", "EXAMPLE.JP"} {
		if !ContainsURL(text) {
			t.Errorf("%q has a link", text)
		}
	}
	for _, text := range []string{"おめでとう！", "3.14 is pi", "v1.2 released", "ok...", "e.g. this"} {
		if ContainsURL(text) {
			t.Errorf("%q has no link", text)
		}
	}
}

func TestChecksText(t *testing.T) {
	if _, err := CheckText("  ", 10, true); err == nil {
		t.Error("required text can't be blank")
	}
	if text, err := CheckText("  ", 10, false); err != nil || text != "" {
		t.Errorf("optional blank text is empty, got %q %v", text, err)
	}
	if _, err := CheckText("あいうえおか", 5, true); err == nil {
		t.Error("too long")
	}
	if _, err := CheckText(strings.Repeat("a\n", 12)+"a", 280, true); err == nil {
		t.Error("too many lines")
	}
}

func TestValidatesStickers(t *testing.T) {
	if got, err := CheckStickers(nil); err != nil || got != "" {
		t.Errorf("no stickers: %q %v", got, err)
	}
	if got, _ := CheckStickers([]string{"🎀", "🎀", "🍓"}); got != "🎀 🍓" {
		t.Errorf("got %q", got)
	}
	if _, err := CheckStickers([]string{"💩"}); err == nil {
		t.Error("unknown sticker")
	}
	if _, err := CheckStickers([]string{"🎀", "🍓", "🫧", "🦋"}); err == nil {
		t.Error("too many stickers")
	}
}

func TestOpeningTimesAreInTheDisplayZoneAndTheFuture(t *testing.T) {
	tokyo := time.FixedZone("JST", 9*60*60)
	now := time.Date(2026, 12, 1, 0, 0, 0, 0, time.UTC)

	at, err := CheckOpensAt("2030-03-01T09:00", tokyo, now)
	if err != nil || !at.Equal(time.Date(2030, 3, 1, 0, 0, 0, 0, time.UTC)) {
		t.Errorf("got %v %v", at, err)
	}
	if at, err := CheckOpensAt("", tokyo, now); at != nil || err != nil {
		t.Error("blank is no opening time")
	}
	for _, value := range []string{"yesterday", "2001-01-01T00:00", "2040-01-01T00:00"} {
		if _, err := CheckOpensAt(value, tokyo, now); err == nil {
			t.Errorf("%q should be rejected", value)
		}
	}
}

func TestSecretsMatchTheRustHashesAndIgnoreCaseAndSpaces(t *testing.T) {
	key := "base64:dGVzdGtleXRlc3RrZXl0ZXN0a2V5dGVzdGtleTEyMzQ="
	for answer, want := range map[string]string{
		"Hello World":       "abe6001bbfad8726436d5fa48c7f7e1d",
		" strawberry MILK ": "4ca9942c8221cf3febc5c06a763c5215",
		"ぷり　ん":              "d85a757a6be681d2167d38fd2cc0d97f",
	} {
		if got := secretHash(key, answer); got != want {
			t.Errorf("secretHash(%q) = %s, want %s", answer, got, want)
		}
	}
	if secretHash(key, "hello") == secretHash(key, "hallo") {
		t.Error("different answers must differ")
	}
}

func TestSuggestsByWordsInTheRoomName(t *testing.T) {
	Plugins = []Plugin{stub{id: "letter"}, stub{id: "affinity"}, stub{id: "guestbook"}, stub{id: "poll"}, stub{id: "countdown"}, stub{id: "lottery", retired: true}}
	t.Cleanup(func() { Plugins = nil })

	if got := Suggest("2年B組の打ち上げ"); got != [3]string{"poll", "amida", "guestbook"} {
		t.Errorf("got %v", got)
	}
	if got := Suggest("ゆいの誕プレ"); got != [3]string{"guestbook", "cracker", "letter"} {
		t.Errorf("got %v", got)
	}
	if got := Suggest("xyz"); got != [3]string{"letter", "poll", "guestbook"} {
		t.Errorf("got %v", got)
	}
	var ids []string
	for _, info := range CatalogFor("卒業式") {
		ids = append(ids, info.ID)
	}
	if strings.Join(ids, ",") != "guestbook,letter,countdown,affinity,poll" {
		t.Errorf("got %v", ids)
	}
}

type stub struct {
	id      string
	retired bool
}

func (s stub) ID() string                                            { return s.id }
func (stub) Icon() string                                            { return "" }
func (stub) Name() string                                            { return "" }
func (stub) Tagline() string                                         { return "" }
func (stub) Action() string                                          { return "" }
func (s stub) Listed() bool                                          { return !s.retired }
func (stub) Gated() bool                                             { return true }
func (stub) Place(Input, Ctx) (Placed, error)                        { return Placed{}, nil }
func (stub) AcceptsEntries() bool                                    { return false }
func (stub) OneEntryPerVisitor() bool                                { return true }
func (stub) MaxEntries() int                                         { return 300 }
func (stub) Closable() bool                                          { return false }
func (stub) EntriesPublic() bool                                     { return true }
func (stub) Accumulates() bool                                       { return false }
func (stub) Entry(map[string]any, Input, EntryCtx) (NewEntry, error) { return NewEntry{}, nil }
