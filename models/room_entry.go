package models

import "time"

// RoomEntry is a visitor's write in a room: a message board line, a vote, a draw.
type RoomEntry struct {
	ID        int64     `json:"id"`
	RoomID    int64     `json:"room_id"`
	Author    string    `json:"-"`
	Name      *string   `json:"name"`
	Body      *string   `json:"body"`
	Value     *int64    `json:"value"`
	Sticker   *string   `json:"sticker"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// RoomOpen records one visitor who opened a first-come room.
type RoomOpen struct {
	ID        int64     `json:"id"`
	RoomID    int64     `json:"room_id"`
	Visitor   string    `json:"-"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// Report is one visitor's report of a room.
type Report struct {
	ID        int64     `json:"id"`
	LinkID    int64     `json:"link_id"`
	Reporter  string    `json:"-"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}
