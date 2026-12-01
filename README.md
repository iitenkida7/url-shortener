# clk.jp — put anything after the slash

**`clk.jp/any-word`** (Japanese works too) is a *room*. The first person to open it owns it and can put one thing inside — a letter, a voice message, a quiz, a poll, a link… Once placed, nobody can change it, and only people who know the URL can see it. First come, first served.

It's also a free, no-sign-up URL shortener with public analytics. Built with [Laravel for Rust](https://crates.io/crates/laravel-rust) (`laravel-rust` 0.1.2) and SQLite. Live at **https://clk.jp**.

## Rooms

- Opening an unknown code creates a room (bots don't). The first human visitor owns it — ownership lives in their browser session — and has 24 hours to place something; after that, the next visitor gets the room. Abandoned empty rooms are cleaned up after a week.
- Every visit is logged like a short link (`/{code}+` shows the owner analytics).
- Once something is placed, the room never changes. Message boards and polls can be closed by the owner.
- Opening options for letters, voice messages and links: ⏳ time capsule, 💣 one-time, 🔐 password with a riddle hint.
- Safety: no links in text, per-IP limits on claiming/posting, a report button (3 reporters hide a room), `links:block`.

### Plugins (one feature = one plugin)

| | Plugin | What it does |
|---|---|---|
| 💌 | `letter` | A message on letter paper, with stickers |
| 💘 | `affinity` | Friends type their name to get a compatibility %; only the owner sees who checked |
| 🎙 | `voice` | Text read aloud in a chosen voice (browser speech synthesis — no audio files) |
| 🎯 | `quiz` | “How well do you know me?” 3–5 questions, score card, ranking |
| 🖊 | `guestbook` | Everyone writes one line |
| 🗳 | `poll` | 2–4 choices, one vote each, results after voting |
| 🎲 | `lottery` | Everyone draws once; optional “while supplies last” |
| 🔮 | `omikuji` | Custom fortune slips, one draw a day (normal / lucky / cursed-only) |
| 🎉 | `cracker` | Mash a button to send congrats; total + top 3 |
| ⏰ | `countdown` | Countdown with “waiting together” |
| 🎵 | `musicbox` | Tap a melody (or a public-domain preset); Web Audio playback |
| 🔗 | `url` | A short link with the name you chose |

Nothing stores files: everything is text in SQLite and rendered or synthesized in the browser.

**Adding a plugin:** implement `rooms::Plugin` in `src/rooms/plugins/<id>.rs` (validate the place form → `data` JSON; optionally validate visitor entries), add `resources/views/rooms/plugins/<id>/form.html` and `view.html`, register it in `rooms::PLUGINS`, and add strings to `lang/ja.json`. Storage, ownership, opening options, limits and reports are handled by `http/controllers/rooms.rs`; no schema changes are needed (plugin data lives in `rooms.data`, visitor entries in `room_entries`).

The last batch of plugins was proposed by the PM and screened by a marketer review (approved: love match, quiz, lucky draw, fortune slips, party popper, countdown, music box; rejected: anonymous question box, scheduling, word chain).

## Sharing

- Every page has Open Graph / Twitter card tags. Images are PNGs rendered on the fly (`/og.png`, `/{code}/og.png`) from an SVG card with resvg — nothing is stored. They use Zen Maru Gothic (downloaded into the Docker image at build time) and Noto Color Emoji.
- Room cards only tease what's inside (“You've got a letter 💌”, the poll question, “🔐 You need the password”…). Letter bodies and anything behind an opening option never appear in a card.
- Crawlers usually send no `Accept-Language`, so a URL containing Japanese gets a Japanese card.
- Share buttons (`partials/share.html`): the phone's share sheet (for Instagram stories and anything else), LINE, X, Threads, copy link and QR. Result screens (love match, quiz, lucky draw, fortune) share the result text.

## Short links

- **`/`** — landing page: room finder and the classic link generator. Paste a URL and hit “Shorten” (`https://` is optional).
- **`/{code}`** — redirects (302) to the destination and records the click.
- **`/{code}+`** — public analytics anyone can view: daily clicks, hour of day, referrers, devices, browsers, OS and languages.
- **`/{code}/qr.svg`** — QR code.

