package domain

import (
	"errors"
	"testing"
)

// AC-0001-18
func TestAC_0001_18_SettleAuthorizedAmount(t *testing.T) {
	s, err := Settle(Authorization{OrderID: "O-1", Amount: 990, Kind: OriginAuthorized})
	if err != nil {
		t.Fatal(err)
	}
	if s.Amount != 990 || s.Origin != OriginAuthorized {
		t.Errorf("精算 = %+v", s)
	}
}

// AC-0001-19
func TestAC_0001_19_SettleZeroAmount(t *testing.T) {
	s, err := Settle(Authorization{OrderID: "O-1", Amount: 0, Kind: OriginNotRequired})
	if err != nil {
		t.Fatal(err)
	}
	if s.Amount != 0 || s.Origin != OriginNotRequired {
		t.Errorf("精算 = %+v", s)
	}
}

// AC-0001-23
func TestAC_0001_23_RejectsOtherOrigin(t *testing.T) {
	for _, k := range []Origin{"", "failed", "requested"} {
		s, err := Settle(Authorization{OrderID: "O-1", Amount: 990, Kind: k})
		if !errors.Is(err, ErrNotAuthorized) || s != (Settlement{}) {
			t.Errorf("由来 %q: err = %v, 精算 = %+v", k, err, s)
		}
	}
}
