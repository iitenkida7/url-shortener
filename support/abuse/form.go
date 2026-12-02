// Package abuse keeps bots and spam out: form timing, URL checks, creation limits and bot detection.
package abuse

import (
	"time"

	"go.laravel.com/date"
	"go.laravel.com/web"
)

// FormShownAt remembers when the shorten form was shown; a submission faster than MinFill is a bot...
const FormShownAt = "form_shown_at"

const MinFill = 1200 * time.Millisecond

func MarkFormShown(r *web.Request) {
	r.Session().Put(FormShownAt, date.Now(r).UnixMilli())
}

// IsTooFast reports a submission sent sooner than MinFill after the form was shown, or without the form at all.
func IsTooFast(r *web.Request) bool {
	shownAt, ok := r.Session().Value[int64](FormShownAt)
	return !ok || date.Now(r).UnixMilli()-shownAt < MinFill.Milliseconds()
}
