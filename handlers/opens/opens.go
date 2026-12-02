// Package opens is the "open it" button of a first-N room. Opening past the N people records nothing.
package opens

import (
	"net/http"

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
	if err := rooms.RecordOpen(r, room, rooms.Visitor(r), code); err != nil {
		return web.Fail(err)
	}
	return web.Redirect(rooms.Path(code))
}
