// Package abuse keeps bots and spam out: form timing, URL checks, creation limits and bot detection.
package abuse

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"net/url"
	"strings"

	"go.laravel.com/config"
	"go.laravel.com/httpclient"
	"go.laravel.com/rate"

	"app/services"
)

// Problem is a message for the visitor, written as an English translation key.
type Problem string

func (p Problem) Error() string { return string(p) }

// Shorteners are always blocked, so nobody hides a destination behind a chain of short links.
var Shorteners = []string{
	"bit.ly", "t.co", "tinyurl.com", "goo.gl", "ow.ly", "is.gd", "v.gd", "buff.ly", "cutt.ly", "rebrand.ly",
	"shorturl.at", "rb.gy", "x.gd", "t.ly", "s.id", "tiny.cc", "bl.ink", "short.io", "bit.do", "qr.ae",
	"lnkd.in", "dlvr.it", "amzn.to", "urx.nu", "00m.in", "shorturl.asia", "u0u.jp",
}

const turnstileURL = "https://challenges.cloudflare.com/turnstile/v0/siteverify"

// Fingerprint turns an IP address or token into an irreversible hash salted with APP_KEY; raw values are never stored.
// It must stay byte-identical to the Rust app's, whose hashes live in the same database...
func Fingerprint(ctx context.Context, value string) string {
	sum := sha256.Sum256([]byte(config.From(ctx).App.Key + "|" + value))
	return hex.EncodeToString(sum[:16])
}

// CreationLimit counts a creation against the global, per-minute and per-day limits, and names the first one exceeded.
func CreationLimit(ctx context.Context, creator string) (string, error) {
	settings := services.From(ctx).Shortener
	checks := []struct {
		key     string
		limit   rate.Limit
		message string
	}{
		{"create:global", rate.PerHour(max(settings.CreateGlobalPerHour, 1)), "We're busy right now. Please try again in a little while."},
		{"create:minute:" + creator, rate.PerMinute(max(settings.CreatePerMinute, 1)), "You're creating links too quickly. Please wait a minute and try again."},
		{"create:day:" + creator, rate.PerDay(max(settings.CreatePerDay, 1)), "You've reached today's limit. Please try again tomorrow."},
	}
	for _, check := range checks {
		limited, err := throttled(ctx, check.key, check.limit)
		if err != nil {
			return "", err
		}
		if limited {
			return check.message, nil
		}
	}
	return "", nil
}

// ShouldCountClick leaves out one visitor's rapid repeat clicks on a link; they're still redirected.
func ShouldCountClick(ctx context.Context, linkID int64, visitor string) (bool, error) {
	limited, err := throttled(ctx, fmt.Sprintf("click:%d:%s", linkID, visitor), rate.PerMinute(3))
	return !limited, err
}

func throttled(ctx context.Context, key string, limit rate.Limit) (bool, error) {
	_, err := rate.Attempt(ctx, key, limit)
	if _, ok := errors.AsType[*rate.TooManyAttemptsError](err); ok {
		return true, nil
	}
	return false, err
}

// VerifyTurnstile checks a Cloudflare Turnstile token. Without keys every submission passes.
func VerifyTurnstile(ctx context.Context, token, ip string) bool {
	settings := services.From(ctx).Shortener
	if !settings.Turnstile() {
		return true
	}
	if token == "" {
		return false
	}

	res, err := httpclient.Form(url.Values{
		"secret":   {settings.TurnstileSecretKey},
		"response": {token},
		"remoteip": {ip},
	}).Post(ctx, turnstileURL)
	if err != nil {
		// When Cloudflare is down, let people through; the creation limits still apply...
		return true
	}
	body, err := res.JSON[map[string]any]()
	if err != nil {
		return false
	}
	success, _ := body["success"].(bool)
	return success
}

// Blocks reports whether a host is a URL shortener or one of BLOCKED_DOMAINS, subdomains included.
func Blocks(settings services.Shortener, host string) bool {
	for _, domain := range Shorteners {
		if MatchesDomain(host, domain) {
			return true
		}
	}
	for _, domain := range settings.BlockedDomains {
		domain = strings.ToLower(strings.TrimLeft(strings.TrimSpace(domain), "."))
		if domain != "" && MatchesDomain(host, domain) {
			return true
		}
	}
	return false
}

func MatchesDomain(host, domain string) bool {
	return host == domain || strings.HasSuffix(host, "."+domain)
}

// OwnHost is the site's own host, such as clk.jp.
func OwnHost(ctx context.Context) string {
	parsed, err := url.Parse(config.From(ctx).App.URL)
	if err != nil {
		return ""
	}
	return strings.ToLower(parsed.Hostname())
}
