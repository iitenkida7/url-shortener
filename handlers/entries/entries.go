// Package entries takes visitors' writes in a room: a message board line, a vote, a pick, a tap.
package entries

import (
	"math"
	"net/http"

	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/models"
	"app/rooms"
)

func Store(r *web.Request) *web.Response {
	in, err := rooms.ReadInput(r)
	if err != nil {
		return web.Fail(err)
	}
	code := r.PathValue("code")
	link, room, err := rooms.FindRoom(r, code)
	if err != nil {
		return web.Fail(err)
	}
	if room == nil {
		return web.Abort(http.StatusNotFound)
	}
	if !link.IsActive {
		return web.Abort(http.StatusGone)
	}
	plugin := rooms.Find(room.Plugin)
	if plugin == nil || !plugin.AcceptsEntries() {
		return web.Abort(http.StatusNotFound)
	}
	visitor := rooms.Visitor(r)
	back := web.Redirect(rooms.Path(code))

	if plugin.Gated() {
		gate, err := rooms.GateFor(r, room, visitor, code)
		if err != nil {
			return web.Fail(err)
		}
		if gate != rooms.NoGate {
			return back
		}
	}
	if room.ClosedAt != nil {
		return web.Fail(rooms.Invalid(r, "entry", "This room is closed."))
	}
	// Popper taps come many at a time, so they get a wider allowance...
	perHour := 120
	if plugin.Accumulates() {
		perHour = 1200
	}
	allowed, err := rooms.ActionAllowed(r, "entry", rooms.IPHash(r), perHour)
	if err != nil {
		return web.Fail(err)
	}
	if !allowed {
		return web.Fail(rooms.Invalid(r, "entry", "Too many posts. Please wait a bit."))
	}

	all, err := model.Query[models.RoomEntry]().WhereEq("room_id", room.ID).OrderBy("id").Get(r)
	if err != nil {
		return web.Fail(err)
	}
	var mine *models.RoomEntry
	for i := range all {
		if all[i].Author == visitor {
			mine = &all[i]
			break
		}
	}
	if plugin.OneEntryPerVisitor() && !plugin.Accumulates() && mine != nil {
		return web.Fail(rooms.Invalid(r, "entry", "You've already done this here."))
	}
	if mine == nil && len(all) >= min(plugin.MaxEntries(), rooms.MaxEntries) {
		return web.Fail(rooms.Invalid(r, "entry", "This room is full."))
	}

	entry, err := plugin.Entry(room.DataMap(), in, rooms.EntryCtx{Counts: rooms.ValueCounts(all), EntryCount: len(all)})
	if err != nil {
		return web.Fail(rooms.Invalid(r, "entry", err.Error()))
	}
	if plugin.Accumulates() && mine != nil {
		if err := model.Update(r, mine, db.Values{"value": addSaturating(mine.Value, entry.Value), "name": firstName(mine.Name, entry.Name)}); err != nil {
			return web.Fail(err)
		}
		return back
	}
	err = model.Create(r, &models.RoomEntry{
		RoomID: room.ID, Author: visitor, Name: entry.Name, Body: entry.Body, Value: entry.Value, Sticker: entry.Sticker,
	})
	if err != nil {
		return web.Fail(err)
	}
	return back
}

func addSaturating(a, b *int64) int64 {
	var x, y int64
	if a != nil {
		x = *a
	}
	if b != nil {
		y = *b
	}
	switch {
	case y > 0 && x > math.MaxInt64-y:
		return math.MaxInt64
	case y < 0 && x < math.MinInt64-y:
		return math.MinInt64
	}
	return x + y
}

func firstName(names ...*string) *string {
	for _, name := range names {
		if name != nil {
			return name
		}
	}
	return nil
}
