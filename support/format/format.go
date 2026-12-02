// Package format renders numbers and times the way the site's views show them.
package format

import (
	"fmt"
	"strconv"
	"strings"
	"time"

	"app/lang"
)

// Thousands writes 12480 as 12,480.
func Thousands(value any) string {
	n, err := strconv.ParseInt(fmt.Sprint(value), 10, 64)
	if err != nil {
		return fmt.Sprint(value)
	}
	digits := strconv.FormatInt(max(n, -n), 10)
	var b strings.Builder
	for i, c := range digits {
		if i > 0 && (len(digits)-i)%3 == 0 {
			b.WriteByte(',')
		}
		b.WriteRune(c)
	}
	if n < 0 {
		return "-" + b.String()
	}
	return b.String()
}

// Ago writes how long ago a moment was, such as "3 minutes ago" or "3 分前".
func Ago(locale lang.Locale, then, now time.Time) string {
	if then.IsZero() {
		return ""
	}
	seconds := int64(max(now.Sub(then), 0) / time.Second)
	var key string
	var count int64
	switch {
	case seconds < 60:
		return lang.Translate(locale, "just now")
	case seconds < 3600:
		key, count = ":count minutes ago", seconds/60
	case seconds < 86_400:
		key, count = ":count hours ago", seconds/3600
	case seconds < 2_592_000:
		key, count = ":count days ago", seconds/86_400
	case seconds < 31_536_000:
		key, count = ":count months ago", seconds/2_592_000
	default:
		key, count = ":count years ago", seconds/31_536_000
	}
	if count == 1 {
		key = strings.Replace(key, "s ago", " ago", 1)
	}
	return lang.Trans(locale, key, "count", count)
}
