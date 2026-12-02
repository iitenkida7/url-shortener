package plugins

import (
	"time"

	"app/rooms"
)

// Countdown counts down to a birthday, a concert or graduation. Visitors press "I'm waiting too", and at zero
// it says how many people waited together.
type Countdown struct{ rooms.Base }

func (Countdown) ID() string     { return "countdown" }
func (Countdown) Icon() string   { return "⏰" }
func (Countdown) Name() string   { return "Countdown" }
func (Countdown) Action() string { return "Count down together" }
func (Countdown) Tagline() string {
	return "Count down to a birthday, a concert or graduation — together."
}
func (Countdown) Gated() bool          { return false }
func (Countdown) AcceptsEntries() bool { return true }

func (Countdown) Place(in rooms.Input, ctx rooms.Ctx) (rooms.Placed, error) {
	title, err := rooms.CheckText(in.Text("cd_title"), 40, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	at, err := rooms.CheckOpensAt(in.Text("cd_at"), ctx.Settings.Zone(), ctx.Now)
	if err != nil {
		return rooms.Placed{}, err
	}
	if at == nil {
		return rooms.Placed{}, rooms.Problem("Pick a valid date and time.")
	}
	return rooms.Placed{Data: map[string]any{"title": title, "at": at.UTC().Format(time.RFC3339Nano)}}, nil
}

func (Countdown) Entry(_ map[string]any, in rooms.Input, _ rooms.EntryCtx) (rooms.NewEntry, error) {
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, false)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	one := int64(1)
	return rooms.NewEntry{Name: optionalText(name), Value: &one}, nil
}
