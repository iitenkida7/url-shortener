// Package newrooms starts from what someone wants to make (/new/letter): make it first, then name the URL.
package newrooms

import (
	"context"
	"errors"
	"net/http"
	"path"

	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/models"
	"app/rooms"
)

type Page struct {
	P              rooms.Info
	StickerChoices []string
	Catalog        []rooms.Info
}

func Create(r *web.Request) *web.Response {
	plugin := rooms.FindListed(path.Base(r.URL.Path))
	if plugin == nil {
		return web.Abort(http.StatusNotFound)
	}
	// Give the browser its owner token before it makes anything...
	rooms.Visitor(r)

	return web.View("rooms.new", Page{P: rooms.InfoOf(plugin), StickerChoices: rooms.Stickers, Catalog: rooms.Catalog()})
}

var errTaken = errors.New("newrooms: the word was taken meanwhile")

func Store(r *web.Request) *web.Response {
	in, err := rooms.ReadInput(r)
	if err != nil {
		return web.Fail(err)
	}
	id := path.Base(r.URL.Path)
	if rooms.FindListed(id) == nil {
		return web.Abort(http.StatusNotFound)
	}
	in.Fields["plugin"] = id
	visitor := rooms.Visitor(r)
	ipHash := rooms.IPHash(r)

	code := rooms.NormalizeCode(in.Text("code"))
	switch {
	case code == "":
		if code, err = models.GenerateCode(r); err != nil {
			return web.Fail(err)
		}
	case !rooms.ValidCode(code):
		return web.Fail(rooms.Invalid(r, "code", "Use letters, numbers, - _ or . (up to 32 characters)."))
	}

	availability, err := rooms.AvailabilityOf(r, code, visitor)
	if err != nil {
		return web.Fail(err)
	}
	if availability == rooms.Taken {
		return web.Fail(rooms.Invalid(r, "code", "That word is already taken. Try another one!"))
	}
	link, room, err := rooms.FindRoom(r, code)
	if err != nil {
		return web.Fail(err)
	}

	// Check everything before making the room, so a typo never leaves an empty room behind...
	placement, err := rooms.ValidatePlacement(r, in, ipHash)
	if err != nil {
		return web.Fail(err)
	}
	if room == nil {
		allowed, err := rooms.ClaimAllowed(r, ipHash)
		if err != nil {
			return web.Fail(err)
		}
		if !allowed {
			return web.Fail(rooms.Invalid(r, "code", "You're making rooms too fast. Please wait a bit."))
		}
	}

	err = db.Transaction(r, func(ctx context.Context) error {
		if room != nil {
			if err := model.Update(ctx, room, db.Values{"owner": visitor, "claimed_at": date.Now(ctx)}); err != nil {
				return err
			}
		} else {
			link = &models.Link{Code: code, Creator: ipHash, Kind: models.KindRoom}
			if err := model.Create(ctx, link); err != nil {
				return errTaken
			}
			room = &models.Room{LinkID: link.ID, Plugin: models.Empty, Owner: visitor, ClaimedAt: date.Now(ctx)}
			if err := model.Create(ctx, room); err != nil {
				return err
			}
		}
		return rooms.WritePlacement(ctx, link, room, placement)
	})
	if errors.Is(err, errTaken) || errors.Is(err, rooms.ErrNotEmpty) {
		return web.Fail(rooms.Invalid(r, "code", "That word is already taken. Try another one!"))
	}
	if err != nil {
		return web.Fail(err)
	}

	return web.Redirect(rooms.Path(code)).With("placed", true)
}
