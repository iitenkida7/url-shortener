// Package closures lets a room's owner stop taking entries.
package closures

import (
	"net/http"

	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/rooms"
)

func Store(r *web.Request) *web.Response {
	code := r.PathValue("code")
	_, room, err := rooms.FindRoom(r, code)
	if err != nil {
		return web.Fail(err)
	}
	if room == nil {
		return web.Abort(http.StatusNotFound)
	}
	plugin := rooms.Find(room.Plugin)
	closable := plugin != nil && plugin.Closable()
	if closable && rooms.IsOwner(room, rooms.Visitor(r)) && room.ClosedAt == nil {
		if err := model.Update(r, room, db.Values{"closed_at": date.Now(r)}); err != nil {
			return web.Fail(err)
		}
	}
	return web.Redirect(rooms.Path(code))
}
