// Package og draws the 1200×630 PNG shown when a page is shared. X and LINE don't show SVG cards, so it's a PNG,
// drawn on every request and never saved. Japanese uses the rounded gothic in resources/fonts (fetched when the
// Docker image is built); without it, the Go fonts stand in.
package og

import (
	"bytes"
	"context"
	"image/color"
	"math"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"unicode"

	"github.com/fogleman/gg"
	"go.laravel.com/config"
	"go.laravel.com/web"
	"golang.org/x/image/font"
	"golang.org/x/image/font/gofont/gobold"
	"golang.org/x/image/font/opentype"
)

const (
	Width  = 1200
	Height = 630

	fontFile = "resources/fonts/ZenMaruGothic-Black.ttf"
	ink      = "#3a1d48"
)

// Card is what a card shows. Colors is the background gradient.
type Card struct {
	Eyebrow  string
	Title    string
	Subtitle string
	Footer   string
	Colors   [2]string
}

// Theme is the background gradient for a plugin.
func Theme(plugin string) [2]string {
	switch plugin {
	case "letter", "affinity":
		return [2]string{"#ff4f9a", "#ffa6cb"}
	case "voice", "musicbox":
		return [2]string{"#a98bff", "#ff8fc4"}
	case "quiz", "poll":
		return [2]string{"#ff4f9a", "#a98bff"}
	case "guestbook", "cracker":
		return [2]string{"#ff8a5c", "#ff4f9a"}
	case "amida", "lottery", "omikuji":
		return [2]string{"#e8414f", "#ff9f5c"}
	case "countdown":
		return [2]string{"#3fcfb4", "#a98bff"}
	case "empty":
		return [2]string{"#a98bff", "#3fcfb4"}
	}
	return [2]string{"#ff4f9a", "#a98bff"}
}

// PNG draws the card.
func PNG(ctx context.Context, card Card) ([]byte, error) {
	typeface, err := loadFont(filepath.Join(config.From(ctx).App.BasePath, fontFile))
	if err != nil {
		return nil, err
	}
	faces := map[float64]font.Face{}
	face := func(size float64) font.Face {
		if faces[size] == nil {
			faces[size], _ = opentype.NewFace(typeface, &opentype.FaceOptions{Size: size, DPI: 72, Hinting: font.HintingNone})
		}
		return faces[size]
	}

	card.Eyebrow, card.Title, card.Subtitle = Plain(card.Eyebrow), Plain(card.Title), Plain(card.Subtitle)
	titleSize := 64
	switch {
	case TextWidth(card.Title) <= 16:
		titleSize = 96
	case TextWidth(card.Title) <= 24:
		titleSize = 78
	}
	lines := Wrap(card.Title, max(1900/titleSize, 10))
	firstY := 268
	if len(lines) == 1 {
		firstY = 318
	}
	eyebrowWidth := 40 + TextWidth(card.Eyebrow)*15
	footerWidth := min(60+min(TextWidth(card.Footer), 40)*16, 980)
	subtitleY := min(firstY+len(lines)*(titleSize+14)+22, 440)

	dc := gg.NewContext(Width, Height)
	dc.SetFillStyle(gradient{0, 0, Width, Height, hex(card.Colors[0]), hex(card.Colors[1]), 0, 0, 0})
	dc.DrawRectangle(0, 0, Width, Height)
	dc.Fill()

	fill(dc, "#ffffff", .14, func() { dc.DrawCircle(1120, 70, 170) })
	fill(dc, "#ffffff", .12, func() { dc.DrawCircle(60, 600, 140) })
	sparkle(dc, 1030, 200, 26, .95)
	sparkle(dc, 1080, 262, 14, .8)
	sparkle(dc, 150, 40, 16, .85)
	sparkle(dc, 980, 600, 18, .8)

	fill(dc, "#fff8fc", 1, func() { dc.DrawRoundedRectangle(60, 60, 1080, 510, 48) })
	dc.SetColor(withAlpha(hex("#ffffff"), .7))
	dc.SetLineWidth(6)
	dc.DrawRoundedRectangle(60, 60, 1080, 510, 48)
	dc.Stroke()

	drawLogo(dc, face(38))

	fill(dc, "#ffe0ee", 1, func() {
		dc.DrawRoundedRectangle(float64(1090-eyebrowWidth), 114, float64(eyebrowWidth), 50, 25)
	})
	text(dc, face(26), "#ff4f9a", card.Eyebrow, float64(1090-eyebrowWidth/2), 148, .5)

	for i, line := range lines {
		text(dc, face(float64(titleSize)), ink, line, 110, float64(firstY+i*(titleSize+14)), 0)
	}
	text(dc, face(36), "#6a4c78", truncate(card.Subtitle, 40), 110, float64(subtitleY), 0)

	dc.SetFillStyle(logoGradient(110, 482, float64(footerWidth), 52, 0))
	dc.DrawRoundedRectangle(110, 482, float64(footerWidth), 52, 26)
	dc.Fill()
	text(dc, face(27), "#ffffff", truncate(card.Footer, 40), float64(110+footerWidth/2), 517, .5)

	var out bytes.Buffer
	if err := dc.EncodePNG(&out); err != nil {
		return nil, err
	}
	return out.Bytes(), nil
}

