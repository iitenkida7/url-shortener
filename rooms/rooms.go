// Package rooms defines what can be placed in a room. One feature is one plugin: a Plugin validates what the
// owner places (returning the JSON kept in rooms.data) and what visitors write (a RoomEntry). Plugins never
// touch the database; the rest of this package holds the room rules every plugin shares (codes, visitors,
// ownership, opening rules, placing, entries and limits), which the handlers apply.
//
// To add a plugin: implement Plugin in rooms/plugins/<id>.go, add resources/views/rooms/plugins/<id>/form.html
// and view.html, list both in rooms/partials/plugin_form.html and plugin_view.html, register it in Plugins,
// and add its text to lang/ja.json.
package rooms

import (
	"context"
	"strconv"
	"time"

	"app/lang"
	"app/services"
)

// Problem is a validation message for the visitor, written as an English translation key.
type Problem string

func (p Problem) Error() string { return string(p) }

// Input holds a form's f[name] fields and l[name][] lists, already trimmed.
type Input struct {
	Fields map[string]string
	Lists  map[string][]string
}

func (in Input) Text(name string) string   { return in.Fields[name] }
func (in Input) List(name string) []string { return in.Lists[name] }

func (in Input) Number(name string) (int64, bool) {
	n, err := strconv.ParseInt(in.Fields[name], 10, 64)
	return n, err == nil
}

func (in Input) Flag(name string) bool {
	switch in.Fields[name] {
	case "1", "on", "true", "yes":
		return true
	}
	return false
}

type Ctx struct {
	Context  context.Context
	Settings services.Shortener
	Locale   lang.Locale
	Now      time.Time
}

// Placed is what a plugin keeps: its settings, and for the link plugin, where the room redirects.
type Placed struct {
	Data         map[string]any
	RedirectURL  string
	RedirectHost string
}

// EntryCtx tells a plugin what the room already holds, such as how many people drew each lot.
type EntryCtx struct {
	Counts     []int64
	EntryCount int
}

type NewEntry struct {
	Name    *string
	Body    *string
	Value   *int64
	Sticker *string
}

type Plugin interface {
	ID() string
	Icon() string
	// Name, Tagline and Action are translation keys, such as "Write a letter" for Action.
	Name() string
	Tagline() string
	Action() string
	// Listed is false for retired plugins: rooms that already hold them still work, but nobody can place them.
	Listed() bool
	// Gated reports whether opening rules (time capsule, first N people, password) apply.
	Gated() bool
	Place(in Input, ctx Ctx) (Placed, error)

	AcceptsEntries() bool
	OneEntryPerVisitor() bool
	MaxEntries() int
	Closable() bool
	// EntriesPublic is false when only the owner may read the entries.
	EntriesPublic() bool
	// Accumulates turns a visitor's repeat entries into additions to their first one (party popper taps).
	Accumulates() bool
	Entry(data map[string]any, in Input, ctx EntryCtx) (NewEntry, error)
}

// Presenter is implemented by plugins whose view needs more than the raw data, such as a sorted ranking.
// What Present returns reaches the plugin's view as .Detail.
type Presenter interface {
	Present(shown Shown) any
}

// Base gives a plugin the common defaults; embed it and override what differs.
type Base struct{}

func (Base) Listed() bool             { return true }
func (Base) Gated() bool              { return true }
func (Base) AcceptsEntries() bool     { return false }
func (Base) OneEntryPerVisitor() bool { return true }
func (Base) MaxEntries() int          { return 300 }
func (Base) Closable() bool           { return false }
func (Base) EntriesPublic() bool      { return true }
func (Base) Accumulates() bool        { return false }

func (Base) Entry(map[string]any, Input, EntryCtx) (NewEntry, error) {
	return NewEntry{}, Problem("This room doesn't take entries.")
}

// Info is a plugin as views see it.
type Info struct {
	ID             string
	Icon           string
	Name           string
	Tagline        string
	Action         string
	Gated          bool
	AcceptsEntries bool
	Closable       bool
	EntriesPublic  bool
}

func InfoOf(p Plugin) Info {
	return Info{
		ID: p.ID(), Icon: p.Icon(), Name: p.Name(), Tagline: p.Tagline(), Action: p.Action(),
		Gated: p.Gated(), AcceptsEntries: p.AcceptsEntries(), Closable: p.Closable(), EntriesPublic: p.EntriesPublic(),
	}
}

// Plugins lists every plugin in the order the "place" screen shows them. Set by package plugins.
var Plugins []Plugin

func Find(id string) Plugin {
	for _, p := range Plugins {
		if p.ID() == id {
			return p
		}
	}
	return nil
}

// FindListed finds a plugin that may still be placed.
func FindListed(id string) Plugin {
	if p := Find(id); p != nil && p.Listed() {
		return p
	}
	return nil
}

func Catalog() []Info {
	var infos []Info
	for _, p := range Plugins {
		if p.Listed() {
			infos = append(infos, InfoOf(p))
		}
	}
	return infos
}
