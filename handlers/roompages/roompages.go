// Package roompages renders a room at /{code}. handlers/links dispatches here for room links and unknown codes.
package roompages

import (
	"net/http"

	"go.laravel.com/web"

	"app/models"
)

// Show renders an existing room.
func Show(r *web.Request, link *models.Link) *web.Response {
	return web.Abort(http.StatusNotImplemented)
}

// ShowNew handles a code nobody has opened yet: a person's first visit claims it as an empty room.
func ShowNew(r *web.Request, code string) *web.Response {
	return web.Abort(http.StatusNotImplemented)
}
