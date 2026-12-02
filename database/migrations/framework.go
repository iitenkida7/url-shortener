package migrations

import (
	"context"

	"go.laravel.com/cache"
	"go.laravel.com/session"
)

func createFrameworkTables(ctx context.Context) error {
	if err := session.CreateTable(ctx); err != nil {
		return err
	}
	return cache.CreateTables(ctx)
}
