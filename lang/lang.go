// Package lang translates the interface. English text is the key; lang/ja.json maps it to Japanese.
package lang

import (
	"context"
	_ "embed"
	"encoding/json"
	"fmt"
	"slices"
	"strconv"
	"strings"
)

type Locale string

const (
	En Locale = "en"
	Ja Locale = "ja"
)

//go:embed ja.json
var jaJSON []byte

var japanese = func() map[string]string {
	var entries map[string]string
	if err := json.Unmarshal(jaJSON, &entries); err != nil {
		panic(fmt.Errorf("lang/ja.json: %w", err))
	}
	return entries
}()

type localeKey struct{}

func WithLocale(ctx context.Context, locale Locale) context.Context {
	return context.WithValue(ctx, localeKey{}, locale)
}

func From(ctx context.Context) Locale {
	if locale, ok := ctx.Value(localeKey{}).(Locale); ok {
		return locale
	}
	return En
}

// FromAcceptLanguage picks Japanese only when it is the visitor's most preferred language.
func FromAcceptLanguage(header string) Locale {
	bestQ, bestTag := -1.0, ""
	for entry := range strings.SplitSeq(header, ",") {
		parts := strings.Split(entry, ";")
		tag := strings.TrimSpace(parts[0])
		if tag == "" {
			continue
		}
		q := 1.0
		for _, p := range parts[1:] {
			if v, ok := strings.CutPrefix(strings.TrimSpace(p), "q="); ok {
				if parsed, err := strconv.ParseFloat(strings.TrimSpace(v), 64); err == nil {
					q = parsed
				}
			}
		}
		if q > bestQ {
			bestQ, bestTag = q, tag
		}
	}
	primary, _, _ := strings.Cut(bestTag, "-")
	if bestQ > 0 && strings.EqualFold(primary, "ja") {
		return Ja
	}
	return En
}

func Translate(locale Locale, key string) string {
	if locale == Ja {
		if text, ok := japanese[key]; ok {
			return text
		}
	}
	return key
}

// Trans translates key and fills its :name placeholders from name/value pairs.
func Trans(locale Locale, key string, pairs ...any) string {
	text := Translate(locale, key)
	type replacement struct{ name, value string }
	var replacements []replacement
	for i := 0; i+1 < len(pairs); i += 2 {
		replacements = append(replacements, replacement{fmt.Sprint(pairs[i]), fmt.Sprint(pairs[i+1])})
	}
	// Longer names first, so :count never eats the start of :count_total...
	slices.SortFunc(replacements, func(a, b replacement) int { return len(b.name) - len(a.name) })
	for _, r := range replacements {
		text = strings.ReplaceAll(text, ":"+r.name, r.value)
	}
	return text
}
