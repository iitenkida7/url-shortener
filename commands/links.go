package commands

import (
	"context"
	"flag"
	"fmt"
	"strconv"
	"strings"

	laravel "go.laravel.com"
	"go.laravel.com/console"
	"go.laravel.com/db"
	"go.laravel.com/model"

	"app/models"
)

// BlockLinks disables a link, every link from the same creator, or every link to a host.
type BlockLinks struct {
	creator bool
	host    bool
}

func (*BlockLinks) Name() string { return "links:block" }
func (*BlockLinks) Description() string {
	return "Disable a link (or every link by its creator, or to a host)"
}

func (b *BlockLinks) Flags(flags *flag.FlagSet) {
	flags.BoolVar(&b.creator, "creator", false, "Disable every link made by the same creator")
	flags.BoolVar(&b.host, "host", false, "Treat the target as a host and disable every link to it")
}

func (*BlockLinks) Arguments() []laravel.Argument {
	return []laravel.Argument{{Name: "TARGET", Description: "A short code, or a host with --host", Required: true}}
}

func (b *BlockLinks) Run(ctx context.Context, c *console.Console) error {
	target := c.Args[0]
	query := model.Query[models.Link]()
	switch {
	case b.host:
		query = query.WhereEq("host", strings.ToLower(strings.TrimSpace(target)))
	default:
		link, err := models.FindLink(ctx, target)
		if err != nil {
			return err
		}
		if link == nil {
			return fmt.Errorf("`%s` was not found", target)
		}
		if b.creator {
			query = query.WhereEq("creator", link.Creator)
		} else {
			query = query.WhereEq("id", link.ID)
		}
	}

	disabled, err := query.WhereEq("is_active", true).Update(ctx, db.Values{"is_active": false})
	if err != nil {
		return err
	}
	c.Successf("Disabled %d link(s).", disabled)
	return nil
}

// UnblockLink re-enables one link.
type UnblockLink struct{}

func (*UnblockLink) Name() string        { return "links:unblock" }
func (*UnblockLink) Description() string { return "Re-enable a disabled link" }

func (*UnblockLink) Arguments() []laravel.Argument {
	return []laravel.Argument{{Name: "CODE", Description: "The short code", Required: true}}
}

func (*UnblockLink) Run(ctx context.Context, c *console.Console) error {
	code := c.Args[0]
	link, err := models.FindLink(ctx, code)
	if err != nil {
		return err
	}
	if link == nil {
		return fmt.Errorf("`%s` was not found", code)
	}
	if err := model.Update(ctx, link, db.Values{"is_active": true}); err != nil {
		return err
	}
	c.Successf("Re-enabled /%s.", code)
	return nil
}

// RecentLinks lists the newest links for a quick abuse check.
type RecentLinks struct {
	limit int
}

func (*RecentLinks) Name() string        { return "links:recent" }
func (*RecentLinks) Description() string { return "List the most recently created links" }

func (r *RecentLinks) Flags(flags *flag.FlagSet) {
	flags.IntVar(&r.limit, "limit", 30, "How many links to list")
}

func (r *RecentLinks) Run(ctx context.Context, c *console.Console) error {
	links, err := model.Query[models.Link]().Latest("id").Limit(r.limit).Get(ctx)
	if err != nil {
		return err
	}
	rows := make([][]string, 0, len(links))
	for _, link := range links {
		status := "active"
		if !link.IsActive {
			status = "disabled"
		}
		rows = append(rows, []string{
			link.Code, status, strconv.FormatInt(link.Clicks, 10), truncate(link.Creator, 8),
			link.CreatedAt.Format("2006-01-02 15:04"), truncate(link.URL, 80),
		})
	}
	c.Table([]string{"code", "status", "clicks", "creator", "created at", "URL"}, rows)
	return nil
}

func truncate(text string, n int) string {
	runes := []rune(text)
	if len(runes) <= n {
		return text
	}
	return string(runes[:n])
}
