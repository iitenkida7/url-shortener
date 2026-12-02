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
