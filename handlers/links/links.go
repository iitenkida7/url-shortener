// Package links creates short links and serves /{code}: the redirect, its analytics (/{code}+) or a room.
package links

import (
	"net/http"
	"net/url"
	"slices"
	"strings"

	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/handlers/roompages"
	"app/lang"
	"app/models"
	"app/services"
	"app/support/abuse"
	"app/support/analytics"
)

// recentLimit is how many links a browser remembers having made.
const recentLimit = 8

type ShortenForm struct {
	URL       string `json:"url"`
	Website   string `json:"website"`
	Turnstile string `json:"cf-turnstile-response"`
}

func Store(r *web.Request) *web.Response {
	locale := lang.From(r)
	form, err := r.Bind[ShortenForm]()
	if err != nil {
		return web.Fail(err)
	}
	invalid := func(message string) *web.Response {
		return web.Invalid("url", lang.Translate(locale, message))
	}

	// Bots fill the hidden field or submit instantly; neither is explained to them...
	if strings.TrimSpace(form.Website) != "" || abuse.IsTooFast(r) {
		return invalid("We couldn't accept that submission. Please reload the page and try again.")
	}
	destination, host, err := abuse.CheckURL(r, form.URL)
	if err != nil {
		return invalid(err.Error())
	}
	if !abuse.VerifyTurnstile(r, form.Turnstile, r.IP()) {
		return invalid("We couldn't verify that you're human. Please try again.")
	}
	creator := abuse.Fingerprint(r, r.IP())
	limited, err := abuse.CreationLimit(r, creator)
	if err != nil {
		return web.Fail(err)
	}
	if limited != "" {
		return invalid(limited)
	}

	code, err := models.GenerateCode(r)
	if err != nil {
		return web.Fail(err)
	}
	link := models.Link{Code: code, URL: destination, Host: host, Creator: creator}
	if err := model.Create(r, &link); err != nil {
		return web.Fail(err)
	}

	recent, _ := r.Session().Value[[]string]("recent")
	recent = slices.DeleteFunc(recent, func(c string) bool { return c == link.Code })
	recent = append([]string{link.Code}, recent...)
	r.Session().Put("recent", recent[:min(len(recent), recentLimit)])
	r.Session().Flash("created", link.Code)
	abuse.MarkFormShown(r)

	return web.Redirect("/#result")
}

func Show(r *web.Request) *web.Response {
	code := r.PathValue("code")
	if code, ok := strings.CutSuffix(code, "+"); ok {
		return showAnalytics(r, code)
	}

	link, err := models.FindLink(r, code)
	if err != nil {
		return web.Fail(err)
	}
	switch {
	case link == nil:
		return roompages.ShowNew(r, code)
	case link.IsRoom():
		return roompages.Show(r, link)
	case !link.IsActive:
		return gone()
	}

	if err := analytics.RecordClick(r, link); err != nil {
		// A failed count never blocks the redirect...
		r.Report(err)
	}
	return redirect(link.URL)
}

// redirect sends a visitor on with no caching, passing the referrer to the destination.
func redirect(destination string) *web.Response {
	return web.Redirect(destination).
		WithHeader("Cache-Control", "private, no-store").
		WithHeader("Referrer-Policy", "unsafe-url")
}

// gone is the page for a link that was disabled.
func gone() *web.Response {
	return web.View("gone", nil).WithStatus(http.StatusGone)
}

type StatsPage struct {
	Link          *models.Link
	Report        analytics.Report
	Timezone      string
	Days          int
	ShowCountries bool
}

// HostInitial is the destination's first letter, shown as its icon.
func (p StatsPage) HostInitial() string {
	for _, c := range strings.ReplaceAll(p.Link.Host, "www.", "") {
		return strings.ToUpper(string(c))
	}
	return ""
}

func showAnalytics(r *web.Request, code string) *web.Response {
	link, err := models.FindLink(r, code)
	if err != nil {
		return web.Fail(err)
	}
	if link == nil {
		return web.Abort(http.StatusNotFound)
	}
	if link.IsRoom() {
		allowed, err := mayViewRoomAnalytics(r, link)
		if err != nil {
			return web.Fail(err)
		}
		if !allowed {
			return web.Redirect("/" + url.PathEscape(link.Code))
		}
	}
	if !link.IsActive {
		return gone()
	}

	report, err := analytics.BuildReport(r, link)
	if err != nil {
		return web.Fail(err)
	}
	return web.View("stats", StatsPage{
		Link:          link,
		Report:        report,
		Timezone:      services.From(r).Shortener.Timezone,
		Days:          analytics.Days,
		ShowCountries: report.HasCountries(lang.From(r)),
	}).WithHeader("Cache-Control", "no-store").WithHeader("X-Robots-Tag", "noindex")
}

// mayViewRoomAnalytics lets anyone see a link room's clicks, but only the owner those of other rooms.
// The owner is the browser whose visitor token hashes to rooms.owner, as handlers/roompages sets it...
func mayViewRoomAnalytics(r *web.Request, link *models.Link) (bool, error) {
	room, err := models.RoomFor(r, link)
	if err != nil {
		return false, err
	}
	if room == nil {
		return false, web.Errorf(http.StatusNotFound, "Not Found")
	}
	if room.Plugin == "url" {
		return true, nil
	}
	token, ok := r.Session().Value[string]("visitor")
	return ok && room.Owner == abuse.Fingerprint(r, "visitor|"+token), nil
}
