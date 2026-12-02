// Package analytics records visits and builds the public analytics page (/{code}+).
package analytics

import (
	"go.laravel.com/web"

	"app/models"
)

// RecordClick logs a visit to a link or room and counts it when it comes from a person.
// TODO(port): implement from the Rust record_click (bots, repeat-click window, referrer, device, language, country).
func RecordClick(r *web.Request, link *models.Link) error {
	return nil
}
