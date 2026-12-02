package models

import (
	"context"
	"encoding/json"
	"strings"
	"time"

	"go.laravel.com/model"
)

// Empty is the plugin of a room that nobody has placed anything in yet.
const Empty = "empty"

// ClaimHours is how long the first visitor has to place something before the room goes to the next person.
const ClaimHours = 24

// Room is what lives behind clk.jp/any-word. Plugin settings live in Data, visitors' writes in RoomEntry.
type Room struct {
	ID        int64      `json:"id"`
	LinkID    int64      `json:"link_id"`
	Plugin    string     `json:"plugin" db:",default"`
	Owner     string     `json:"-"`
	ClaimedAt time.Time  `json:"claimed_at"`
	Data      *string    `json:"-"`
	Stickers  *string    `json:"stickers"`
	OpensAt   *time.Time `json:"opens_at"`
	OpenLimit *int64     `json:"open_limit"`
	Secret    *string    `json:"-"`
	Hint      *string    `json:"hint"`
	LockedAt  *time.Time `json:"locked_at"`
	ClosedAt  *time.Time `json:"closed_at"`
	CreatedAt time.Time  `json:"created_at"`
	UpdatedAt time.Time  `json:"updated_at"`
}

func RoomFor(ctx context.Context, link *Link) (*Room, error) {
	return optional(model.Query[Room]().WhereEq("link_id", link.ID).First(ctx))
}

func (r Room) IsEmpty() bool {
	return r.Plugin == Empty
}

// ClaimExpired reports whether an empty room's claim has lapsed, so the next visitor gets it.
func (r Room) ClaimExpired(now time.Time) bool {
	return r.IsEmpty() && r.ClaimedAt.Before(now.Add(-ClaimHours*time.Hour))
}

func (r Room) ClaimedUntil() time.Time {
	return r.ClaimedAt.Add(ClaimHours * time.Hour)
}

func (r Room) DataMap() map[string]any {
	data := map[string]any{}
	if r.Data != nil {
		_ = json.Unmarshal([]byte(*r.Data), &data)
	}
	return data
}

func (r Room) StickerList() []string {
	if r.Stickers == nil {
		return nil
	}
	return strings.Fields(*r.Stickers)
}
