package plugins

import (
	"slices"

	"app/rooms"
)

// Omikuji is the retired fortune slips (merged into the amidakuji): the owner writes fortunes, and each visitor's
// result is fixed for the day. Kept only for rooms that already hold one.
type Omikuji struct{ rooms.Base }

// omikujiRanks are translation keys, from great blessing to great curse.
var omikujiRanks = []string{
	"Great blessing", "Middle blessing", "Small blessing", "Blessing", "Future blessing", "Curse", "Great curse",
}

// omikujiTable is a hundred draws' worth of ranks (indexes into omikujiRanks) for a luck mix.
func omikujiTable(luck string) []int {
	weights := [7]int{15, 20, 20, 20, 12, 10, 3}
	switch luck {
	case "lucky":
		weights = [7]int{55, 20, 10, 10, 5, 0, 0}
	case "cursed":
		weights = [7]int{0, 0, 0, 0, 0, 70, 30}
	}
	var table []int
	for rank, w := range weights {
		for range w {
			table = append(table, rank)
		}
	}
	return table
}

func (Omikuji) ID() string      { return "omikuji" }
func (Omikuji) Icon() string    { return "🔮" }
func (Omikuji) Name() string    { return "Fortune slips" }
func (Omikuji) Tagline() string { return "Write your own fortunes. Everyone gets one draw a day." }
func (Omikuji) Action() string  { return "Make fortune slips" }
func (Omikuji) Listed() bool    { return false }
func (Omikuji) Gated() bool     { return false }

func (Omikuji) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	title, err := rooms.CheckText(in.Text("omikuji_title"), 40, false)
	if err != nil {
		return rooms.Placed{}, err
	}
	fortunes := in.List("fortunes")
	fortunes = fortunes[:min(len(fortunes), 10)]
	if len(fortunes) == 0 {
		return rooms.Placed{}, rooms.Problem("Write at least one fortune.")
	}
	for _, f := range fortunes {
		if len([]rune(f)) > 60 || rooms.ContainsURL(f) {
			return rooms.Placed{}, rooms.Problem("Each fortune can be up to 60 characters.")
		}
	}
	luck := in.Text("luck")
	if !slices.Contains([]string{"normal", "lucky", "cursed"}, luck) {
		luck = "normal"
	}
	return rooms.Placed{Data: map[string]any{
		"title": nullable(title), "fortunes": fortunes, "ranks": omikujiRanks, "table": omikujiTable(luck), "luck": luck,
	}}, nil
}

type omikujiDetail struct {
	// Rank is today's rank for this visitor, as an index; RankName is its translation key.
	Rank     int64
	RankName string
	Message  string
}

func (Omikuji) Present(shown rooms.Shown) any {
	table, _ := shown.Data["table"].([]any)
	fortunes := stringsOf(shown.Data["fortunes"])
	ranks := stringsOf(shown.Data["ranks"])
	var d omikujiDetail
	if len(table) > 0 {
		d.Rank, _ = intOf(table[int(shown.DailySeed%100)%len(table)])
	}
	d.RankName = itemAt(ranks, d.Rank)
	if len(fortunes) > 0 {
		d.Message = fortunes[int(shown.DailySeed/100)%len(fortunes)]
	}
	return d
}
