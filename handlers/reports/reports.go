// Package reports takes reports of a room. Enough reports hide it until an operator runs links:unblock.
package reports

import (
	"net/http"

	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/models"
	"app/rooms"
)

func Store(r *web.Request) *web.Response {
	code := r.PathValue("code")
	link, room, err := rooms.FindRoom(r, code)
	if err != nil {
		return web.Fail(err)
	}
	if room == nil {
		return web.Abort(http.StatusNotFound)
	}
	reporter := rooms.Visitor(r)
	reported := model.Query[models.Report]().WhereEq("link_id", link.ID)
	already, err := reported.WhereEq("reporter", reporter).Exists(r)
	if err != nil {
		return web.Fail(err)
	}
	if !already {
		if err := model.Create(r, &models.Report{LinkID: link.ID, Reporter: reporter}); err != nil {
			return web.Fail(err)
		}
		count, err := reported.Count(r)
		if err != nil {
			return web.Fail(err)
		}
		if count >= rooms.ReportsToHide {
			if err := model.Update(r, link, db.Values{"is_active": false}); err != nil {
				return web.Fail(err)
			}
		}
	}
	return web.Redirect(rooms.Path(code)).With("reported", true)
}
