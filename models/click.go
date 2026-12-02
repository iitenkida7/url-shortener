package models

import "time"

// Click is one visit to a link or room. Bot visits are kept briefly so analytics can report how many were left out.
type Click struct {
	ID        int64     `json:"id"`
	LinkID    int64     `json:"link_id"`
	Visitor   string    `json:"-"`
	Referrer  *string   `json:"referrer"`
	Browser   string    `json:"browser"`
	OS        string    `json:"os" db:"os"`
	Device    string    `json:"device"`
	Language  *string   `json:"language"`
	Country   *string   `json:"country"`
	IsBot     bool      `json:"is_bot"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}
