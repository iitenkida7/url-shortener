// Package roomfinder takes the home page's "clk.jp/[____]" box to the room.
package roomfinder

import (
	"strings"

	"go.laravel.com/web"

	"app/rooms"
)

type Query struct {
	Code *string `json:"code"`
}

func Show(r *web.Request) *web.Response {
	query, err := r.Query[Query]()
	if err != nil {
		return web.Fail(err)
	}
	code := ""
	if query.Code != nil {
		code = strings.TrimLeft(strings.TrimSpace(*query.Code), "/")
	}
	if code == "" || !rooms.ValidCode(code) {
		return web.Redirect("/#rooms")
	}
	return web.Redirect(rooms.Path(code))
}
