// Package availability answers, while someone types, whether a word is free (an htmx fragment).
package availability

import (
	"go.laravel.com/web"

	"app/rooms"
)

// Query comes from the new-room form (f[code]) and from the home page's "peek into a room" box (code, ctx=peek).
type Query struct {
	F    map[string]*string `json:"f"`
	Code *string            `json:"code"`
	Ctx  *string            `json:"ctx"`
}

func Show(r *web.Request) *web.Response {
	query, err := r.Query[Query]()
	if err != nil {
		return web.Fail(err)
	}
	raw := text(query.F["code"])
	if raw == "" {
		raw = text(query.Code)
	}
	code := rooms.NormalizeCode(raw)

	status := "blank"
	switch {
	case code == "":
	case !rooms.ValidCode(code):
		status = "invalid"
	default:
		availability, err := rooms.AvailabilityOf(r, code, rooms.Visitor(r))
		if err != nil {
			return web.Fail(err)
		}
		status = string(availability)
	}

	return web.View("rooms.partials.code_status", map[string]any{"Status": status, "Code": code, "Peek": text(query.Ctx) == "peek"})
}

func text(value *string) string {
	if value == nil {
		return ""
	}
	return *value
}
