package services

import (
	"context"
	"strings"
	"time"

	laravel "go.laravel.com"
	"go.laravel.com/config"
)

type Services struct {
	Shortener Shortener
}

// Shortener holds the anti-abuse limits and site settings read from the environment.
type Shortener struct {
	CreatePerMinute     int
	CreatePerDay        int
	CreateGlobalPerHour int
	RequestsPerMinute   int
	BlockedDomains      []string
	TurnstileSiteKey    string
	TurnstileSecretKey  string
	AbuseContact        string
	CountryHeader       string
	Timezone            string
}

func New(env *config.Env, app *laravel.App) Services {
	return Services{
		Shortener: Shortener{
			CreatePerMinute:     env.Int("CREATE_PER_MINUTE", 5),
			CreatePerDay:        env.Int("CREATE_PER_DAY", 50),
			CreateGlobalPerHour: env.Int("CREATE_GLOBAL_PER_HOUR", 600),
			RequestsPerMinute:   max(env.Int("REQUESTS_PER_MINUTE", 240), 1),
			BlockedDomains:      env.List("BLOCKED_DOMAINS"),
			TurnstileSiteKey:    strings.TrimSpace(env.String("TURNSTILE_SITE_KEY", "")),
			TurnstileSecretKey:  strings.TrimSpace(env.String("TURNSTILE_SECRET_KEY", "")),
			AbuseContact:        strings.TrimSpace(env.String("ABUSE_CONTACT", "")),
			CountryHeader:       strings.TrimSpace(env.String("COUNTRY_HEADER", "")),
			Timezone:            env.String("DISPLAY_TIMEZONE", "Asia/Tokyo"),
		},
	}
}

func From(ctx context.Context) *Services {
	return laravel.ServicesOf[*Services](ctx)
}

// Turnstile is on only when both keys are set.
func (s Shortener) Turnstile() bool {
	return s.TurnstileSiteKey != "" && s.TurnstileSecretKey != ""
}

func (s Shortener) Zone() *time.Location {
	if zone, err := time.LoadLocation(s.Timezone); err == nil {
		return zone
	}
	return time.FixedZone("JST", 9*60*60)
}
