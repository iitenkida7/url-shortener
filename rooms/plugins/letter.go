package plugins

import (
	"slices"

	"app/rooms"
)

// Letter leaves a note. It pairs well with the opening rules (time capsule, first N, password).
type Letter struct{ rooms.Base }

const maxFromChars = 20

var papers = []string{"pink", "lavender", "mint", "lemon", "night"}

func (Letter) ID() string      { return "letter" }
func (Letter) Icon() string    { return "💌" }
func (Letter) Name() string    { return "Letter" }
func (Letter) Tagline() string { return "Leave a message only people with the link can read." }
func (Letter) Action() string  { return "Write a letter" }

func (Letter) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	body, err := rooms.CheckText(in.Text("body"), rooms.MaxTextChars, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	paper := in.Text("paper")
	if !slices.Contains(papers, paper) {
		paper = papers[0]
	}
	// The sender is optional; without one the letter is signed "a secret someone".
	from, err := rooms.CheckText(in.Text("from"), maxFromChars, false)
	if err != nil {
		return rooms.Placed{}, err
	}
	return rooms.Placed{Data: map[string]any{"body": body, "paper": paper, "from": nullable(from)}}, nil
}

type letterDetail struct{ Background, Color string }

var paperColors = map[string]letterDetail{
	"pink":     {"#ffe0ee", "#3a1d48"},
	"lavender": {"#ece4ff", "#3a1d48"},
	"mint":     {"#d9f7ef", "#1d3a35"},
	"lemon":    {"#fff4cc", "#3d3214"},
	"night":    {"#2a1838", "#fff0fa"},
}

func (Letter) Present(shown rooms.Shown) any {
	paper, _ := shown.Data["paper"].(string)
	if colors, ok := paperColors[paper]; ok {
		return colors
	}
	return paperColors["pink"]
}
