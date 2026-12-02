package bootstrap

import (
	"context"
	"html/template"
	"net/url"
	"strings"
	"time"

	laravel "go.laravel.com"
	"go.laravel.com/config"
	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/db/sqlite"
	"go.laravel.com/middleware"

	"app/commands"
	"app/database/migrations"
	"app/database/schema"
	"app/database/seeders"
	"app/lang"
	appmiddleware "app/middleware"
	"app/resources"
	"app/routes"
	"app/services"
	"app/support/format"
	"app/support/maintenance"
)

func Options() laravel.Options {
	return laravel.Options{
		Routes: laravel.Routes{
			Web:    routes.Web,
			Health: "/up",
		},
		Middleware: func(m *laravel.Middleware, cfg *config.Config) {
			// Fly's proxy sits on a private network and replaces X-Forwarded-For...
			m.Proxies = []string{"10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7", "127.0.0.1", "::1"}
			m.Replace(middleware.TrustHosts{Hosts: trustedHosts(cfg)})
			m.Global.Append(appmiddleware.Localize{}, appmiddleware.SecurityHeaders{})
		},
		Views:     resources.Views,
		ViewFuncs: viewFuncs,

		Drivers:    []db.Driver{sqlite.Driver},
		Migrations: migrations.All,
		Schema:     schema.Dumps,
		Seeders:    seeders.All,

		Commands: commands.All,
		Ticks: []laravel.Tick{
			{Name: "prune-bot-clicks", Every: 6 * time.Hour, Jitter: 10 * time.Minute, Run: maintenance.PruneBotClicks},
			{Name: "prune-empty-rooms", Every: 6 * time.Hour, Jitter: 10 * time.Minute, Run: maintenance.PruneEmptyRooms},
		},

		Services: laravel.BuildServices(services.New),
	}
}

func trustedHosts(cfg *config.Config) []string {
	hosts := []string{"*.fly.dev"}
	if host := Host(cfg.App.URL); host != "" {
		hosts = append(hosts, host, "*."+host)
	}
	return hosts
}

// Host is the bare host of a URL, such as clk.jp.
func Host(appURL string) string {
	parsed, err := url.Parse(appURL)
	if err != nil {
		return ""
	}
	return strings.ToLower(parsed.Hostname())
}

func viewFuncs(ctx context.Context) template.FuncMap {
	locale := lang.From(ctx)
	return template.FuncMap{
		"__":     func(key string, pairs ...any) string { return lang.Trans(locale, key, pairs...) },
		"locale": func() string { return string(locale) },
		"num":    format.Thousands,
		"ago":    func(t time.Time) string { return format.Ago(locale, t, date.Now(ctx)) },
		"host": func() string {
			appURL := config.From(ctx).App.URL
			if host := Host(appURL); host != "" {
				return host
			}
			return appURL
		},
		"appURL":       func() string { return strings.TrimRight(config.From(ctx).App.URL, "/") },
		"abuseContact": func() string { return services.From(ctx).Shortener.AbuseContact },
		// markup lets a translation carry trusted tags we wrote ourselves, such as <code>+</code>...
		"markup":   func(html string) template.HTML { return template.HTML(html) },
		"shortURL": func(code string) string { return shortURL(ctx, code) },
		"statsURL": func(code string) string { return shortURL(ctx, code) + "+" },
		"withoutScheme": func(link string) string {
			return strings.TrimPrefix(strings.TrimPrefix(link, "https://"), "http://")
		},
		"inc": func(i int) int { return i + 1 },
		// tilt gives each sticker in a grid a slightly different angle...
		"tilt":            func(i, cycle int) int { return []int{-6, 5, -3, 6, -5, 4, -4, 3}[i%cycle] },
		"codeStatusClass": codeStatusClass,
		"add":             func(a, b int) int { return a + b },
		// cycle picks the i-th of a repeating set of values, such as tints for a grid of cards...
		"cycle": func(i int, values ...string) string { return values[i%len(values)] },
		// strftime also takes an RFC 3339 string, as a countdown keeps its time in the room's JSON data...
		"strftime": func(layout string, t any) string {
			zone := services.From(ctx).Shortener.Zone()
			switch t := t.(type) {
			case time.Time:
				return format.Strftime(layout, t.In(zone))
			case *time.Time:
				if t != nil {
					return format.Strftime(layout, t.In(zone))
				}
			case string:
				if at, err := time.Parse(time.RFC3339Nano, t); err == nil {
					return format.Strftime(layout, at.In(zone))
				}
			}
			return ""
		},
	}
}

func shortURL(ctx context.Context, code string) string {
	return strings.TrimRight(config.From(ctx).App.URL, "/") + "/" + url.PathEscape(code)
}

func codeStatusClass(status string, peek bool) string {
	switch {
	case peek && status == "taken":
		return "text-ink-2"
	case status == "free" || status == "yours":
		return "text-good"
	case status == "taken" || status == "invalid":
		return "text-bad"
	}
	return "text-muted"
}
