package rooms

import (
	"context"
	"encoding/json"
	"errors"
	"strings"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/model"
	"go.laravel.com/validation"
	"go.laravel.com/web"

	"app/lang"
	"app/models"
	"app/services"
	"app/support/abuse"
)

// Invalid is a validation error on one field, with the message translated for the visitor.
func Invalid(ctx context.Context, field, key string) error {
	message := lang.Translate(lang.From(ctx), key)
	return &web.InputError{Fields: validation.Errors{{Field: field, Messages: []string{message}}}}
}

// FindRoom finds the link and room behind a code, or nils when the code isn't a room.
func FindRoom(ctx context.Context, code string) (*models.Link, *models.Room, error) {
	link, err := models.FindLink(ctx, code)
	if err != nil || link == nil || !link.IsRoom() {
		return nil, nil, err
	}
	room, err := models.RoomFor(ctx, link)
	if err != nil || room == nil {
		return nil, nil, err
	}
	return link, room, nil
}

// Availability is whether a word can still become someone's room.
type Availability string

const (
	// Free means nobody uses it, including empty rooms whose claim lapsed.
	Free Availability = "free"
	// Yours is an empty room this visitor claimed.
	Yours Availability = "yours"
	// Taken is a room with something inside, an empty room someone else holds, or a short link.
	Taken Availability = "taken"
)

func AvailabilityOf(ctx context.Context, code, visitor string) (Availability, error) {
	_, room, err := FindRoom(ctx, code)
	if err != nil {
		return Taken, err
	}
	if room == nil {
		link, err := models.FindLink(ctx, code)
		if err != nil || link != nil {
			return Taken, err
		}
		return Free, nil
	}
	switch {
	case room.IsEmpty() && IsOwner(room, visitor):
		return Yours, nil
	case room.ClaimExpired(date.Now(ctx)):
		return Free, nil
	}
	return Taken, nil
}

// NormalizeCode strips what people paste before the word, such as https://clk.jp/. Empty means none.
func NormalizeCode(raw string) string {
	raw = strings.TrimSpace(raw)
	if rest, ok := strings.CutPrefix(raw, "https://"); ok {
		raw = rest
	} else if rest, ok := strings.CutPrefix(raw, "http://"); ok {
		raw = rest
	}
	raw = strings.TrimPrefix(raw, "clk.jp")
	return strings.TrimLeft(raw, "/")
}

// Placement is a validated thing to place, not yet written.
type Placement struct {
	Plugin       Plugin
	Data         string
	RedirectURL  string
	RedirectHost string
	Stickers     *string
	OpensAt      *time.Time
	OpenLimit    *int64
	Secret       *string
	Hint         *string
}

// ValidatePlacement checks the plugin's input, the stickers and the opening rules without writing anything.
func ValidatePlacement(ctx context.Context, in Input, ipHash string) (Placement, error) {
	plugin := FindListed(in.Text("plugin"))
	if plugin == nil {
		return Placement{}, Invalid(ctx, "plugin", "Choose what to place.")
	}
	settings := services.From(ctx).Shortener
	now := date.Now(ctx)
	placed, err := plugin.Place(in, Ctx{Context: ctx, Settings: settings, Locale: lang.From(ctx), Now: now})
	if err != nil {
		return Placement{}, Invalid(ctx, "plugin", err.Error())
	}
	stickers, err := CheckStickers(in.List("stickers"))
	if err != nil {
		return Placement{}, Invalid(ctx, "plugin", err.Error())
	}
	data, err := json.Marshal(placed.Data)
	if err != nil {
		return Placement{}, err
	}
	p := Placement{
		Plugin: plugin, Data: string(data), RedirectURL: placed.RedirectURL, RedirectHost: placed.RedirectHost,
		Stickers: optional(stickers),
	}

	if plugin.Gated() {
		if p.OpensAt, err = CheckOpensAt(in.Text("opens_at"), settings.Zone(), now); err != nil {
			return Placement{}, Invalid(ctx, "opens_at", err.Error())
		}
		if in.Text("who") == "first" {
			n, ok := in.Number("open_limit")
			if !ok || n < 1 || n > MaxOpenLimit {
				return Placement{}, Invalid(ctx, "open_limit", "Choose how many people (1–100).")
			}
			p.OpenLimit = &n
		} else if in.Flag("once") {
			one := int64(1)
			p.OpenLimit = &one
		}
		if answer := in.Text("secret"); answer != "" {
			if len([]rune(answer)) > MaxSecretChars {
				return Placement{}, Invalid(ctx, "secret", "That's too long.")
			}
			secret := SecretHash(ctx, answer)
			p.Secret = &secret
			hint, err := CheckText(in.Text("hint"), MaxHintChars, false)
			if err != nil {
				return Placement{}, Invalid(ctx, "secret", err.Error())
			}
			p.Hint = optional(hint)
		}
	}

	if p.RedirectURL != "" {
		message, err := abuse.CreationLimit(ctx, ipHash)
		if err != nil {
			return Placement{}, err
		}
		if message != "" {
			return Placement{}, Invalid(ctx, "plugin", message)
		}
	}
	return p, nil
}

// ErrNotEmpty means the room already holds something, such as after a double submit.
var ErrNotEmpty = errors.New("rooms: the room isn't empty")

// WritePlacement fills a still-empty room and locks it. It never overwrites what's placed.
func WritePlacement(ctx context.Context, link *models.Link, room *models.Room, p Placement) error {
	written, err := model.Query[models.Room]().WhereEq("id", room.ID).WhereEq("plugin", models.Empty).Update(ctx, db.Values{
		"plugin":     p.Plugin.ID(),
		"data":       p.Data,
		"stickers":   p.Stickers,
		"opens_at":   p.OpensAt,
		"open_limit": p.OpenLimit,
		"secret":     p.Secret,
		"hint":       p.Hint,
		"locked_at":  date.Now(ctx),
	})
	if err != nil {
		return err
	}
	if written == 0 {
		return ErrNotEmpty
	}
	if p.RedirectURL != "" {
		return model.Update(ctx, link, db.Values{"url": p.RedirectURL, "host": p.RedirectHost})
	}
	return nil
}

func optional(text string) *string {
	if text == "" {
		return nil
	}
	return &text
}
