package application

import (
	"net/http"
	"os/exec"

	ordering "example.com/shop/src/ordering/domain"
)

// Service は、注文の金額（Money。関係の運ぶ値）と、注文そのもの（Order。運ぶ値に無い）を使う。
type Service struct{ c *http.Client }

func (s Service) Pay(m ordering.Money) error {
	var o ordering.Order
	_ = o
	return exec.Command("pay").Run()
}