func drawLogo(dc *gg.Context, face font.Face) {
	const x, y = 110, 112
	angle := gg.Radians(-6)
	dc.Push()
	dc.RotateAbout(angle, x+27, y+27)
	dc.SetFillStyle(logoGradient(x, y, 54, 54, angle))
	dc.DrawRoundedRectangle(x, y, 54, 54, 18)
	dc.Fill()
	dc.Pop()

	dc.Push()
	dc.Translate(x, y)
	dc.SetColor(color.White)
	dc.SetLineWidth(5)
	dc.SetLineCapRound()
	dc.MoveTo(21, 33)
	arc(dc, 21, 33, 7, 21, 23)
	dc.LineTo(26, 18)
	arc(dc, 26, 18, 7, 36, 28)
	dc.LineTo(33.6, 30.4)
	dc.MoveTo(33, 21)
	arc(dc, 33, 21, 7, 33, 31)
	dc.LineTo(28, 36)
	arc(dc, 28, 36, 7, 18, 26)
	dc.LineTo(20.4, 23.6)
	dc.Stroke()
	dc.Pop()

	text(dc, face, ink, "clk.jp", x+74, y+40, 0)
}

// arc continues the path along a clockwise circular arc (SVG's sweep flag 1, small arc) to (x2, y2)...
func arc(dc *gg.Context, x1, y1, r, x2, y2 float64) {
	mx, my := (x1+x2)/2, (y1+y2)/2
	dx, dy := x2-x1, y2-y1
	chord := math.Hypot(dx, dy)
	h := math.Sqrt(math.Max(r*r-chord*chord/4, 0))
	cx, cy := mx-dy/chord*h, my+dx/chord*h
	start := math.Atan2(y1-cy, x1-cx)
	end := math.Atan2(y2-cy, x2-cx)
	for end < start {
		end += 2 * math.Pi
	}
	dc.DrawArc(cx, cy, r, start, end)
}

func sparkle(dc *gg.Context, x, y, r, opacity float64) {
	fill(dc, "#ffffff", opacity, func() {
		dc.MoveTo(x, y-r)
		dc.QuadraticTo(x, y, x+r, y)
		dc.QuadraticTo(x, y, x, y+r)
		dc.QuadraticTo(x, y, x-r, y)
		dc.QuadraticTo(x, y, x, y-r)
		dc.ClosePath()
	})
}

func fill(dc *gg.Context, hexColor string, opacity float64, shape func()) {
	dc.SetColor(withAlpha(hex(hexColor), opacity))
	shape()
	dc.Fill()
}

func text(dc *gg.Context, face font.Face, hexColor, s string, x, y, anchor float64) {
	dc.SetFontFace(face)
	dc.SetColor(hex(hexColor))
	dc.DrawStringAnchored(s, x, y, anchor, 0)
}

// gradient runs diagonally across a box, as an SVG gradient from (0,0) to (1,1) in objectBoundingBox units does.
// angle and (cx, cy) undo a rotation the box was drawn with.
type gradient struct {
	x, y, w, h float64
	from, to   color.NRGBA
	angle      float64
	cx, cy     float64
}

func logoGradient(x, y, w, h, angle float64) gradient {
	return gradient{x, y, w, h, hex("#ff5fa2"), hex("#a78bfa"), angle, x + w/2, y + h/2}
}

func (g gradient) ColorAt(px, py int) color.Color {
	x, y := float64(px)+.5, float64(py)+.5
	if g.angle != 0 {
		sin, cos := math.Sincos(-g.angle)
		dx, dy := x-g.cx, y-g.cy
		x, y = g.cx+dx*cos-dy*sin, g.cy+dx*sin+dy*cos
	}
	t := math.Min(math.Max(((x-g.x)/g.w+(y-g.y)/g.h)/2, 0), 1)
	mix := func(a, b uint8) uint8 { return uint8(math.Round(float64(a) + (float64(b)-float64(a))*t)) }
	return color.NRGBA{mix(g.from.R, g.to.R), mix(g.from.G, g.to.G), mix(g.from.B, g.to.B), 255}
}

