package middleware

import (
	"net/url"

	"go.laravel.com/web"

	"app/lang"
)

// Localize picks English or Japanese for the request. Social crawlers rarely send Accept-Language,
// so a path containing Japanese renders in Japanese (clk.jp/ゆいの誕プレ shares as a Japanese card)...
type Localize struct{}

func (Localize) Handle(r *web.Request, next web.Next) *web.Response {
	locale := lang.En
	if header := r.Header.Get("Accept-Language"); header != "" {
		locale = lang.FromAcceptLanguage(header)
	} else if path, err := url.PathUnescape(r.URL.EscapedPath()); err == nil && hasJapanese(path) {
		locale = lang.Ja
	}

	res := next(r.WithContext(lang.WithLocale(r.Context(), locale)))
	res.Header.Add("Vary", "Accept-Language")
	return res.WithHeader("Content-Language", string(locale))
}

func hasJapanese(text string) bool {
	for _, c := range text {
		if (c >= 0x3040 && c <= 0x30ff) || (c >= 0x3400 && c <= 0x9fff) {
			return true
		}
	}
	return false
}
