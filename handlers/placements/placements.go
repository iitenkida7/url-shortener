// Package placements puts something in an empty room. Only its owner may, once: what's placed never changes.
package placements

import (
	"errors"
	"net/http"

	"go.laravel.com/web"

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

	if !room.IsEmpty() {
		return web.Fail(rooms.Invalid(r, "plugin", "Something is already in this room. It can't be changed."))
	}
	if !rooms.IsOwner(room, rooms.Visitor(r)) {
		return web.Fail(rooms.Invalid(r, "plugin", "Only the person who found this room first can place something."))
	}
	placement, err := rooms.ValidatePlacement(r, in, rooms.IPHash(r))
	if err != nil {
		return web.Fail(err)
	}
	if err := rooms.WritePlacement(r, link, room, placement); err != nil {
		if errors.Is(err, rooms.ErrNotEmpty) {
			return web.Fail(rooms.Invalid(r, "plugin", "Something is already in this room. It can't be changed."))
		}
		return web.Fail(err)
	}

	return web.Redirect(rooms.Path(code)).With("placed", true)
}
