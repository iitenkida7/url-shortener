package migrations

import "go.laravel.com/db"

// The names match the migrations the Rust version ran, so an existing database picks up where it left off.
var All = []db.Migration{
	{Name: "2026_12_01_000000_create_links_table", Run: createLinksTable},
	{Name: "2026_12_01_000001_create_clicks_table", Run: createClicksTable},
	{Name: "2026_12_02_000000_normalize_click_labels", Run: normalizeClickLabels},
	{Name: "2026_12_02_010000_create_rooms_tables", Run: createRoomsTables},
	{Name: "2026_12_03_000000_add_open_limits", Run: addOpenLimits},
	{Name: "2026_12_04_000000_create_framework_tables", Run: createFrameworkTables},
	{Name: "2026_12_04_010000_normalize_timestamps", Run: normalizeTimestamps},
}
