package telescope

import "testing"

func TestMatch(t *testing.T) {
	cases := []struct {
		pat, p string
		want   bool
	}{
		{"src/**", "src/a/b.go", true},
		{"src/**", "src", true},
		{"src/**", "test/a.go", false},
		{"src/ordering/domain/**", "src/ordering/domain/order.go", true},
		{"src/ordering/domain/**", "src/ordering/domainx/order.go", false},
		{"src/**/domain/*.go", "src/ordering/domain/order.go", true},
		{"src/**/domain/*.go", "src/domain/order.go", true},
		{"src/cobol/STL*.cbl", "src/cobol/STL001.cbl", true},
		{"src/cobol/STL*.cbl", "src/cobol/sub/STL001.cbl", false},
	}
	for _, c := range cases {
		if got := Match(c.pat, c.p); got != c.want {
			t.Errorf("Match(%q, %q) = %v, want %v", c.pat, c.p, got, c.want)
		}
	}
}
