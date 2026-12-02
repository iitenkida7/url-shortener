package migrations

import (
	"context"

	"go.laravel.com/schema"
)

// Plugin settings live in rooms.data (JSON) and every visitor write lands in room_entries,
// so adding a plugin never changes the schema...
func createRoomsTables(ctx context.Context) error {
	err := schema.Create(ctx, "rooms", func(table *schema.Blueprint) {
		table.ID()
		table.ForeignID("link_id").Constrained().CascadeOnDelete()
		table.String("plugin").Length(24).Default("empty")
		table.String("owner").Length(64)
		table.Timestamp("claimed_at")
		table.Text("data").Nullable()
		table.String("stickers").Length(64).Nullable()
		table.Timestamp("opens_at").Nullable()
		table.Integer("open_limit").Nullable()
		table.String("secret").Length(64).Nullable()
		table.String("hint").Length(140).Nullable()
		table.Timestamp("locked_at").Nullable()
		table.Timestamp("closed_at").Nullable()
		table.Timestamps()
		table.Unique("link_id")
		table.Index("plugin", "claimed_at")
	})
	if err != nil {
		return err
	}

	err = schema.Create(ctx, "room_entries", func(table *schema.Blueprint) {
		table.ID()
		table.ForeignID("room_id").Constrained().CascadeOnDelete()
		table.String("author").Length(64)
		table.String("name").Length(40).Nullable()
		table.Text("body").Nullable()
		table.Integer("value").Nullable()
		table.String("sticker").Length(16).Nullable()
		table.Timestamps()
		table.Index("room_id", "author")
		table.Index("room_id", "value")
	})
	if err != nil {
		return err
	}

	err = schema.Create(ctx, "room_opens", func(table *schema.Blueprint) {
		table.ID()
		table.ForeignID("room_id").Constrained().CascadeOnDelete()
		table.String("visitor").Length(64)
		table.Timestamps()
		table.Unique("room_id", "visitor")
	})
	if err != nil {
		return err
	}

	return schema.Create(ctx, "reports", func(table *schema.Blueprint) {
		table.ID()
		table.ForeignID("link_id").Constrained().CascadeOnDelete()
		table.String("reporter").Length(64)
		table.Timestamps()
		table.Unique("link_id", "reporter")
	})
}
