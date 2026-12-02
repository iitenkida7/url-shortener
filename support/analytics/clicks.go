// Package analytics records visits and builds the public analytics page (/{code}+).
package analytics

import (
	"context"
	"net/url"
	"strings"

	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/models"
	"app/services"
	"app/support/abuse"
)

// Visit is what a User-Agent says about a visitor. The labels are stored as they are, so keep them stable.
type Visit struct {
	Browser string
	OS      string
	Device  string
	IsBot   bool
}

var botMarkers = []string{
	"bot", "crawl", "spider", "slurp", "preview", "facebookexternalhit", "embedly", "curl/", "wget", "python",
	"headless", "go-http", "java/", "okhttp", "axios", "node-fetch", "httpclient", "libwww", "scrapy", "phantomjs",
	"lighthouse", "pingdom", "uptime", "monitor", "fetcher", "whatsapp", "skypeuripreview", "vkshare",
}

// RecordClick logs a visit to a link or room and counts it when it comes from a person.
func RecordClick(r *web.Request, link *models.Link) error {
	userAgent := r.Header.Get("User-Agent")
	visit := Classify(userAgent)
	visitor := abuse.Fingerprint(r, r.IP()+"|"+userAgent)
	counted, err := abuse.ShouldCountClick(r, link.ID, visitor)
	if err != nil || !counted {
		return err
	}

	click := models.Click{
		LinkID:   link.ID,
		Visitor:  visitor,
		Referrer: ReferrerHost(r, r.Header.Get("Referer")),
		Browser:  visit.Browser,
		OS:       visit.OS,
		Device:   visit.Device,
		Language: Language(r.Header.Get("Accept-Language")),
		Country:  country(r),
		IsBot:    visit.IsBot,
	}
	if err := model.Create(r, &click); err != nil {
		return err
	}

	if visit.IsBot {
		return nil
	}
	return model.Increment(r, link, "clicks", 1)
}

func IsBot(userAgent string) bool {
	lower := strings.ToLower(userAgent)
	if strings.TrimSpace(lower) == "" {
		return true
	}
	for _, marker := range botMarkers {
		if strings.Contains(lower, marker) {
			return true
		}
	}
	return false
}

func Classify(ua string) Visit {
	has := func(texts ...string) bool {
		for _, text := range texts {
			if strings.Contains(ua, text) {
				return true
			}
		}
		return false
	}

	visit := Visit{Browser: "Other", OS: "Other", Device: "desktop", IsBot: IsBot(ua)}

	switch {
	case has("iPad", "Tablet") || (has("Android") && !has("Mobile")):
		visit.Device = "tablet"
	case has("Mobi", "iPhone", "iPod", "Android"):
		visit.Device = "mobile"
	}

	switch {
	case has("iPhone", "iPad", "iPod"):
		visit.OS = "iOS"
	case has("Android"):
		visit.OS = "Android"
	case has("Windows"):
		visit.OS = "Windows"
	case has("CrOS"):
		visit.OS = "ChromeOS"
	case has("Mac OS X", "Macintosh"):
		visit.OS = "macOS"
	case has("Linux"):
		visit.OS = "Linux"
	}

	switch {
	case has("Line/"):
		visit.Browser = "LINE"
	case has("Instagram"):
		visit.Browser = "Instagram"
	case has("FBAN", "FBAV"):
		visit.Browser = "Facebook"
	case has("Edg/", "EdgiOS", "EdgA"):
		visit.Browser = "Edge"
	case has("OPR/", "Opera"):
		visit.Browser = "Opera"
	case has("SamsungBrowser"):
		visit.Browser = "Samsung"
	case has("Firefox/", "FxiOS"):
		visit.Browser = "Firefox"
	case has("CriOS", "Chrome/"):
		visit.Browser = "Chrome"
	case has("Safari/"):
		visit.Browser = "Safari"
	}

	return visit
}

// ReferrerHost sums up a Referer as a host name; nil means a direct visit.
func ReferrerHost(ctx context.Context, referer string) *string {
	if referer == "" {
		return nil
	}
	parsed, err := url.Parse(referer)
	if err != nil || parsed.Hostname() == "" || !strings.Contains(referer, "://") {
		return nil
	}
	host := strings.TrimPrefix(strings.ToLower(parsed.Hostname()), "www.")
	if own := abuse.OwnHost(ctx); own != "" && host == own {
		return nil
	}

	switch {
	case host == "t.co" || host == "twitter.com" || host == "mobile.twitter.com":
		host = "x.com"
	case host == "l.facebook.com" || host == "lm.facebook.com" || host == "m.facebook.com":
		host = "facebook.com"
	case host == "l.instagram.com":
		host = "instagram.com"
	case strings.HasPrefix(host, "google."):
		host = "google"
	}
	if runes := []rune(host); len(runes) > 255 {
		host = string(runes[:255])
	}
	return &host
}

// Language is the primary language of an Accept-Language header, such as ja or en.
func Language(acceptLanguage string) *string {
	if acceptLanguage == "" {
		return nil
	}
	first, _, _ := strings.Cut(acceptLanguage, ",")
	first, _, _ = strings.Cut(first, ";")
	primary, _, _ := strings.Cut(strings.TrimSpace(first), "-")
	primary = strings.ToLower(primary)
	if primary == "" || len(primary) > 8 || primary == "*" {
		return nil
	}
	return &primary
}

func country(r *web.Request) *string {
	header := services.From(r).Shortener.CountryHeader
	if header == "" {
		return nil
	}
	code := strings.ToUpper(strings.TrimSpace(r.Header.Get(header)))
	if len(code) != 2 || code == "XX" || code == "T1" {
		return nil
	}
	return &code
}
