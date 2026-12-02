// Package plugins holds one file per plugin and registers them with package rooms.
package plugins

import (
	"cmp"
	"slices"

	"app/rooms"
)

func init() {
	rooms.Plugins = []rooms.Plugin{
		Letter{}, Affinity{}, Voice{}, Quiz{}, Guestbook{}, Poll{}, Amida{}, Cracker{}, Countdown{}, MusicBox{}, URL{},
		// Retired (merged into the amidakuji): kept so rooms that hold them still show and take entries...
		Lottery{}, Omikuji{},
	}
}

// firstEntry is the visitor's first entry as the room lists them (newest first), or nil.
func firstEntry(shown rooms.Shown) *rooms.Entry {
	if len(shown.MyEntries) == 0 {
		return nil
	}
	return &shown.MyEntries[0]
}

// byValueDesc sorts entries by value, highest first, keeping ties in order.
func byValueDesc(entries []rooms.Entry, limit int) []rooms.Entry {
	sorted := slices.Clone(entries)
	slices.SortStableFunc(sorted, func(a, b rooms.Entry) int { return cmp.Compare(b.Value, a.Value) })
	if limit > 0 && len(sorted) > limit {
		sorted = sorted[:limit]
	}
	return sorted
}

// nullable keeps an empty optional text as JSON null, as the Rust app stored it.
func nullable(text string) any {
	if text == "" {
		return nil
	}
	return text
}

func stringsOf(value any) []string {
	items, _ := value.([]any)
	list := make([]string, 0, len(items))
	for _, item := range items {
		text, _ := item.(string)
		list = append(list, text)
	}
	return list
}

func intOf(value any) (int64, bool) {
	n, ok := value.(float64)
	return int64(n), ok
}

func itemAt(items []string, i int64) string {
	if i < 0 || i >= int64(len(items)) {
		return ""
	}
	return items[i]
}