English by default; Japanese when the browser’s `Accept-Language` prefers `ja`.
A rewrite of the original [clk.jp](https://github.com/iitenkida7/clk.jp) (Laravel / PHP).

## Social previews (OGP)

When a short link is posted on X, Facebook, LINE, Slack, Discord and others, **the destination’s OGP card (title, description, image) is shown**:
their preview bots follow the 302 redirect and read the destination page.

- Bots get the same 302 as people. Their visits are recorded but not counted as clicks.
- `robots.txt` allows crawling (X’s bot honors robots.txt and shows no card if blocked). Analytics pages are `noindex`.
- Preview bots come from few IPs in bursts, so redirects have a looser rate limit than pages.

## Abuse prevention

| Measure | Details |
|---|---|
| URL policy | http/https only. Rejects other shorteners, this service’s own domain, internal addresses (localhost, private IPs, `.local`, …) and URLs with credentials. Add more with `BLOCKED_DOMAINS` |
| Rate limits | Creation: 5/min and 50/day per IP, 600/hour overall (shown on the page). Requests: 240/min per IP for pages and 10× that for redirects (`Throttle`, 429 when exceeded) |
| Bot protection | Honeypot field, rejects submissions less than 1.2 s after the form was shown, CSRF. Optional Cloudflare Turnstile |
| Clean analytics | Bots and link previews are excluded; repeat clicks by the same visitor (over 3/min) aren’t counted |
| Privacy | IP addresses are never stored — only an irreversible hash salted with `APP_KEY` |
| Moderation | `links:block` disables a link immediately (410) |
| Headers | CSP with a per-request script nonce (no `unsafe-inline` for scripts), Referrer-Policy, Permissions-Policy, and HSTS in production (`src/http/middleware.rs`) |
| Housekeeping | Bot clicks older than 14 days are deleted automatically (an in-server tick every 6 hours) |

## Frontend

No build step other than Rust: assets come from a CDN (jsDelivr, pinned versions with SRI).

- **Tailwind CSS v4** (`@tailwindcss/browser`) — design tokens live in `@theme` in `layouts/app.html`; dark mode overrides the same variables. Shared pieces (`.btn`, `.card`, …) are in `@layer components`.
- **htmx 2** — the shorten form swaps only `#generator` (it falls back to a normal POST without JavaScript). `allowEval: false`, so the CSP has no `unsafe-eval`.
- Inline `<script>` tags carry `nonce="{{ csp_nonce() }}"` (Laravel for Rust 0.1.2’s `view::use_csp_nonce`). Styles keep `unsafe-inline` because the Tailwind browser build injects `<style>` at runtime.

The browser build of Tailwind logs a “not for production” warning in the console. If that ever matters, pre-build the CSS with the standalone Tailwind CLI binary.

## Localization

Laravel-style JSON translations: the key is the English text, and `lang/ja.json` holds the Japanese.
Missing keys fall back to English.

- Templates: `{{ __("Shorten") }}`, with placeholders `{{ __("Last click :ago", ago=...) }}`
- Rust: `support::lang::translate(locale, "...")` / `trans(locale, "...", &[("name", value)])`
- The `localize` middleware picks the locale from `Accept-Language` (Japanese only when it is the top preference), shares it with views as `locale`, and sends `Content-Language` and `Vary: Accept-Language`.
- Stored analytics values are language-neutral keys (`mobile`, `desktop`, …) and are translated when displayed.

## Local development

```bash
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run            # http://127.0.0.1:8000
cargo test
```

Requires rustc 1.99 or later.

## Deployment (Fly.io)

Same approach as `engawa_prod`: `fly.toml` plus GitHub Actions (`.github/workflows/deploy.yml`).
SQLite lives on the volume at `/data`, so **always run a single machine** (the workflow runs `fly scale count 1` on every deploy).

### First-time setup

No CLI needed — just register one token.

1. Fly dashboard → **Tokens** → create an org token.
2. GitHub repository → Settings → Secrets and variables → Actions → **New repository secret**
   - Name: `FLY_API_TOKEN`, Secret: the token from step 1
   - The org is detected from the token. To pick one explicitly, add a `FLY_ORG` variable (the org slug).
3. Actions → `deploy` → **Run workflow** (after that, every push to `main` deploys).

On the first run the workflow creates the `clk-jp` app, the `clk_data` volume (nrt, 1 GB) and a random `APP_KEY` (masked in logs) if they don’t exist.
Later runs only deploy, then run `fly scale count 1` and check `https://clk-jp.fly.dev/up`.
Without `FLY_API_TOKEN` the deploy is skipped with a warning.

For the custom domain, add a certificate (dashboard → Certificates, or `fly certs add clk.jp --app clk-jp`) and set the A / AAAA records it shows in DNS.

### Environment variables

Defaults are in `[env]` in `fly.toml`; secrets go in `fly secrets`.

| Variable | Default | Description |
|---|---|---|
| `APP_URL` | `https://clk.jp` | Public URL used to display short links |
| `APP_KEY` | — | **Required (secret).** Encrypts sessions and salts IP hashes; changing it resets unique-visitor matching |
| `TRUSTED_PROXIES` | private ranges | Proxies whose `X-Forwarded-For` is trusted (Fly’s edge) |
| `COUNTRY_HEADER` | none | Header carrying the country code (`cf-ipcountry` behind Cloudflare) |
| `CREATE_PER_MINUTE` / `CREATE_PER_DAY` / `CREATE_GLOBAL_PER_HOUR` | 5 / 50 / 600 | Creation rate limits |
| `REQUESTS_PER_MINUTE` | 240 | Requests per IP for pages (redirects get 10×) |
| `BLOCKED_DOMAINS` | none | Extra domains to block (comma-separated, subdomains included) |
| `TURNSTILE_SITE_KEY` / `TURNSTILE_SECRET_KEY` | none | Set both to enable Turnstile |
| `ABUSE_CONTACT` | none | Abuse report address shown in the footer |
| `TRUSTED_HOSTS` | `*.fly.dev` | Hosts accepted besides the `APP_URL` host |
| `DISPLAY_TIMEZONE` | `Asia/Tokyo` | Time zone for dates and hours in analytics |

## Operations

```bash
fly ssh console -C "/app/clk links:recent --limit 50"        # recently created links
fly ssh console -C "/app/clk links:block abc123"             # disable one link
fly ssh console -C "/app/clk links:block abc123 --creator"   # disable every link by the same creator
fly ssh console -C "/app/clk links:block example.com --host" # disable every link to a domain
fly ssh console -C "/app/clk links:unblock abc123"           # re-enable
fly ssh console -C "sqlite3 /data/clk.sqlite"                # raw SQL
```

Backups: `fly ssh sftp get /data/clk.sqlite` (Fly also snapshots volumes daily).

## Project layout

Follows Laravel for Rust conventions: the app is the library crate `app`; the `clk` binary only calls `app::configure().run()`.

```
src/
  rooms/                  plugin trait + registry (mod.rs) and one file per plugin (plugins/)
  main.rs                 entry point (app::configure().run())
  lib.rs                  the `app` crate
  app.rs                  Application::configure(): middleware, views, routes, migrations, ticks
  config.rs               `Shortener` config section (#[derive(Section)], discovered automatically)
  routes/web.rs           web routes (with Throttle)
  http/
    controllers/          home (landing page, create) / links (redirect, QR) / rooms / stats (analytics)
    requests/             form input (#[laravel::input])
    resources.rs          view models
    middleware.rs         localize + security headers (#[middleware])
  models/                 Link / Click (#[model])
  console/links.rs        #[command] functions (links:block / unblock / recent, discovered automatically)
  support/                abuse / analytics / format (view helpers) / lang (i18n) / maintenance / rooms (room rules)
  testing.rs              test app for #[laravel::test] (in-memory SQLite + refresh_database)
database/migrations/      migrations
lang/ja.json              Japanese translations
resources/views/          MiniJinja templates (landing page, analytics, 410; errors/ for 404, 419, 429, 4xx, 5xx)
tests/                    HTTP and console feature tests
```

- Client IPs come from the framework’s `request.ip()` (`trust_proxies` trusts Fly’s edge).
- `host` and `abuse_contact` are shared with every view via `ViewConfig::share`.
- Config sections and commands in the `app` crate are discovered by the framework (no `discover` calls needed).
