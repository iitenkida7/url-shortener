package plugins

import (
	"strings"

	"app/rooms"
)

// MusicBox plays a melody tapped on the keyboard (or a public-domain classic) in the browser with Web Audio.
type MusicBox struct{ rooms.Base }

const maxNotes = 96

type musicPreset struct{ id, notes string }

var musicPresets = []musicPreset{
	{"birthday", "G4 G4 A4 G4 C5 B4 - G4 G4 A4 G4 D5 C5 - G4 G4 G5 E5 C5 B4 A4 - F5 F5 E5 C5 D5 C5"},
	{"twinkle", "C4 C4 G4 G4 A4 A4 G4 - F4 F4 E4 E4 D4 D4 C4 - G4 G4 F4 F4 E4 E4 D4 - G4 G4 F4 F4 E4 E4 D4"},
	{"joy", "E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 E4 D4 D4 - E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 D4 C4 C4"},
}

func (MusicBox) ID() string     { return "musicbox" }
func (MusicBox) Icon() string   { return "🎵" }
func (MusicBox) Name() string   { return "Music box" }
func (MusicBox) Action() string { return "Compose a melody" }
func (MusicBox) Tagline() string {
	return "Tap out a melody (or pick a classic) and it plays like a music box."
}

func (MusicBox) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	notes := in.Text("notes")
	if notes == "" {
		for _, preset := range musicPresets {
			if preset.id == in.Text("preset") {
				notes = preset.notes
			}
		}
	}
	notes = strings.Join(strings.Fields(notes), " ")
	if !validNotes(notes) {
		return rooms.Placed{}, rooms.Problem("Tap a melody on the keyboard (up to 96 notes).")
	}
	title, err := rooms.CheckText(in.Text("song_title"), 40, false)
	if err != nil {
		return rooms.Placed{}, err
	}
	message, err := rooms.CheckText(in.Text("mb_message"), rooms.MaxEntryChars, false)
	if err != nil {
		return rooms.Placed{}, err
	}
	return rooms.Placed{Data: map[string]any{"notes": notes, "title": nullable(title), "message": nullable(message)}}, nil
}

// validNotes accepts "C4 D#5 - …": a note A–G, an optional #, octave 3–6, or a rest (-).
func validNotes(notes string) bool {
	tokens := strings.Fields(notes)
	if len(tokens) == 0 || len(tokens) > maxNotes {
		return false
	}
	for _, t := range tokens {
		if t == "-" {
			continue
		}
		if t[0] < 'A' || t[0] > 'G' {
			return false
		}
		switch strings.TrimPrefix(t[1:], "#") {
		case "3", "4", "5", "6":
		default:
			return false
		}
	}
	return true
}
