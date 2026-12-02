package plugins

import (
	"strconv"

	"app/rooms"
)

// Voice reads the words out loud in a chosen voice. No audio file is made: the browser speaks it when played.
type Voice struct{ rooms.Base }

type voicePreset struct {
	id          string
	pitch, rate float64
}

var voices = []voicePreset{
	{"normal", 1.0, 1.0},
	{"cute", 1.8, 1.1},
	{"low", 0.4, 0.9},
	{"robot", 0.1, 0.8},
	{"fast", 1.2, 1.9},
	{"sleepy", 0.8, 0.6},
}

const maxVoiceChars = 200

func (Voice) ID() string      { return "voice" }
func (Voice) Icon() string    { return "🎙" }
func (Voice) Name() string    { return "Voice message" }
func (Voice) Tagline() string { return "Type it, pick a voice, and it gets read out loud." }
func (Voice) Action() string  { return "Send a voice message" }

func (Voice) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	text, err := rooms.CheckText(in.Text("voice_text"), maxVoiceChars, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	preset := voices[0]
	for _, v := range voices {
		if v.id == in.Text("voice") {
			preset = v
		}
	}
	return rooms.Placed{Data: map[string]any{"text": text, "voice": preset.id, "pitch": preset.pitch, "rate": preset.rate}}, nil
}

type voiceDetail struct{ Pitch, Rate string }

func (Voice) Present(shown rooms.Shown) any {
	return voiceDetail{Pitch: decimal(shown.Data["pitch"]), Rate: decimal(shown.Data["rate"])}
}

// decimal writes a number as the Rust templates did, keeping ".0" on whole numbers.
func decimal(value any) string {
	n, ok := value.(float64)
	if !ok {
		return ""
	}
	if n == float64(int64(n)) {
		return strconv.FormatFloat(n, 'f', 1, 64)
	}
	return strconv.FormatFloat(n, 'f', -1, 64)
}
