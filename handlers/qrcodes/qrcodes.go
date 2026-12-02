package qrcodes

import (
	"fmt"
	"net/http"
	"strings"

	"github.com/skip2/go-qrcode"
	"go.laravel.com/config"
	"go.laravel.com/web"

	"app/models"
)

const (
	minSize    = 320
	quietZone  = 4
	darkColor  = "#0b1020"
	lightColor = "#ffffff"
)

func Show(r *web.Request) *web.Response {
	link, err := models.FindLink(r, r.PathValue("code"))
	if err != nil {
		return web.Fail(err)
	}
	if link == nil || !link.IsActive {
		return web.Abort(http.StatusNotFound)
	}

	code, err := qrcode.New(strings.TrimRight(config.From(r).App.URL, "/")+"/"+link.Code, qrcode.Medium)
	if err != nil {
		return web.Fail(err)
	}
	code.DisableBorder = true

	return web.Text(SVG(code.Bitmap())).
		WithHeader("Content-Type", "image/svg+xml; charset=utf-8").
		WithHeader("Cache-Control", "public, max-age=86400")
}

// SVG draws modules as the Rust qrcode crate does: a light background and one path of dark squares,
// scaled to at least minSize pixels with a four-module quiet zone.
func SVG(modules [][]bool) string {
	count := len(modules)
	width := count + 2*quietZone
	unit := (minSize + width - 1) / width
	size := width * unit

	var b strings.Builder
	fmt.Fprintf(&b, `<?xml version="1.0" standalone="yes"?><svg xmlns="http://www.w3.org/2000/svg" version="1.1" width="%d" height="%d" viewBox="0 0 %d %d" shape-rendering="crispEdges">`, size, size, size, size)
	fmt.Fprintf(&b, `<path fill="%s" d="M0 0h%dv%dH0z"/><path fill="%s" d="`, lightColor, size, size, darkColor)
	for y, row := range modules {
		for x, dark := range row {
			if dark {
				left, top := (x+quietZone)*unit, (y+quietZone)*unit
				fmt.Fprintf(&b, "M%d %dh%dv%dH%dz", left, top, unit, unit, left)
			}
		}
	}
	b.WriteString(`"/></svg>`)
	return b.String()
}
