package availability

import (
	"net/http"

	"go.laravel.com/web"
)

func Show(r *web.Request) *web.Response {
	return web.Abort(http.StatusNotImplemented)
}
