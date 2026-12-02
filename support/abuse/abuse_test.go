package abuse_test

import (
	"strings"
	"testing"

	"go.laravel.com/laraveltest"

	"app/support/abuse"
	"app/tests"
)

func newClient(t *testing.T) *laraveltest.Client {
	return tests.New(t, laraveltest.Env(map[string]string{
		"APP_URL":         "https://clk.test",
		"APP_KEY":         "base64:c2VjcmV0LWtleS1mb3ItdGVzdHMtMDEyMzQ1Njc4OTAx",
		"BLOCKED_DOMAINS": "evil.example",
	}))
}

func TestFingerprintMatchesTheRustApp(t *testing.T) {
	client := newClient(t)

	// sha256("base64:c2VjcmV0LWtleS1mb3ItdGVzdHMtMDEyMzQ1Njc4OTAx|203.0.113.7"), first 16 bytes...
	got := abuse.Fingerprint(client.Context(), "203.0.113.7")
	if want := "29747c7586f0549e2fe6786a92c610cf"; got != want {
		t.Errorf("Fingerprint = %s, want %s", got, want)
	}
}

func TestAcceptsAndNormalizesURLs(t *testing.T) {
	ctx := newClient(t).Context()

	for raw, want := range map[string][2]string{
		"example.com/a?b=1":              {"https://example.com/a?b=1", "example.com"},
		" https://Example.COM ":          {"https://example.com/", "example.com"},
		"http://例え.jp/パス":                {"http://xn--r8jz45g.jp/%E3%83%91%E3%82%B9", "xn--r8jz45g.jp"},
		"HTTPS://example.com:443/a/../b": {"https://example.com/b", "example.com"},
		"example.com:8080/x#frag ment":   {"", ""},
		"http://my_site.example.com/":    {"http://my_site.example.com/", "my_site.example.com"},
		"example.com/?q=it's":            {"https://example.com/?q=it%27s", "example.com"},
	} {
		url, host, err := abuse.CheckURL(ctx, raw)
		if want[0] == "" {
			if err == nil {
				t.Errorf("CheckURL(%q) should fail", raw)
			}
			continue
		}
		if err != nil || url != want[0] || host != want[1] {
			t.Errorf("CheckURL(%q) = %q, %q, %v; want %q, %q", raw, url, host, err, want[0], want[1])
		}
	}
}

func TestRejectsDangerousURLs(t *testing.T) {
	ctx := newClient(t).Context()

	for _, raw := range []string{
		"",
		"javascript:alert(1)",
		"ftp://example.com/file",
		"https://user:pass@example.com/",
		"http://localhost:8080/",
		"http://127.0.0.1/",
		"http://0x7f.1/",
		"http://10.0.0.5/",
		"http://192.168.1.1/",
		"http://169.254.169.254/latest/meta-data",
		"http://[::1]/",
		"http://[::ffff:10.0.0.1]/",
		"http://intranet/",
		"http://printer.local/",
		"https://clk.test/abc",
		"https://www.clk.test/abc",
		"https://bit.ly/x",
		"https://sub.evil.example/",
		"https://exa mple.com/",
		"https://example.com/" + strings.Repeat("a", abuse.MaxURLLength),
	} {
		if _, _, err := abuse.CheckURL(ctx, raw); err == nil {
			t.Errorf("%q should be rejected", raw)
		}
	}
}

func TestExplainsWhyAURLIsRejected(t *testing.T) {
	ctx := newClient(t).Context()

	_, _, err := abuse.CheckURL(ctx, "https://bit.ly/abc")
	if err == nil || err.Error() != "URLs on this domain can't be shortened (including other URL shorteners)." {
		t.Errorf("unexpected error %v", err)
	}
}
