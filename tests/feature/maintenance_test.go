package feature_test

import (
	"testing"
	"time"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/support/maintenance"
	"app/tests"
)

func createClick(t *testing.T, client *laraveltest.Client, link models.Link, isBot bool) {
	t.Helper()
	click := models.Click{LinkID: link.ID, Visitor: "v", Browser: "Chrome", OS: "Windows", Device: "desktop", IsBot: isBot}
	if err := model.Create(client.Context(), &click); err != nil {
		t.Fatal(err)
	}
}

func TestOldBotClicksArePrunedButHumanClicksAreKept(t *testing.T) {
	client := tests.New(t)
	link := createLink(t, client, "prune1", "https://example.com/")

	now := client.Now()
	client.TravelTo(now.Add(-30 * 24 * time.Hour))
	createClick(t, client, link, true)
	createClick(t, client, link, false)
	client.TravelTo(now)
	createClick(t, client, link, true)

	if err := maintenance.PruneBotClicks(client.Context()); err != nil {
		t.Fatal(err)
	}

	clicks, err := model.Query[models.Click]().Get(client.Context())
	if err != nil {
		t.Fatal(err)
	}
	bots := 0
	for _, click := range clicks {
		if click.IsBot {
			bots++
		}
	}
	if len(clicks) != 2 || bots != 1 {
		t.Errorf("want the human click and the recent bot click, got %+v", clicks)
	}
}

func TestAbandonedEmptyRoomsArePruned(t *testing.T) {
	client := tests.New(t)
	emptyRoom := func(code string) {
		link := models.Link{Code: code, Host: "", Creator: "x", Kind: models.KindRoom}
		if err := model.Create(client.Context(), &link); err != nil {
			t.Fatal(err)
		}
		room := models.Room{LinkID: link.ID, Plugin: models.Empty, Owner: "x", ClaimedAt: client.Now()}
		if err := model.Create(client.Context(), &room); err != nil {
			t.Fatal(err)
		}
	}

	now := client.Now()
	client.TravelTo(now.Add(-10 * 24 * time.Hour))
	emptyRoom("old-empty")
	client.TravelTo(now)
	emptyRoom("new-empty")

	if err := maintenance.PruneEmptyRooms(client.Context()); err != nil {
		t.Fatal(err)
	}

	if link, _ := models.FindLink(client.Context(), "old-empty"); link != nil {
		t.Error("the abandoned room should be gone")
	}
	if link := findLink(t, client, "new-empty"); !link.IsRoom() {
		t.Error("the recent room should stay")
	}
	client.AssertDatabaseCount("rooms", 1)
}
