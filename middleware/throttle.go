package middleware

import (
	"go.laravel.com/middleware"
	"go.laravel.com/web"

	"app/services"
)

// Throttle limits each IP to REQUESTS_PER_MINUTE times Factor. Redirects get a wider allowance than pages,
// because social preview bots arrive in bursts from a handful of addresses...
type Throttle struct {
	Bucket string
	Factor int
}

func (t Throttle) Handle(r *web.Request, next web.Next) *web.Response {
	perMinute := services.From(r).Shortener.RequestsPerMinute * max(t.Factor, 1)
	return middleware.ThrottlePerMinute(perMinute).WithBucket(t.Bucket).Handle(r, next)
}

// ThrottleCreates is the last line of defense against bots creating links; the form explains the friendlier limits itself.
type ThrottleCreates struct{}

func (ThrottleCreates) Handle(r *web.Request, next web.Next) *web.Response {
	perMinute := max(services.From(r).Shortener.CreatePerMinute, 1) * 4
	return middleware.ThrottlePerMinute(perMinute).WithBucket("shorten").Handle(r, next)
}
