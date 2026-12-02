// Package roompages renders a room at /{code}. handlers/links dispatches here for room links and unknown codes.
package roompages

import (
	"net/http"
	"strconv"
	"strings"
	"time"

	"go.laravel.com/config"
	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/lang"
	"app/models"
	"app/rooms"
	"app/services"
	"app/support/abuse"
	"app/support/analytics"
)

// Page is everything rooms/show.html shows. Plugin views read it too, with their own extras in Detail.
type Page struct {
	Code     string
	ShortURL string
	Path     string
	// State is unclaimed (a bot or over the limit), taken (someone else's empty room), place (your empty room) or placed.
	State  string
	Gate   rooms.Gate
	Plugin *rooms.Info
	rooms.Shown
	Detail       any
	Stickers     []string
	OpensAt      *time.Time
	OpensAtISO   string
	Hint         string
	HasSecret    bool
	OpenLimit    int64
	OpensLeft    int64
	ClaimedUntil time.Time
	Footprints   int64
	Destination  string
	// Catalog lists the three suggestions for this room's name first.
	Catalog        []rooms.Info
	StickerChoices []string
	Teaser         string
	// Private rooms (letters, voices, first N, passwords) are for whoever got the URL: they offer a reply, not sharing.
	Private bool
}

// Show renders an existing room.
func Show(r *web.Request, link *models.Link) *web.Response {
	if !link.IsActive {
		return web.View("gone", nil).WithStatus(http.StatusGone)
	}
	room, err := models.RoomFor(r, link)
	if err != nil {
		return web.Fail(err)
	}
	if room == nil {
		return web.Abort(http.StatusNotFound)
	}
	visitor := rooms.Visitor(r)
	now := date.Now(r)

	// An empty room whose claim lapsed goes to the next person who opens it...
	if room.ClaimExpired(now) && room.Owner != visitor && !analytics.IsBot(r.Header.Get("User-Agent")) {
		if err := model.Update(r, room, db.Values{"owner": visitor, "claimed_at": now}); err != nil {
			return web.Fail(err)
		}
	}

	isOwner := rooms.IsOwner(room, visitor)
	if !isOwner {
		if err := analytics.RecordClick(r, link); err != nil {
			r.Report(err)
		}
	}

	code := link.Code
	plugin := rooms.Find(room.Plugin)
	gate := rooms.NoGate
	if plugin != nil && plugin.Gated() && !isOwner {
		if gate, err = rooms.GateFor(r, room, visitor, code); err != nil {
			return web.Fail(err)
		}
	}
	// A link without opening rules redirects, so social previews show the destination's card...
	if room.Plugin == "url" && gate == rooms.NoGate {
		return web.Redirect(link.URL).WithHeader("Cache-Control", "private, no-store").WithHeader("Referrer-Policy", "unsafe-url")
	}

	page := newPage(r, code)
	page.IsOwner = isOwner
	page.Gate = gate
	page.State = "placed"
	if room.IsEmpty() {
		page.State = "taken"
		if isOwner {
			page.State = "place"
		}
	}

	if plugin != nil && plugin.AcceptsEntries() && gate == rooms.NoGate {
		showAll := plugin.EntriesPublic() || isOwner
		if page.EntryList, err = rooms.LoadEntries(r, room, visitor, showAll); err != nil {
			return web.Fail(err)
		}
	}
	page.Data = room.DataMap()
	page.Closed = room.ClosedAt != nil
	page.DailySeed = dailySeed(r, visitor, room.ID, now)
	if plugin != nil {
		info := rooms.InfoOf(plugin)
		page.Plugin = &info
		if presenter, ok := plugin.(rooms.Presenter); ok {
			page.Detail = presenter.Present(page.Shown)
		}
	}

	page.Stickers = room.StickerList()
	page.OpensAt = room.OpensAt
	if room.OpensAt != nil {
		page.OpensAtISO = room.OpensAt.UTC().Format(time.RFC3339Nano)
	}
	if room.Hint != nil {
		page.Hint = *room.Hint
	}
	page.HasSecret = room.Secret != nil
	if room.OpenLimit != nil {
		page.OpenLimit = *room.OpenLimit
		opens, err := rooms.Opens(r, room)
		if err != nil {
			return web.Fail(err)
		}
		page.OpensLeft = max(*room.OpenLimit-int64(opens), 0)
	}
	page.ClaimedUntil = room.ClaimedUntil()
	page.Footprints = link.Clicks
	if room.Plugin == "url" {
		page.Destination = link.URL
	}
	page.Catalog = rooms.CatalogFor(code)
	page.Teaser = teaser(r, page.Plugin)
	page.Private = page.OpenLimit != 0 || page.HasSecret || (page.Plugin != nil && (page.Plugin.ID == "letter" || page.Plugin.ID == "voice"))
	return render(page)
}

