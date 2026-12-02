package plugins

import "app/rooms"

// Guestbook is a message board: everyone with the link writes one line, until the owner closes it.
type Guestbook struct{ rooms.Base }

func (Guestbook) ID() string           { return "guestbook" }
func (Guestbook) Icon() string         { return "🖊" }
func (Guestbook) Name() string         { return "Message board" }
func (Guestbook) Tagline() string      { return "Everyone with the link writes one line. Perfect for birthdays." }
func (Guestbook) Action() string       { return "Collect messages" }
func (Guestbook) AcceptsEntries() bool { return true }
func (Guestbook) Closable() bool       { return true }

func (Guestbook) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	title, err := rooms.CheckText(in.Text("title"), rooms.MaxTitleChars, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	return rooms.Placed{Data: map[string]any{"title": title}}, nil
}

func (Guestbook) Entry(_ map[string]any, in rooms.Input, _ rooms.EntryCtx) (rooms.NewEntry, error) {
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, false)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	body, err := rooms.CheckText(in.Text("entry_body"), rooms.MaxEntryChars, true)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	sticker, err := rooms.CheckStickers(in.List("entry_sticker"))
	if err != nil {
		return rooms.NewEntry{}, err
	}
	return rooms.NewEntry{Name: optionalText(name), Body: &body, Sticker: optionalText(sticker)}, nil
}
