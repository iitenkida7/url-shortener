// Package maintenance holds the cleanups the server runs on a timer.
package maintenance

import (
	"context"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/model"

	"app/models"
)

// BotClickRetention is how long bot visits are kept; human clicks feed analytics and stay.
const BotClickRetention = 14 * 24 * time.Hour

// EmptyRoomRetention is how long an abandoned empty room survives after its claim lapses.
const EmptyRoomRetention = 7 * 24 * time.Hour

func PruneBotClicks(ctx context.Context) error {
	_, err := model.Query[models.Click]().
		WhereEq("is_bot", true).
		WhereLt("created_at", date.Now(ctx).Add(-BotClickRetention)).
		Delete(ctx)
	return err
}

// PruneEmptyRooms deletes rooms nobody placed anything in, with their link and visit log.
func PruneEmptyRooms(ctx context.Context) error {
	cutoff := date.Now(ctx).Add(-models.ClaimHours*time.Hour - EmptyRoomRetention)
	rooms, err := model.Query[models.Room]().
		WhereEq("plugin", models.Empty).
		WhereLt("claimed_at", cutoff).
		Limit(500).
		Get(ctx)
	if err != nil {
		return err
	}
	for _, room := range rooms {
		if _, err := model.Query[models.Link]().WhereEq("id", room.LinkID).Delete(ctx); err != nil {
			return err
		}
	}
	return nil
}
