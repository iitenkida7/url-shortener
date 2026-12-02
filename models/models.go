package models

import (
	"errors"

	"go.laravel.com/db"
)

// optional turns "no such row" into a nil model, for lookups where missing is a normal answer.
func optional[T any](found T, err error) (*T, error) {
	if notFound := new(*db.NotFoundError); errors.As(err, notFound) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return &found, nil
}
