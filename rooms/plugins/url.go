package plugins

import (
	"app/rooms"
	"app/support/abuse"
)

// URL is a short link with the word of your choice. Without opening rules it redirects right away, so social
// previews show the destination's card.
type URL struct{ rooms.Base }

func (URL) ID() string      { return "url" }
func (URL) Icon() string    { return "🔗" }
func (URL) Name() string    { return "Link" }
func (URL) Tagline() string { return "A short link with the name you chose." }
func (URL) Action() string  { return "Make a short link" }

func (URL) Place(in rooms.Input, ctx rooms.Ctx) (rooms.Placed, error) {
	destination, host, err := abuse.CheckURL(ctx.Context, in.Text("url"))
	if err != nil {
		return rooms.Placed{}, rooms.Problem(err.Error())
	}
	return rooms.Placed{Data: map[string]any{}, RedirectURL: destination, RedirectHost: host}, nil
}
