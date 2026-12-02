// Package unlocks opens a password-protected room for this browser.
package unlocks

import (
	"net/http"
	"strconv"

	"go.laravel.com/web"

	"app/rooms"
)

func Store(r *web.Request) *web.Response {
	in, err := rooms.ReadInput(r)
	if err != nil {
		return web.Fail(err)
	}
	code := r.PathValue("code")
	_, room, err := rooms.FindRoom(r, code)
	if err != nil {
		return web.Fail(err)
	}
	if room == nil {
		return web.Abort(http.StatusNotFound)
	}
	allowed, err := rooms.ActionAllowed(r, "unlock", rooms.IPHash(r)+":"+strconv.FormatInt(room.ID, 10), 20)
	if err != nil {
		return web.Fail(err)
	}
	if !allowed {
		return web.Fail(rooms.Invalid(r, "answer", "Too many tries. Please wait a bit."))
	}

	if room.Secret == nil || *room.Secret != rooms.SecretHash(r, in.Text("answer")) {
		return web.Fail(rooms.Invalid(r, "answer", "That's not it. Try again!"))
	}
	rooms.RememberUnlocked(r, code)
	// In a first-N room the right password takes a spot too, so nobody has to press "open" again...
	if err := rooms.RecordOpen(r, room, rooms.Visitor(r), code); err != nil {
		return web.Fail(err)
	}
	return web.Redirect(rooms.Path(code))
}
