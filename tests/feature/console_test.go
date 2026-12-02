package feature_test

import (
	"testing"

	"go.laravel.com/laraveltest"
	"go.laravel.com/model"

	"app/models"
	"app/tests"
)

func createLinkBy(t *testing.T, client *laraveltest.Client, code, host, creator string) {
	t.Helper()
	link := models.Link{Code: code, URL: "https://" + host + "/", Host: host, Creator: creator}
	if err := model.Create(client.Context(), &link); err != nil {
		t.Fatal(err)
	}
}

func isActive(t *testing.T, client *laraveltest.Client, code string) bool {
	t.Helper()
	return findLink(t, client, code).IsActive
}

func TestBlockAndUnblockALink(t *testing.T) {
	client := tests.New(t)
	createLinkBy(t, client, "aaa111", "example.com", "x")

	client.Command("links:block aaa111").AssertSuccessful().AssertErrorOutputContains("Disabled 1 link(s).")
	if isActive(t, client, "aaa111") {
		t.Error("aaa111 should be disabled")
	}
	client.Get("/aaa111").AssertGone()

	client.Command("links:unblock aaa111").AssertSuccessful()
	if !isActive(t, client, "aaa111") {
		t.Error("aaa111 should be enabled again")
	}
	client.WithoutRedirects().Get("/aaa111").AssertStatus(302)

	client.Command("links:block missing").AssertFailed()
}

func TestBlockEveryLinkOfACreatorOrHost(t *testing.T) {
	client := tests.New(t)
	createLinkBy(t, client, "spam01", "spam.example", "spammer")
	createLinkBy(t, client, "spam02", "other.example", "spammer")
	createLinkBy(t, client, "good01", "spam.example", "someone")
	createLinkBy(t, client, "good02", "fine.example", "someone")

	client.Command("links:block --creator spam01").AssertSuccessful()
	if isActive(t, client, "spam01") || isActive(t, client, "spam02") {
		t.Error("every link by the spammer should be disabled")
	}
	if !isActive(t, client, "good01") || !isActive(t, client, "good02") {
		t.Error("other creators' links should stay")
	}

	client.Command("links:block --host spam.example").AssertSuccessful().AssertErrorOutputContains("Disabled 1 link(s).")
	if isActive(t, client, "good01") || !isActive(t, client, "good02") {
		t.Error("only links to spam.example should be disabled")
	}
}

func TestListRecentLinks(t *testing.T) {
	client := tests.New(t)
	createLinkBy(t, client, "list01", "example.com", "x")

	client.Command("links:recent --limit 5").AssertSuccessful().AssertOutputContains("list01")
}
