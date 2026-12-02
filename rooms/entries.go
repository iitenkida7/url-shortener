package rooms

import (
	"context"
	"time"

	"go.laravel.com/model"

	"app/models"
)

// Entry is a visitor's write as views show it. Missing values are empty: "" or 0.
type Entry struct {
	Name      string
	Body      string
	Value     int64
	HasValue  bool
	Sticker   string
	Mine      bool
	CreatedAt time.Time
}

func entryOf(e models.RoomEntry, visitor string) Entry {
	entry := Entry{Mine: e.Author == visitor, CreatedAt: e.CreatedAt}
	if e.Name != nil {
		entry.Name = *e.Name
	}
	if e.Body != nil {
		entry.Body = *e.Body
	}
	if e.Value != nil {
		entry.Value, entry.HasValue = *e.Value, true
	}
	if e.Sticker != nil {
		entry.Sticker = *e.Sticker
	}
	return entry
}

// EntryList is what a room's writes add up to, newest first.
type EntryList struct {
	// Entries is every entry the visitor may read; empty for others when only the owner may read them.
	Entries   []Entry
	MyEntries []Entry
	HasEntry  bool
	// Counts is the number of entries for each value, such as votes per choice.
	Counts     []int64
	ValueSum   int64
	EntryCount int
}

// Shown is what a plugin's view and Presenter get: the room's data and its entries.
type Shown struct {
	Data map[string]any
	EntryList
	IsOwner   bool
	Closed    bool
	DailySeed uint32
}

func LoadEntries(ctx context.Context, room *models.Room, visitor string, showAll bool) (EntryList, error) {
	rows, err := model.Query[models.RoomEntry]().WhereEq("room_id", room.ID).Latest("id").Limit(500).Get(ctx)
	if err != nil {
		return EntryList{}, err
	}
	entries := EntryList{Counts: ValueCounts(rows), EntryCount: len(rows)}
	for _, row := range rows {
		if row.Value != nil {
			entries.ValueSum += *row.Value
		}
		if row.Author == visitor {
			entries.MyEntries = append(entries.MyEntries, entryOf(row, visitor))
		}
		if showAll {
			entries.Entries = append(entries.Entries, entryOf(row, visitor))
		}
	}
	entries.HasEntry = len(entries.MyEntries) > 0
	return entries, nil
}

// ValueCounts counts entries by value, for the values 0–63 that stand for a choice.
func ValueCounts(rows []models.RoomEntry) []int64 {
	var counts []int64
	for _, row := range rows {
		if row.Value == nil || *row.Value < 0 || *row.Value >= 64 {
			continue
		}
		v := int(*row.Value)
		for len(counts) <= v {
			counts = append(counts, 0)
		}
		counts[v]++
	}
	return counts
}
