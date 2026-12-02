package rooms

import (
	"context"
	"errors"
	"slices"

	"go.laravel.com/rate"
	"go.laravel.com/str"
	"go.laravel.com/web"

	"app/models"
	"app/support/abuse"
)

const (
	visitorKey  = "visitor"
	unlockedKey = "unlocked_rooms"
)

// Visitor is the hash of this browser's visitor token, kept in the session. It decides ownership, votes and entries.
func Visitor(r *web.Request) string {
	token, ok := r.Session().Value[string](visitorKey)
	if !ok || token == "" {
		token = str.Random(40)
		r.Session().Put(visitorKey, token)
	}
	return abuse.Fingerprint(r, "visitor|"+token)
}

// IPHash is the request's IP address as an irreversible hash, for rate limits and link creators.
func IPHash(r *web.Request) string {
	return abuse.Fingerprint(r, r.IP())
}

func IsOwner(room *models.Room, visitor string) bool {
	return room.Owner == visitor
}

// ClaimAllowed counts a room claim against the per-IP and global limits.
func ClaimAllowed(ctx context.Context, ipHash string) (bool, error) {
	checks := []struct {
		key   string
		limit rate.Limit
	}{
		{"rooms:global", rate.PerHour(1000)},
		{"rooms:hour:" + ipHash, rate.PerHour(30)},
		{"rooms:day:" + ipHash, rate.PerDay(150)},
	}
	for _, check := range checks {
		if allowed, err := attempt(ctx, check.key, check.limit); !allowed || err != nil {
			return false, err
		}
	}
	return true, nil
}

// ActionAllowed limits writes, votes and password tries per IP, loosely because a whole school shares one Wi-Fi.
func ActionAllowed(ctx context.Context, kind, ipHash string, perHour int) (bool, error) {
	return attempt(ctx, "room-"+kind+":"+ipHash, rate.PerHour(perHour))
}

func attempt(ctx context.Context, key string, limit rate.Limit) (bool, error) {
	_, err := rate.Attempt(ctx, key, limit)
	if _, throttled := errors.AsType[*rate.TooManyAttemptsError](err); throttled {
		return false, nil
	}
	return err == nil, err
}

func Unlocked(r *web.Request, code string) bool {
	codes, _ := r.Session().Value[[]string](unlockedKey)
	return slices.Contains(codes, code)
}

func RememberUnlocked(r *web.Request, code string) {
	codes, _ := r.Session().Value[[]string](unlockedKey)
	if slices.Contains(codes, code) {
		return
	}
	codes = append(codes, code)
	// Keep the session cookie small...
	if len(codes) > 50 {
		codes = codes[1:]
	}
	r.Session().Put(unlockedKey, codes)
}
