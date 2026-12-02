package plugins

import (
	"math/rand/v2"

	"app/rooms"
)

// Lottery is the retired lucky draw (merged into the amidakuji): everyone draws once, and in "while supplies
// last" mode a drawn item is gone. Kept only for rooms that already hold one.
type Lottery struct{ rooms.Base }

func (Lottery) ID() string     { return "lottery" }
func (Lottery) Icon() string   { return "🎲" }
func (Lottery) Name() string   { return "Lucky draw" }
func (Lottery) Action() string { return "Make a lucky draw" }
func (Lottery) Tagline() string {
	return "Who pays? Who sits where? Everyone draws once, and the results are public."
}
func (Lottery) Listed() bool         { return false }
func (Lottery) Gated() bool          { return false }
func (Lottery) AcceptsEntries() bool { return true }
func (Lottery) Closable() bool       { return true }

func (Lottery) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	items := in.List("items")
	items = items[:min(len(items), 10)]
	if len(items) < 2 {
		return rooms.Placed{}, rooms.Problem("Add at least 2 items.")
	}
	for _, item := range items {
		if len([]rune(item)) > 30 || rooms.ContainsURL(item) {
			return rooms.Placed{}, rooms.Problem("Each item can be up to 30 characters.")
		}
	}
	return rooms.Placed{Data: map[string]any{"items": items, "deck": in.Text("mode") == "deck"}}, nil
}

func (Lottery) Entry(data map[string]any, in rooms.Input, ctx rooms.EntryCtx) (rooms.NewEntry, error) {
	count := len(stringsOf(data["items"]))
	deck, _ := data["deck"].(bool)
	var left []int64
	for i := range count {
		if !deck || i >= len(ctx.Counts) || ctx.Counts[i] == 0 {
			left = append(left, int64(i))
		}
	}
	if len(left) == 0 {
		return rooms.NewEntry{}, rooms.Problem("Everything has been drawn!")
	}
	pick := left[rand.IntN(len(left))]
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, false)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	return rooms.NewEntry{Name: optionalText(name), Value: &pick}, nil
}

type lotteryItem struct {
	Text string
	Used bool
}

type lotteryResult struct {
	Entry rooms.Entry
	Item  string
}

type lotteryDetail struct {
	Deck    bool
	Left    int
	Mine    *rooms.Entry
	MyItem  string
	Items   []lotteryItem
	Results []lotteryResult
}

func (Lottery) Present(shown rooms.Shown) any {
	items := stringsOf(shown.Data["items"])
	deck, _ := shown.Data["deck"].(bool)
	drawn := 0
	for _, c := range shown.Counts {
		if c > 0 {
			drawn++
		}
	}
	d := lotteryDetail{Deck: deck, Left: len(items) - drawn, Mine: firstEntry(shown)}
	if d.Mine != nil {
		d.MyItem = itemAt(items, d.Mine.Value)
	}
	for i, item := range items {
		d.Items = append(d.Items, lotteryItem{Text: item, Used: deck && i < len(shown.Counts) && shown.Counts[i] > 0})
	}
	for _, e := range shown.Entries {
		d.Results = append(d.Results, lotteryResult{Entry: e, Item: itemAt(items, e.Value)})
	}
	return d
}