func hex(code string) color.NRGBA {
	var c color.NRGBA
	c.A = 255
	for i, target := range []*uint8{&c.R, &c.G, &c.B} {
		var v uint8
		for _, digit := range code[1+2*i : 3+2*i] {
			v = v*16 + uint8(strings.IndexRune("0123456789abcdef", unicode.ToLower(digit)))
		}
		*target = v
	}
	return c
}

func withAlpha(c color.NRGBA, opacity float64) color.NRGBA {
	c.A = uint8(math.Round(opacity * 255))
	return c
}

var fonts sync.Map

func loadFont(path string) (*opentype.Font, error) {
	if cached, ok := fonts.Load(path); ok {
		return cached.(*opentype.Font), nil
	}
	data, err := os.ReadFile(path)
	if err != nil {
		data = gobold.TTF
	}
	parsed, err := opentype.Parse(data)
	if err != nil {
		return nil, err
	}
	fonts.Store(path, parsed)
	return parsed, nil
}

func truncate(text string, limit int) string {
	runes := []rune(text)
	return string(runes[:min(len(runes), limit)])
}

// TextWidth counts full-width characters as 2 and ASCII as 1.
func TextWidth(text string) int {
	width := 0
	for _, c := range text {
		if c < 0x80 {
			width++
		} else {
			width += 2
		}
	}
	return width
}

// Wrap breaks a title into at most two lines. Two lines break after punctuation or a space where they come out
// about even (so a lone 。 never starts a line), and anything still too long ends in ….
func Wrap(text string, limit int) []string {
	if TextWidth(text) <= limit {
		return []string{text}
	}
	chars := []rune(text)
	total := TextWidth(text)
	best, bestCost := -1, 0
	for i := 1; i < len(chars); i++ {
		head, tail := string(chars[:i]), string(chars[i:])
		if TextWidth(head) > limit || TextWidth(tail) > limit {
			continue
		}
		if strings.ContainsRune("、。，．！？!?）」』】ー…・", chars[i]) {
			continue
		}
		cost := 2*TextWidth(head) - total
		if cost < 0 {
			cost = -cost
		}
		if strings.ContainsRune(" 、。，．！？!?,.・", chars[i-1]) {
			cost -= 12
		} else if strings.ContainsRune("のはをにがでともへ", chars[i-1]) && !strings.ContainsRune("ゃゅょっャュョッー", chars[i]) {
			// Right after a particle is where Japanese phrases end...
			cost -= 9
		}
		if best < 0 || cost < bestCost {
			best, bestCost = i, cost
		}
	}
	if best >= 0 {
		return []string{
			strings.TrimRightFunc(string(chars[:best]), unicode.IsSpace),
			strings.TrimLeftFunc(string(chars[best:]), unicode.IsSpace),
		}
	}

	lines := [][]rune{nil, nil}
	line := 0
	for _, c := range chars {
		if TextWidth(string(lines[line]))+TextWidth(string(c)) > limit {
			if line == 1 {
				if len(lines[1]) > 0 {
					lines[1] = lines[1][:len(lines[1])-1]
				}
				lines[1] = append(lines[1], '…')
				break
			}
			line = 1
		}
		lines[line] = append(lines[line], c)
	}
	return []string{string(lines[0]), string(lines[1])}
}

// Plain drops emoji and dingbats, which the font lacks, and squeezes the spaces they leave.
func Plain(text string) string {
	kept := strings.Map(func(c rune) rune {
		if c >= 0x1F000 || (c >= 0x2600 && c <= 0x27BF) || (c >= 0x2B00 && c <= 0x2BFF) || c == 0xFE0F || c == 0x200D {
			return -1
		}
		return c
	}, text)
	return strings.Join(strings.Fields(kept), " ")
}

// Image responds with a card as a PNG, cached for maxAge seconds.
func Image(r *web.Request, card Card, maxAge int) *web.Response {
	png, err := PNG(r, card)
	if err != nil {
		return web.Fail(err)
	}
	return web.Text(string(png)).
		WithHeader("Content-Type", "image/png").
		WithHeader("Cache-Control", "public, max-age="+strconv.Itoa(maxAge))
}

// DisplayHost is the site's name on cards, such as clk.jp.
func DisplayHost(ctx context.Context) string {
	appURL := strings.TrimRight(config.From(ctx).App.URL, "/")
	if parsed, err := url.Parse(appURL); err == nil && parsed.Hostname() != "" {
		return strings.ToLower(parsed.Hostname())
	}
	return appURL
}
