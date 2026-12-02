package plugins

import (
	"crypto/sha256"
	"encoding/binary"
	"strings"
	"unicode"

	"app/rooms"
)

// Affinity is a love match: the owner leaves a name, visitors type theirs and get a score that's always the same
// for the same pair. Only the owner sees who checked, and the form says so.
type Affinity struct{ rooms.Base }

func (Affinity) ID() string     { return "affinity" }
func (Affinity) Icon() string   { return "💘" }
func (Affinity) Name() string   { return "Love match" }
func (Affinity) Action() string { return "Make a love match" }
func (Affinity) Tagline() string {
	return "Friends type their name to see how compatible you are. You see who checked."
}
func (Affinity) Gated() bool              { return false }
func (Affinity) AcceptsEntries() bool     { return true }
func (Affinity) OneEntryPerVisitor() bool { return false }
func (Affinity) EntriesPublic() bool      { return false }

func (Affinity) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	name, err := rooms.CheckText(in.Text("owner_name"), rooms.MaxNameChars, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	return rooms.Placed{Data: map[string]any{"name": name}}, nil
}

func (Affinity) Entry(data map[string]any, in rooms.Input, _ rooms.EntryCtx) (rooms.NewEntry, error) {
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, true)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	owner, _ := data["name"].(string)
	score := AffinityScore(owner, name)
	return rooms.NewEntry{Name: &name, Value: &score}, nil
}

type affinityDetail struct {
	Latest  *rooms.Entry
	Ranking []rooms.Entry
}

func (Affinity) Present(shown rooms.Shown) any {
	return affinityDetail{Latest: firstEntry(shown), Ranking: byValueDesc(shown.Entries, 0)}
}

// AffinityScore gives two names (in either order, ignoring case and spaces) a score from 1 to 100.
func AffinityScore(a, b string) int64 {
	x, y := normalizeName(a), normalizeName(b)
	if x > y {
		x, y = y, x
	}
	digest := sha256.Sum256([]byte("clk.jp/affinity|" + x + "|" + y))
	raw := int64(binary.BigEndian.Uint16(digest[:2])) % 100
	// Few very low scores, so the game stays fun...
	if raw < 15 {
		return raw + 1
	}
	return 40 + (raw-15)*60/85
}

func normalizeName(name string) string {
	var b strings.Builder
	for _, c := range name {
		switch {
		case unicode.IsSpace(c):
		case c == 'İ':
			b.WriteString("i̇")
		default:
			b.WriteRune(unicode.ToLower(c))
		}
	}
	return b.String()
}
