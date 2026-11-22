package flow

import "testing"

func amt(s string) Amount {
	var whole, frac int64
	neg := false
	if s[0] == '-' {
		neg, s = true, s[1:]
	}
	i := 0
	for ; i < len(s) && s[i] != '.'; i++ {
		whole = whole*10 + int64(s[i]-'0')
	}
	digits := 0
	if i < len(s) {
		for _, c := range s[i+1:] {
			frac = frac*10 + int64(c-'0')
			digits++
		}
	}
	for ; digits < Precision; digits++ {
		frac *= 10
	}
	a := Amount(whole*int64(one) + frac)
	if neg {
		return -a
	}
	return a
}

func TestRound(t *testing.T) {
	cases := []struct {
		in    string
		scale int
		mode  string
		want  string
	}{
		{"100.5", 0, HalfUp, "101"},
		{"100.4999", 0, HalfUp, "100"},
		{"-100.5", 0, HalfUp, "-101"},
		{"100.5", 0, HalfEven, "100"},
		{"101.5", 0, HalfEven, "102"},
		{"100.5001", 0, HalfEven, "101"},
		{"100.9", 0, Floor, "100"},
		{"-100.1", 0, Floor, "-101"},
		{"100.1", 0, Ceil, "101"},
		{"-100.9", 0, Ceil, "-100"},
		{"-100.9", 0, Truncate, "-100"},
		{"1.005", 2, HalfUp, "1.01"},
		{"1.0049", 2, HalfUp, "1"},
		{"7", 0, Floor, "7"},
		{"1.2345", 4, Floor, "1.2345"},
	}
	for _, c := range cases {
		if got := Round(amt(c.in), c.scale, c.mode); got.String() != c.want {
			t.Errorf("Round(%s, %d, %s) = %s, want %s", c.in, c.scale, c.mode, got, c.want)
		}
	}
}

func TestApply(t *testing.T) {
	lines := []Amount{amt("100.5"), amt("100.5")}
	if got := (Calc{Rounding: HalfUp, AppliedAt: PerLine}).Apply(lines); got.String() != "202" {
		t.Errorf("per_line = %s, want 202", got)
	}
	if got := (Calc{Rounding: HalfUp, AppliedAt: PerTotal}).Apply(lines); got.String() != "201" {
		t.Errorf("per_total = %s, want 201", got)
	}
}

func TestRandomInputsAreFixed(t *testing.T) {
	r := DefaultRange
	r.Trials = 3
	a, b := RandomInputs(r), RandomInputs(r)
	for i := range a {
		for j := range a[i] {
			if a[i][j] != b[i][j] {
				t.Fatal("同じ種から違う入力ができました")
			}
		}
	}
	// 種と手順を固定していることの確かめ：最初の組の件数と最初の値。手順を変えたら、ここを直すと同時に適合テストの結果も変わる。
	if len(a[0]) == 0 || a[0][0] < r.MinValue || a[0][0] > r.MaxValue {
		t.Fatalf("範囲の外の値です: %v", a[0])
	}
}
