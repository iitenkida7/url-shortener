package rooms

import (
	"context"

	"go.laravel.com/date"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"app/models"
)

// Gate is what stands between a visitor and what's inside a room, checked in this order.
type Gate string

const (
	NoGate Gate = ""
	// GateCapsule is a time capsule: closed until its opening time.
	GateCapsule Gate = "capsule"
	// GateSecret asks for the password.
	GateSecret Gate = "secret"
	// GateUnopened is a first-N room the visitor hasn't opened yet, with spots left.
	GateUnopened Gate = "unopened"
	// GateAlreadyOpened is a first-N room whose N people have all opened it.
	GateAlreadyOpened Gate = "already_opened"
)

func GateFor(r *web.Request, room *models.Room, visitor, code string) (Gate, error) {
	if room.OpensAt != nil && room.OpensAt.After(date.Now(r)) {
		return GateCapsule, nil
	}
	if room.Secret != nil && !Unlocked(r, code) {
		return GateSecret, nil
	}
	if room.OpenLimit == nil {
		return NoGate, nil
	}
	opened, err := HasOpened(r, room, visitor)
	if err != nil || opened {
		return NoGate, err
	}
	count, err := Opens(r, room)
	if err != nil {
		return NoGate, err
	}
	if int64(count) < *room.OpenLimit {
		return GateUnopened, nil
	}
	return GateAlreadyOpened, nil
}

// Opens counts the people who opened a first-N room.
func Opens(ctx context.Context, room *models.Room) (int, error) {
	return model.Query[models.RoomOpen]().WhereEq("room_id", room.ID).Count(ctx)
}

func HasOpened(ctx context.Context, room *models.Room, visitor string) (bool, error) {
	return model.Query[models.RoomOpen]().WhereEq("room_id", room.ID).WhereEq("visitor", visitor).Exists(ctx)
}

// RecordOpen records the visitor as an opener while spots are left. When people open it at the same moment,
// only the first N rows recorded stay.
func RecordOpen(r *web.Request, room *models.Room, visitor, code string) error {
	if room.OpenLimit == nil {
		return nil
	}
	gate, err := GateFor(r, room, visitor, code)
	if err != nil || gate != GateUnopened {
		return err
	}
	if err := model.Create(r, &models.RoomOpen{RoomID: room.ID, Visitor: visitor}); err != nil {
		return nil
	}
	first, err := model.Query[models.RoomOpen]().WhereEq("room_id", room.ID).Oldest("id").Limit(int(max(*room.OpenLimit, 0))).Get(r)
	if err != nil {
		return err
	}
	for _, open := range first {
		if open.Visitor == visitor {
			return nil
		}
	}
	_, err = model.Query[models.RoomOpen]().WhereEq("room_id", room.ID).WhereEq("visitor", visitor).Delete(r)
	return err
}
