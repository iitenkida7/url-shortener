package feature_test

import (
	"net/url"
	"testing"

	"go.laravel.com/httpclienttest"
	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/support/abuse"
	"app/tests"
)

func createRoom(t *testing.T, client *laraveltest.Client, code, plugin, owner, data string) {
	t.Helper()
	link := models.Link{Code: code, Creator: "x", Kind: models.KindRoom}
	if err := model.Create(client.Context(), &link); err != nil {
		t.Fatal(err)
	}
	room := models.Room{LinkID: link.ID, Plugin: plugin, Owner: owner, ClaimedAt: client.Now(), Data: &data}
	if err := model.Create(client.Context(), &room); err != nil {
		t.Fatal(err)
	}
}

func TestOnlyTheOwnerSeesARoomsAnalytics(t *testing.T) {
	client := tests.New(t)
	owner := abuse.Fingerprint(client.Context(), "visitor|token-123")
	createRoom(t, client, "secret-letter", "letter", owner, `{"body":"hi"}`)
	createRoom(t, client, "my-link", "url", "someone", `{}`)

	client.NewBrowser().WithoutRedirects().Get("/secret-letter+").AssertRedirect("/secret-letter")
	client.WithSession(map[string]any{"visitor": "token-123"}).Get("/secret-letter+").AssertOK().AssertSee("Public analytics")
	client.NewBrowser().Get("/my-link+").AssertOK().AssertSee("Public analytics")
}

func TestRoomCardsTeaseWithoutShowingTheContent(t *testing.T) {
	client := tests.New(t)
	createRoom(t, client, "letter01", "letter", "x", `{"body":"the secret words"}`)

	res := client.Get("/letter01/og.png").AssertOK().AssertHeader("Content-Type", "image/png")
	if len(res.Body) < 1000 {
		t.Error("expected a PNG")
	}
	client.Get("/unclaimed/og.png").AssertOK().AssertHeader("Cache-Control", "public, max-age=300")
}

func TestTurnstileMustPassWhenConfigured(t *testing.T) {
	client := tests.New(t, laraveltest.Env(map[string]string{"TURNSTILE_SITE_KEY": "site", "TURNSTILE_SECRET_KEY": "secret"}))
	cloudflare := httpclienttest.New(client).
		Respond("challenges.cloudflare.com/*", httpclienttest.JSON(map[string]any{"success": false}))

	client.From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://example.com/"}, "cf-turnstile-response": {"token"}}).
		AssertInvalidMessage("url", "We couldn't verify that you're human. Please try again.")
	client.From("/").WithSession(filledForm(client)).
		Post("/shorten", url.Values{"url": {"https://example.com/"}}).
		AssertRedirectBackWithErrors("url")

	cloudflare.AssertSentCount(1)
	client.AssertDatabaseCount("links", 0)
}
