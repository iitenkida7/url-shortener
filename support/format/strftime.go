package format

import (
	"fmt"
	"strings"
	"time"
)

// Strftime formats a time with the strftime layouts the Rust app's translations use, such as "%b %-d, %Y %H:%M".
func Strftime(layout string, t time.Time) string {
	var b strings.Builder
	for i := 0; i < len(layout); i++ {
		if layout[i] != '%' || i+1 == len(layout) {
			b.WriteByte(layout[i])
			continue
		}
		i++
		pad := true
		if layout[i] == '-' && i+1 < len(layout) {
			pad = false
			i++
		}
		number := func(n int) {
			if pad {
				fmt.Fprintf(&b, "%02d", n)
			} else {
				fmt.Fprintf(&b, "%d", n)
			}
		}
		switch layout[i] {
		case 'Y':
			fmt.Fprintf(&b, "%d", t.Year())
		case 'm':
			number(int(t.Month()))
		case 'd':
			number(t.Day())
		case 'H':
			number(t.Hour())
		case 'M':
			number(t.Minute())
		case 'S':
			number(t.Second())
		case 'b':
			b.WriteString(t.Month().String()[:3])
		case '%':
			b.WriteByte('%')
		default:
			b.WriteByte('%')
			b.WriteByte(layout[i])
		}
	}
	return b.String()
}
