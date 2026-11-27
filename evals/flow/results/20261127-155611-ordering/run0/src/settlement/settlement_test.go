package settlement

import (
	"errors"
	"testing"
)

// AC-0001-18
func TestAC_0001_18_承認額をそのまま精算額にする(t *testing.T) {
	s := NewService()
	_, created, err := s.Receive("A", 12)
	if err != nil || !created {
		t.Fatalf("created=%v err=%v", created, err)
	}
	if st, ok := s.Get("A"); !ok || st.Amount != 12 {
		t.Errorf("精算 = %+v", st)
	}
}

// AC-0001-19
func TestAC_0001_19_同じ注文の精算は1件だけ(t *testing.T) {
	s := NewService()
	_, _, _ = s.Receive("A", 12)
	ev, created, err := s.Receive("A", 99)
	if err != nil || created || ev != (Settled{}) {
		t.Errorf("ev=%+v created=%v err=%v", ev, created, err)
	}
	// 重複の確認は検証より先：円未満の承認額でも、既存の精算を変えない
	if _, created, err := s.Receive("A", 11.5); err != nil || created {
		t.Errorf("created=%v err=%v", created, err)
	}
	if s.Count() != 1 {
		t.Errorf("精算の件数 = %d", s.Count())
	}
	if st, _ := s.Get("A"); st.Amount != 12 {
		t.Errorf("精算額 = %d, want 12", st.Amount)
	}
}

// AC-0001-20
func TestAC_0001_20_円未満の承認額は拒否する(t *testing.T) {
	s := NewService()
	_, _, err := s.Receive("A", 11.5)
	if !errors.Is(err, ErrDomain) {
		t.Errorf("err = %v", err)
	}
	if s.Count() != 0 {
		t.Errorf("精算が作られた")
	}
}
