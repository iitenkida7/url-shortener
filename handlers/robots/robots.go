package robots

import "go.laravel.com/web"

// Show allows crawling: social preview bots honor robots.txt, and blocking them would hide the destination's card.
// The analytics pages keep themselves out of search results with noindex...
func Show(r *web.Request) *web.Response {
	return web.Text("User-agent: *\nAllow: /\n")
}
