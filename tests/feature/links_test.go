package feature_test

import (
	"fmt"
	"net/url"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/support/abuse"
	"app/tests"
)

const iPhone = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile Safari/604.1"

// filledForm is a session whose form was shown long enough ago to pass the bot check.
func filledForm(client *laraveltest.Client) map[string]any {
	return map[string]any{abuse.FormShownAt: client.Now().UnixMilli() - 5_000}
}

func createLink(t *testing.T, client *laraveltest.Client, code, destination string) models.Link {
	t.Helper()
	link := models.Link{Code: code, URL: destination, Host: "example.com", Creator: "test"}
	if err := model.Create(client.Context(), &link); err != nil {
		t.Fatal(err)
	}
	return link
}

func findLink(t *testing.T, client *laraveltest.Client, code string) *models.Link {
	t.Helper()
	link, err := models.FindLink(client.Context(), code)
	if err != nil || link == nil {
		t.Fatalf("link %s: %v", code, err)
	}
	return link
}

func TestValidationMessagesFollowTheLanguage(t *testing.T) {
	client := tests.New(t)

	client.From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://bit.ly/abc"}}).
		AssertRedirectBackWithErrors("url")

	client.From("/").WithHeader("Accept-Language", "ja").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://bit.ly/abc"}}).
		AssertInvalidMessage("url", "このドメインの URL は短縮できません（他の短縮サービスを含みます）。")
}

func TestAnyoneCanShortenAURL(t *testing.T) {
	client := tests.New(t)

	client.From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"example.com/some/long/path?x=1"}}).
		AssertRedirect("/#result")

	links, err := model.Query[models.Link]().Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if len(links) != 1 {
		t.Fatalf("got %d links", len(links))
	}
	link := links[0]
	if link.URL != "https://example.com/some/long/path?x=1" || link.Host != "example.com" || len(link.Code) != 6 {
		t.Errorf("unexpected link %+v", link)
	}
	if len(link.Creator) != 32 {
		t.Errorf("the creator is a hash, not an IP address: %q", link.Creator)
	}
}

func TestTheNewLinkIsShownAndRemembered(t *testing.T) {
	client := tests.New(t)

	client.From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://example.com/remember"}}).
		AssertSessionPresent("created").
		AssertSessionPresent("recent").
		AssertSee("https://example.com/remember")
}

func TestBotsThatSubmitInstantlyOrFillTheHoneypotAreRejected(t *testing.T) {
	client := tests.New(t)

	client.From("/").WithSession(map[string]any{abuse.FormShownAt: client.Now().UnixMilli()}).
		Post("/shorten", url.Values{"url": {"https://example.com/"}}).
		AssertRedirectBackWithErrors("url")

	client.From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://example.com/"}, "website": {"http://spam.example"}}).
		AssertRedirectBackWithErrors("url")

	client.NewBrowser().From("/").
		Post("/shorten", url.Values{"url": {"https://example.com/"}}).
		AssertRedirectBackWithErrors("url")

	client.AssertDatabaseCount("links", 0)
}

func TestDangerousDestinationsAreRejected(t *testing.T) {
	client := tests.New(t)

	for _, destination := range []string{"https://bit.ly/abc", "http://192.168.0.1/", "http://localhost/abc", "javascript:alert(1)"} {
		client.From("/").WithSession(filledForm(client)).
			Post("/shorten", url.Values{"url": {destination}}).
			AssertRedirectBackWithErrors("url")
	}

	client.AssertDatabaseCount("links", 0)
}

func TestCreationIsRateLimitedPerClient(t *testing.T) {
	client := tests.New(t)

	for i := range 5 {
		client.WithIP("203.0.113.7").From("/").WithSession(filledForm(client)).
			Post("/shorten", url.Values{"url": {fmt.Sprintf("https://example.com/%d", i)}}).
			AssertRedirect("/#result")
	}
	client.WithIP("203.0.113.7").From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://example.com/6"}}).
		AssertInvalidMessage("url", "You're creating links too quickly. Please wait a minute and try again.")

	client.WithIP("198.51.100.9").From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://example.com/other"}}).
		AssertRedirect("/#result")

	client.AssertDatabaseCount("links", 6)
}

func TestTheClientIPComesFromTheTrustedProxy(t *testing.T) {
	client := tests.New(t)

	for _, ip := range []string{"203.0.113.1", "203.0.113.2"} {
		client.WithIP("172.16.5.9").WithHeader("X-Forwarded-For", ip).From("/").WithSession(filledForm(client)).
			Post("/shorten", url.Values{"url": {"https://example.com/" + ip}}).
			AssertRedirect("/#result")
	}

	links, err := model.Query[models.Link]().Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if len(links) != 2 || links[0].Creator == links[1].Creator {
		t.Errorf("each client should have its own creator hash: %+v", links)
	}
}

