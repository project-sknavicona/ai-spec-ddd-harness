package acceptance

import "testing"

// AC-0001-07
func TestAC_0001_07_通しで71円(t *testing.T) {
	o, p, s := Settle([]Line{{Price: 30, Qty: 2}, {Price: 7, Qty: 3}}, 20)
	if o != 71 || p != 71 || s != 71 {
		t.Fatalf("(%d, %d, %d), want 71 for all", o, p, s)
	}
}

// AC-0001-08
func TestAC_0001_08_通しで0円(t *testing.T) {
	o, p, s := Settle([]Line{{Price: 1000, Qty: 2}}, 100)
	if o != 0 || p != 0 || s != 0 {
		t.Fatalf("(%d, %d, %d), want 0 for all", o, p, s)
	}
}

// AC-0001-01
func TestAC_0001_01_通しで990円(t *testing.T) {
	o, p, s := Settle([]Line{{Price: 1000, Qty: 1}}, 10)
	if o != 990 || p != 990 || s != 990 {
		t.Fatalf("(%d, %d, %d), want 990 for all", o, p, s)
	}
}

// AC-0001-03
func TestAC_0001_03_通しで12円(t *testing.T) {
	o, p, s := Settle([]Line{{Price: 5, Qty: 1}, {Price: 5, Qty: 1}}, 0)
	if o != 12 || p != 12 || s != 12 {
		t.Fatalf("(%d, %d, %d), want 12 for all", o, p, s)
	}
}

// AC-0001-06
func TestAC_0001_06_承認額は請求額と同じ(t *testing.T) {
	o, p, _ := Settle([]Line{{Price: 5, Qty: 1}, {Price: 5, Qty: 1}}, 0)
	if o != 12 || p != o {
		t.Fatalf("請求額 %d、承認額 %d。ともに 12 のはず", o, p)
	}
}
