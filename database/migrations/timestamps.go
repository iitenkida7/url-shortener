package migrations

import (
	"context"
	"fmt"

	"go.laravel.com/db"
)

// normalizeTimestamps rewrites times the Rust app stored as RFC 3339 text ("2026-12-01T22:55:18.25+00:00")
// into the UTC "2026-12-01 22:55:18.250" form Go writes. SQLite compares times as text, so mixed forms
// would sort apart within the same day...
func normalizeTimestamps(ctx context.Context) error {
	columns := map[string][]string{
		"links":        {"created_at", "updated_at"},
		"clicks":       {"created_at", "updated_at"},
		"rooms":        {"claimed_at", "opens_at", "opened_at", "locked_at", "closed_at", "created_at", "updated_at"},
		"room_entries": {"created_at", "updated_at"},
		"room_opens":   {"created_at", "updated_at"},
		"reports":      {"created_at", "updated_at"},
	}
	for table, names := range columns {
		for _, column := range names {
			statement := fmt.Sprintf(
				`UPDATE %[1]s SET %[2]s = strftime('%%Y-%%m-%%d %%H:%%M:%%f', %[2]s) WHERE %[2]s LIKE '%%T%%'`,
				table, column,
			)
			if _, err := db.Exec(ctx, statement); err != nil {
				return err
			}
		}
	}
	return nil
}
