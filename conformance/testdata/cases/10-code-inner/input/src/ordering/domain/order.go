package domain

import (
	"database/sql"

	"example.com/shop/src/ordering/infrastructure"
	"example.com/shop/src/payment/domain"
)

// import "example.com/shop/src/payment/application" はコメントなので依存にならない
type Order struct {
	db  *sql.DB
	rep infrastructure.Repo
	p   domain.Payment
}