func TestShortLinksRedirectAndCountHumanClicks(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "abc123", "https://example.com/landing")

	client.WithoutRedirects().WithHeader("User-Agent", iPhone).WithHeader("Referer", "https://t.co/xyz").
		Get("/abc123").
		AssertStatus(302).
		AssertHeader("Location", "https://example.com/landing").
		AssertHeader("Cache-Control", "private, no-store")

	client.WithoutRedirects().WithHeader("User-Agent", "Twitterbot/1.0").Get("/abc123").AssertStatus(302)

	if clicks := findLink(t, client, "abc123").Clicks; clicks != 1 {
		t.Errorf("bots are recorded but not counted: clicks = %d", clicks)
	}
	clicks, err := model.Query[models.Click]().Latest("id").Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	if len(clicks) != 2 || !clicks[0].IsBot {
		t.Fatalf("unexpected clicks %+v", clicks)
	}
	human := clicks[1]
	if human.Referrer == nil || *human.Referrer != "x.com" || human.OS != "iOS" || human.Device != "mobile" {
		t.Errorf("unexpected human click %+v", human)
	}
}

func TestRepeatedClicksFromOneVisitorAreNotCounted(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "rapid1", "https://example.com/")

	for range 10 {
		client.WithoutRedirects().WithHeader("User-Agent", "Mozilla/5.0 Chrome/131").Get("/rapid1").AssertStatus(302)
	}

	if clicks := findLink(t, client, "rapid1").Clicks; clicks != 3 {
		t.Errorf("clicks = %d, want 3", clicks)
	}
}

func TestAnyoneCanSeeTheAnalytics(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "stats1", "https://example.com/report")

	client.Get("/stats1+").AssertOK().AssertSee("No clicks yet")

	client.WithoutRedirects().WithHeader("User-Agent", "Mozilla/5.0 (Windows NT 10.0) Chrome/131").Get("/stats1")
	client.Get("/stats1+").
		AssertOK().
		AssertHeader("X-Robots-Tag", "noindex").
		AssertHeader("Cache-Control", "no-store").
		AssertSee("Public analytics").
		AssertSee("https://example.com/report").
		AssertSee("Desktop").
		AssertSee("Windows").
		AssertSee("100.0%").
		AssertSee("1 today").
		AssertSee(`<div class="col today" data-tip=`)
	client.WithHeader("Accept-Language", "ja").Get("/stats1+").
		AssertSee("公開アクセス解析").
		AssertSee("日別クリック").
		AssertSee("PC")
}

func TestDisabledLinks(t *testing.T) {
	client := tests.New(t)
	link := createLink(t, client, "block1", "https://example.com/")
	if err := model.Update(client.Context(), &link, db.Values{"is_active": false}); err != nil {
		t.Fatal(err)
	}

	client.Get("/block1").AssertGone().AssertSee("This link has been disabled")
	client.Get("/block1+").AssertGone()
	client.Get("/block1/qr.svg").AssertNotFound()
	client.Get("/nothing+").AssertNotFound().AssertSee("This short link doesn’t exist")
}

func TestQRCodesAreSVG(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "qrcode", "https://example.com/")

	client.Get("/qrcode/qr.svg").
		AssertOK().
		AssertHeader("Content-Type", "image/svg+xml; charset=utf-8").
		AssertSee(`<svg xmlns="http://www.w3.org/2000/svg" version="1.1"`)
}

func TestRedirectsPassTheReferrerOn(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "hdr001", "https://example.com/")

	client.WithoutRedirects().Get("/hdr001").AssertHeader("Referrer-Policy", "unsafe-url")
}

func TestSocialPreviewBotsFollowTheRedirectToTheDestination(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "social", "https://example.com/article")

	client.Get("/robots.txt").AssertOK().AssertSee("Allow: /").AssertDontSee("Disallow")

	for _, bot := range []string{
		"Twitterbot/1.0",
		"facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)",
		"Slackbot-LinkExpanding 1.0 (+https://api.slack.com/robots)",
		"Mozilla/5.0 (compatible; Discordbot/2.0; +https://discordapp.com)",
	} {
		client.WithoutRedirects().WithHeader("User-Agent", bot).Get("/social").
			AssertStatus(302).
			AssertHeader("Location", "https://example.com/article")
	}

	// Many previews from one address stay under the redirect limit, which is wider than the pages' 240 a minute...
	for range 300 {
		client.WithoutRedirects().WithIP("203.0.113.50").WithHeader("User-Agent", "Twitterbot/1.0").Get("/social").AssertStatus(302)
	}

	if clicks := findLink(t, client, "social").Clicks; clicks != 0 {
		t.Errorf("bots are not counted: clicks = %d", clicks)
	}
}

func TestShareImagesArePNG(t *testing.T) {
	client := tests.New(t)
	createLink(t, client, "card01", "https://example.com/")

	client.Get("/og.png").AssertOK().AssertHeader("Content-Type", "image/png").AssertHeader("Cache-Control", "public, max-age=86400")
	client.Get("/card01/og.png").AssertOK().AssertHeader("Content-Type", "image/png").AssertHeader("Cache-Control", "public, max-age=300")
}
