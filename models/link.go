package models

import (
	"context"
	"crypto/rand"
	"errors"
	"math/big"
	"strings"
	"time"

	"go.laravel.com/model"
)

const (
	KindRedirect = "redirect"
	KindRoom     = "room"
)

// Link is a short code: either a redirect to a URL or the entrance to a room.
type Link struct {
	ID        int64     `json:"id"`
	Code      string    `json:"code"`
	URL       string    `json:"url"`
	Host      string    `json:"host"`
	Creator   string    `json:"-"`
	Clicks    int64     `json:"clicks" db:",default"`
	IsActive  bool      `json:"is_active" db:",default"`
	Kind      string    `json:"kind" db:",default"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

func (l Link) IsRoom() bool {
	return l.Kind == KindRoom
}

func FindLink(ctx context.Context, code string) (*Link, error) {
	return optional(model.Query[Link]().WhereEq("code", code).First(ctx))
}

const codeChars = "abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789"

var reservedCodes = []string{"shorten", "up", "favicon.ico", "robots.txt", "about", "terms", "privacy", "api", "admin"}

var ErrNoFreeCode = errors.New("no free short code")

// GenerateCode picks an unused random code, growing longer if short ones keep colliding.
func GenerateCode(ctx context.Context) (string, error) {
	for _, length := range []int{6, 6, 6, 7, 7, 8} {
		code := randomCode(length)
		if isReserved(code) {
			continue
		}
		existing, err := FindLink(ctx, code)
		if err != nil {
			return "", err
		}
		if existing == nil {
			return code, nil
		}
	}
	return "", ErrNoFreeCode
}

func randomCode(length int) string {
	var b strings.Builder
	for range length {
		n, _ := rand.Int(rand.Reader, big.NewInt(int64(len(codeChars))))
		b.WriteByte(codeChars[n.Int64()])
	}
	return b.String()
}

func isReserved(code string) bool {
	lower := strings.ToLower(code)
	for _, r := range reservedCodes {
		if r == lower {
			return true
		}
	}
	return false
}
