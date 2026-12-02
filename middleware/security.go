package middleware

import (
	"crypto/rand"
	"strings"

	"go.laravel.com/config"
	"go.laravel.com/vite"
	"go.laravel.com/web"
)

// SecurityHeaders adds a nonce-based Content Security Policy and the headers Laravel doesn't set by default.
type SecurityHeaders struct{}

func (SecurityHeaders) Handle(r *web.Request, next web.Next) *web.Response {
	nonce := rand.Text()
	res := next(r.WithContext(vite.WithCSPNonce(r.Context(), nonce)))

	res = setDefault(res, "Content-Security-Policy", contentSecurityPolicy(nonce))
	res = setDefault(res, "Referrer-Policy", "strict-origin-when-cross-origin")
	res = setDefault(res, "Permissions-Policy", "camera=(), microphone=(), geolocation=(), interest-cohort=()")
	if config.From(r).App.Env == "production" {
		res = setDefault(res, "Strict-Transport-Security", "max-age=31536000; includeSubDomains")
	}
	return res
}

func contentSecurityPolicy(nonce string) string {
	return strings.Join([]string{
		"default-src 'self'",
		"script-src 'self' 'nonce-" + nonce + "' https://cdn.jsdelivr.net https://challenges.cloudflare.com",
		"style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
		"font-src 'self' https://fonts.gstatic.com",
		"img-src 'self' data:",
		"media-src 'self' data:",
		"frame-src https://challenges.cloudflare.com",
		"connect-src 'self' https://challenges.cloudflare.com",
		"base-uri 'none'",
		"form-action 'self'",
		"frame-ancestors 'none'",
		"object-src 'none'",
	}, "; ")
}

// setDefault keeps a header that the handler already chose, such as a redirect's Referrer-Policy...
func setDefault(res *web.Response, name, value string) *web.Response {
	if res.Header.Get(name) != "" {
		return res
	}
	return res.WithHeader(name, value)
}
