package acl

// AuthorizeRequest は、決済代行の authorize に渡す値。
type AuthorizeRequest struct {
	OrderID  string `json:"order_id"`
	Amount   int64  `json:"amount"`
	Memo     string `json:"memo,omitempty"`
	internal string `json:"-"`
}

// Status は、決済代行の状態の値。
type Status string
