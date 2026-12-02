package plugins

import "app/rooms"

// Cracker is a party popper: everyone mashes the button to send congrats. It shows the total and the top three.
type Cracker struct{ rooms.Base }

// maxTapsPerPost caps the taps one submission can add.
const maxTapsPerPost = 50

func (Cracker) ID() string     { return "cracker" }
func (Cracker) Icon() string   { return "🎉" }
func (Cracker) Name() string   { return "Party popper" }
func (Cracker) Action() string { return "Celebrate someone" }
func (Cracker) Tagline() string {
	return "Everyone mashes the button to send congrats. Watch the counter go up."
}
func (Cracker) Gated() bool          { return false }
func (Cracker) AcceptsEntries() bool { return true }
func (Cracker) Accumulates() bool    { return true }
func (Cracker) MaxEntries() int      { return 1000 }

func (Cracker) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	honoree, err := rooms.CheckText(in.Text("honoree"), rooms.MaxNameChars, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	message, err := rooms.CheckText(in.Text("cracker_message"), rooms.MaxEntryChars, false)
	if err != nil {
		return rooms.Placed{}, err
	}
	return rooms.Placed{Data: map[string]any{"honoree": honoree, "message": nullable(message)}}, nil
}

func (Cracker) Entry(_ map[string]any, in rooms.Input, _ rooms.EntryCtx) (rooms.NewEntry, error) {
	taps, ok := in.Number("entry_value")
	if !ok {
		taps = 1
	}
	taps = min(max(taps, 1), maxTapsPerPost)
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, false)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	return rooms.NewEntry{Name: optionalText(name), Value: &taps}, nil
}

type crackerDetail struct{ Top []rooms.Entry }

func (Cracker) Present(shown rooms.Shown) any {
	return crackerDetail{Top: byValueDesc(shown.Entries, 3)}
}