// ShowNew handles a code nobody has opened yet: a person's first visit claims it as an empty room.
func ShowNew(r *web.Request, code string) *web.Response {
	if !rooms.ValidCode(code) {
		return web.Abort(http.StatusNotFound)
	}
	visitor := rooms.Visitor(r)
	ipHash := rooms.IPHash(r)

	if !analytics.IsBot(r.Header.Get("User-Agent")) {
		allowed, err := rooms.ClaimAllowed(r, ipHash)
		if err != nil {
			return web.Fail(err)
		}
		if allowed {
			link, err := claim(r, code, ipHash, visitor)
			if err != nil {
				return web.Fail(err)
			}
			if link != nil {
				return Show(r, link)
			}
		}
	}

	// Bots and people over the limit see that it's free without creating it; opening it in a browser claims it...
	page := newPage(r, code)
	page.State = "unclaimed"
	page.Teaser = teaser(r, nil)
	return render(page)
}

func claim(r *web.Request, code, ipHash, visitor string) (*models.Link, error) {
	link := &models.Link{Code: code, Creator: ipHash, Kind: models.KindRoom}
	if err := model.Create(r, link); err != nil {
		// Opened at the same moment by someone else: use theirs...
		if link, err = models.FindLink(r, code); err != nil || link == nil {
			return nil, err
		}
	}
	room, err := models.RoomFor(r, link)
	if err != nil || room != nil {
		return link, err
	}
	err = model.Create(r, &models.Room{LinkID: link.ID, Plugin: models.Empty, Owner: visitor, ClaimedAt: date.Now(r)})
	return link, err
}

func newPage(r *web.Request, code string) Page {
	return Page{
		Code:           code,
		ShortURL:       strings.TrimRight(config.From(r).App.URL, "/") + "/" + code,
		Path:           rooms.Path(code),
		StickerChoices: rooms.Stickers,
	}
}

func render(page Page) *web.Response {
	return web.View("rooms.show", page).
		WithHeader("Cache-Control", "private, no-store").
		WithHeader("X-Robots-Tag", "noindex")
}

var teasers = map[string]string{
	"letter": "I left you a letter 💌", "voice": "I left you a voice message 🎙", "affinity": "Check our compatibility 💘",
	"quiz": "How well do you know me? Take my quiz 🎯", "guestbook": "Write a line on the message board ✍️", "poll": "Vote please 🗳",
	"amida": "Pick a line on my amidakuji 🪜", "lottery": "Come draw a lot 🎲", "omikuji": "Draw today's fortune 🔮", "cracker": "Help me celebrate 🎉",
	"countdown": "Count down with me ⏰", "musicbox": "I made a melody for you 🎵", "url": "Open this 👀",
}

// teaser is the text that goes with the shared URL.
func teaser(r *web.Request, plugin *rooms.Info) string {
	key := "This room is still empty. The first person to open it owns it 👀"
	if plugin != nil {
		if text, ok := teasers[plugin.ID]; ok {
			key = text
		}
	}
	return lang.Translate(lang.From(r), key)
}

// dailySeed is fixed for a visitor, room and day (in the display time zone), such as for a fortune of the day.
func dailySeed(r *web.Request, visitor string, roomID int64, now time.Time) uint32 {
	today := now.In(services.From(r).Shortener.Zone()).Format("2006-01-02")
	hash := abuse.Fingerprint(r, visitor+"|"+strconv.FormatInt(roomID, 10)+"|"+today)
	seed, _ := strconv.ParseUint(hash[:8], 16, 32)
	return uint32(seed)
}
