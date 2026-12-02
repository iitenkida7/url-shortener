package routes

import (
	"go.laravel.com/config"
	"go.laravel.com/routing"

	"app/handlers/availability"
	"app/handlers/closures"
	"app/handlers/entries"
	"app/handlers/home"
	"app/handlers/links"
	"app/handlers/newrooms"
	"app/handlers/opens"
	"app/handlers/qrcodes"
	"app/handlers/reports"
	"app/handlers/robots"
	"app/handlers/roomcards"
	"app/handlers/roomfinder"
	"app/handlers/rooms"
	"app/handlers/sitecards"
	"app/handlers/unlocks"
	"app/middleware"
)

func Web(route *routing.Router, cfg *config.Config) {
	route.Middleware(middleware.Throttle{Bucket: "pages"}).Group(func(route *routing.Router) {
		route.Get("/", home.Show)
		route.Post("/shorten", links.Store).Middleware(middleware.ThrottleCreates{})
		route.Get("/robots.txt", robots.Show)
		route.Get("/og.png", sitecards.Show)
		route.Get("/{code}/og.png", roomcards.Show)
		route.Get("/{code}/qr.svg", qrcodes.Show)
		route.Get("/go", roomfinder.Show)
		route.Get("/check", availability.Show).Middleware(middleware.Throttle{Bucket: "check", Factor: 3})
		route.Get("/new/{plugin}", newrooms.Create)
		route.Post("/new/{plugin}", newrooms.Store)
		route.Post("/{code}", rooms.Store)
		route.Post("/{code}/entry", entries.Store)
		route.Post("/{code}/open", opens.Store)
		route.Post("/{code}/unlock", unlocks.Store)
		route.Post("/{code}/close", closures.Store)
		route.Post("/{code}/report", reports.Store)
	})

	// A short link, its analytics (/{code}+), or a room...
	route.Get("/{code}", links.Show).Middleware(middleware.Throttle{Bucket: "redirect", Factor: 10})
}
