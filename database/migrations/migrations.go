package migrations

import "go.laravel.com/db"

var All = []db.Migration{
	{Name: "2026_12_01_000000_create_links_table", Run: createLinksTable},
	{Name: "2026_12_01_000001_create_clicks_table", Run: createClicksTable},
	{Name: "2026_12_02_010000_create_rooms_tables", Run: createRoomsTables},
	{Name: "2026_12_02_020000_create_framework_tables", Run: createFrameworkTables},
}
