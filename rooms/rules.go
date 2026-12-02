package rooms

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"slices"
	"strings"
	"time"
	"unicode"

	"go.laravel.com/config"
)

// Stickers are what owners may stick on their room.
var Stickers = []string{"🎀", "🫧", "🍓", "🍒", "🦋", "🌷", "🧸", "💌", "🌙", "⭐", "🫶", "💿", "🐰", "🍰", "🌈", "👑"}

const (
	MaxStickers    = 3
	MaxCodeChars   = 32
	MaxTextChars   = 280
	MaxEntryChars  = 140
	MaxNameChars   = 20
	MaxTitleChars  = 60
	MaxSecretChars = 40
	MaxHintChars   = 80
	MaxOpenLimit   = 100
	MaxEntries     = 300
	// ReportsToHide is how many people must report a room before it hides itself.
	ReportsToHide = 3
)

// reserved are names the routes and operations use, so they can't be rooms.
var reserved = []string{
	"shorten", "go", "check", "new", "og.png", "up", "robots.txt", "favicon.ico", "api", "admin", "about", "terms", "privacy",
}

// ValidCode reports whether code can be a room: 1–32 letters or digits (Japanese too) and - _ ., not starting with a dot.
func ValidCode(code string) bool {
	count := len([]rune(code))
	if count < 1 || count > MaxCodeChars || strings.HasPrefix(code, ".") {
		return false
	}
	for _, c := range code {
		if !isAlphanumeric(c) && c != '-' && c != '_' && c != '.' {
			return false
		}
	}
	return !slices.Contains(reserved, strings.ToLower(code))
}

// isAlphanumeric matches Rust's char::is_alphanumeric: the Alphabetic property or a numeric category.
func isAlphanumeric(c rune) bool {
	return unicode.In(c, unicode.L, unicode.Nl, unicode.Other_Alphabetic, unicode.N)
}

// Path is a room's path, with everything but RFC 3986's unreserved characters percent-encoded.
func Path(code string) string {
	var b strings.Builder
	b.WriteByte('/')
	for _, c := range []byte(code) {
		if c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || c == '-' || c == '_' || c == '.' || c == '~' {
			b.WriteByte(c)
		} else {
			fmt.Fprintf(&b, "%%%02X", c)
		}
	}
	return b.String()
}

// ContainsURL spots links in text; letters and message boards can't spread them.
func ContainsURL(text string) bool {
	lower := strings.ToLower(text)
	if strings.Contains(lower, "http://") || strings.Contains(lower, "https://") || strings.Contains(lower, "www.") {
		return true
	}
	for _, word := range strings.FieldsFunc(lower, unicode.IsSpace) {
		host, _, _ := strings.Cut(word, "/")
		host, _, _ = strings.Cut(host, "?")
		host, _, _ = strings.Cut(host, "#")
		host = strings.TrimFunc(host, func(c rune) bool { return !isASCIIAlphanumeric(c) })
		if looksLikeDomain(host) {
			return true
		}
	}
	return false
}

func looksLikeDomain(word string) bool {
	if !strings.Contains(word, ".") {
		return false
	}
	parts := strings.Split(word, ".")
	tld := parts[len(parts)-1]
	if len(tld) < 2 || len(tld) > 6 {
		return false
	}
	for _, c := range tld {
		if c < 'a' || c > 'z' {
			return false
		}
	}
	return !slices.Contains(parts, "")
}

func isASCIIAlphanumeric(c rune) bool {
	return c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9'
}

// CheckText validates free text (already trimmed). An empty optional text is "".
func CheckText(text string, max int, required bool) (string, error) {
	text = strings.TrimSpace(text)
	if text == "" {
		if required {
			return "", Problem("Please write something.")
		}
		return "", nil
	}
	if len([]rune(text)) > max {
		return "", Problem("That's too long.")
	}
	if strings.Count(text, "\n")+1 > 12 {
		return "", Problem("Too many line breaks.")
	}
	if ContainsURL(text) {
		return "", Problem("Links can't go in text. Place a URL instead.")
	}
	return text, nil
}

// CheckStickers keeps known stickers once each, joined by spaces, or "" for none.
func CheckStickers(stickers []string) (string, error) {
	var picked []string
	for _, sticker := range stickers {
		sticker = strings.TrimSpace(sticker)
		if !slices.Contains(Stickers, sticker) {
			return "", Problem("Pick stickers from the list.")
		}
		if !slices.Contains(picked, sticker) {
			picked = append(picked, sticker)
		}
	}
	if len(picked) > MaxStickers {
		return "", Problem("Up to 3 stickers.")
	}
	return strings.Join(picked, " "), nil
}

var civilLayouts = []string{
	"2006-01-02T15:04", "2006-01-02T15:04:05", "2006-01-02T15:04:05.999999999",
	"2006-01-02 15:04", "2006-01-02 15:04:05", "2006-01-02 15:04:05.999999999", "2006-01-02",
}

// CheckOpensAt reads a datetime-local value in the display time zone: in the future and within 10 years. Empty is nil.
func CheckOpensAt(value string, zone *time.Location, now time.Time) (*time.Time, error) {
	value = strings.TrimSpace(value)
	if value == "" {
		return nil, nil
	}
	var at time.Time
	var err error
	for _, layout := range civilLayouts {
		if at, err = time.ParseInLocation(layout, value, zone); err == nil {
			break
		}
	}
	if err != nil {
		return nil, Problem("Pick a valid date and time.")
	}
	if !at.After(now) {
		return nil, Problem("The opening time has to be in the future.")
	}
	if at.After(now.Add(24 * 366 * 10 * time.Hour)) {
		return nil, Problem("The opening time has to be within 10 years.")
	}
	at = at.UTC()
	return &at, nil
}

// SecretHash hashes a password ignoring case and every space; only the hash is kept.
// The hash must match the Rust app's byte for byte: production rooms keep it.
func SecretHash(ctx context.Context, answer string) string {
	return secretHash(config.From(ctx).App.Key, answer)
}

func secretHash(appKey, answer string) string {
	sum := sha256.Sum256([]byte(appKey + "|secret|" + Fold(answer)))
	return hex.EncodeToString(sum[:16])
}

// Fold drops every space and lowercases, so "Strawberry Milk" and "strawberrymilk" compare equal.
func Fold(text string) string {
	var b strings.Builder
	for _, c := range text {
		switch {
		case unicode.IsSpace(c):
		case c == 'İ':
			// Rust lowercases İ to two characters...
			b.WriteString("i̇")
		default:
			b.WriteRune(unicode.ToLower(c))
		}
	}
	return b.String()
}
