// Package sitecards serves the site's share image, /og.png.
package sitecards

import (
	"go.laravel.com/web"

	"app/support/og"
)

func Show(r *web.Request) *web.Response {
	return og.Image(r, og.Card{
		Eyebrow:  "FIRST COME, FIRST SERVED",
		Title:    "やりたいこと、URLにして送ろう。",
		Subtitle: "手紙・クイズ・相性診断・お祝い・ボイス…",
		Footer:   og.DisplayHost(r) + "/好きな言葉",
		Colors:   og.Theme("site"),
	}, 86_400)
}
