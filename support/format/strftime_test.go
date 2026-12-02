package format_test

import (
	"testing"
	"time"

	"app/support/format"
)

func TestStrftime(t *testing.T) {
	at := time.Date(2026, 3, 5, 9, 7, 0, 0, time.UTC)
	for layout, want := range map[string]string{
		"%b %-d, %Y %H:%M":  "Mar 5, 2026 09:07",
		"%Y年%-m月%-d日 %H:%M": "2026年3月5日 09:07",
		"%m/%d 100%%":       "03/05 100%",
	} {
		if got := format.Strftime(layout, at); got != want {
			t.Errorf("Strftime(%q) = %q, want %q", layout, got, want)
		}
	}
}
