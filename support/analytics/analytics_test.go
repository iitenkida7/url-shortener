package analytics_test

import (
	"testing"

	"go.laravel.com/laraveltest"

	"app/support/analytics"
	"app/tests"
)

func TestClassifiesUserAgents(t *testing.T) {
	cases := []struct {
		ua   string
		want analytics.Visit
	}{
		{
			"Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
			analytics.Visit{Browser: "Safari", OS: "iOS", Device: "mobile"},
		},
		{
			"Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 Safari Line/14.1.0",
			analytics.Visit{Browser: "LINE", OS: "iOS", Device: "mobile"},
		},
		{
			"Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
			analytics.Visit{Browser: "Edge", OS: "Windows", Device: "desktop"},
		},
		{
			"Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
			analytics.Visit{Browser: "Chrome", OS: "Android", Device: "tablet"},
		},
		{"Twitterbot/1.0", analytics.Visit{Browser: "Other", OS: "Other", Device: "desktop", IsBot: true}},
	}
	for _, c := range cases {
		if got := analytics.Classify(c.ua); got != c.want {
			t.Errorf("Classify(%q) = %+v, want %+v", c.ua, got, c.want)
		}
	}

	for _, bot := range []string{"Twitterbot/1.0", "Slackbot-LinkExpanding 1.0", "facebookexternalhit/1.1", "curl/8.5.0", ""} {
		if !analytics.IsBot(bot) {
			t.Errorf("%q should be a bot", bot)
		}
	}
}

func TestSummarizesReferrers(t *testing.T) {
	ctx := tests.New(t, laraveltest.Env(map[string]string{"APP_URL": "https://clk.test"})).Context()

	for referer, want := range map[string]string{
		"https://t.co/abc":             "x.com",
		"https://www.google.co.jp/":    "google",
		"https://www.example.com/page": "example.com",
		"https://clk.test/abc+":        "",
		"":                             "",
	} {
		got := analytics.ReferrerHost(ctx, referer)
		if (want == "" && got != nil) || (want != "" && (got == nil || *got != want)) {
			t.Errorf("ReferrerHost(%q) = %v, want %q", referer, got, want)
		}
	}
}

func TestReadsThePrimaryLanguage(t *testing.T) {
	for header, want := range map[string]string{"ja,en-US;q=0.9": "ja", "en-US,en;q=0.9": "en", "*": "", "": ""} {
		got := analytics.Language(header)
		if (want == "" && got != nil) || (want != "" && (got == nil || *got != want)) {
			t.Errorf("Language(%q) = %v, want %q", header, got, want)
		}
	}
}

func TestDecimalsPrintLikeTheRustTemplates(t *testing.T) {
	for value, want := range map[analytics.Decimal]string{100: "100.0", 33.3: "33.3", 0: "0.0"} {
		if got := value.String(); got != want {
			t.Errorf("Decimal(%v) = %q, want %q", float64(value), got, want)
		}
	}
}
