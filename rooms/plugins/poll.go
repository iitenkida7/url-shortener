package plugins

import (
	"math"
	"strconv"

	"app/rooms"
)

// Poll asks a question with 2–4 choices. One vote each; voters and the owner see the results.
type Poll struct{ rooms.Base }

const maxChoiceChars = 30

func (Poll) ID() string           { return "poll" }
func (Poll) Icon() string         { return "🗳" }
func (Poll) Name() string         { return "Poll" }
func (Poll) Tagline() string      { return "Ask a question with 2–4 choices. One vote each." }
func (Poll) Action() string       { return "Ask everyone" }
func (Poll) AcceptsEntries() bool { return true }
func (Poll) Closable() bool       { return true }

func (Poll) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	question, err := rooms.CheckText(in.Text("question"), rooms.MaxTitleChars, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	var choices []string
	for _, choice := range in.List("choices") {
		if len([]rune(choice)) > maxChoiceChars {
			return rooms.Placed{}, rooms.Problem("Each choice can be up to 30 characters.")
		}
		if rooms.ContainsURL(choice) {
			return rooms.Placed{}, rooms.Problem("Links can't go in text. Place a URL instead.")
		}
		choices = append(choices, choice)
	}
	choices = choices[:min(len(choices), 4)]
	if len(choices) < 2 {
		return rooms.Placed{}, rooms.Problem("Add at least 2 choices.")
	}
	return rooms.Placed{Data: map[string]any{"question": question, "choices": choices}}, nil
}

func (Poll) Entry(data map[string]any, in rooms.Input, _ rooms.EntryCtx) (rooms.NewEntry, error) {
	count := int64(len(stringsOf(data["choices"])))
	choice, ok := in.Number("entry_value")
	if !ok || choice < 0 || choice >= count {
		return rooms.NewEntry{}, rooms.Problem("Pick one of the choices.")
	}
	return rooms.NewEntry{Value: &choice}, nil
}

type pollChoice struct {
	Index int
	Text  string
	// Width is the bar's CSS width as the Rust template wrote it (67.0, or 0 before any vote); Percent is rounded.
	Width   string
	Percent int64
	Mine    bool
}

type pollDetail struct {
	Choices     []pollChoice
	ShowResults bool
}

func (Poll) Present(shown rooms.Shown) any {
	var total int64
	for _, n := range shown.Counts {
		total += n
	}
	mine := int64(-1)
	if e := firstEntry(shown); e != nil && e.HasValue {
		mine = e.Value
	}
	detail := pollDetail{ShowResults: shown.HasEntry || shown.IsOwner || shown.Closed}
	for i, text := range stringsOf(shown.Data["choices"]) {
		choice := pollChoice{Index: i, Text: text, Width: "0", Mine: mine == int64(i)}
		if total > 0 {
			var n int64
			if i < len(shown.Counts) {
				n = shown.Counts[i]
			}
			pct := math.Round(float64(n) * 100 / float64(total))
			choice.Width, choice.Percent = strconv.FormatFloat(pct, 'f', 1, 64), int64(pct)
		}
		detail.Choices = append(detail.Choices, choice)
	}
	return detail
}
