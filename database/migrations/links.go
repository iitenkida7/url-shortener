package migrations

import (
	"context"

	"go.laravel.com/schema"
)

func createLinksTable(ctx context.Context) error {
	return schema.Create(ctx, "links", func(table *schema.Blueprint) {
		table.ID()
		table.String("code").Length(32).Unique()
		table.Text("url")
		table.String("host").Length(255)
		table.String("creator").Length(64)
		table.Integer("clicks").Default(0)
		table.Boolean("is_active").Default(true)
		// redirect: a short link to a URL. room: clk.jp/any-word.
		table.String("kind").Length(16).Default("redirect")
		table.Timestamps()
		table.Index("creator", "created_at")
		table.Index("host")
	})
}

func createClicksTable(ctx context.Context) error {
	return schema.Create(ctx, "clicks", func(table *schema.Blueprint) {
		table.ID()
		table.ForeignID("link_id").Constrained().CascadeOnDelete()
		table.String("visitor").Length(64)
		table.String("referrer").Length(255).Nullable()
		table.String("browser").Length(32)
		table.String("os").Length(32)
		table.String("device").Length(16)
		table.String("language").Length(16).Nullable()
		table.String("country").Length(8).Nullable()
		table.Boolean("is_bot").Default(false)
		table.Timestamps()
		table.Index("link_id", "created_at")
	})
}
