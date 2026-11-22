package attest

import "testing"

func TestResults(t *testing.T) {
	out := []byte(`{"Action":"run","Test":"TestA"}
{"Action":"pass","Test":"TestA"}
{"Action":"fail","Test":"TestB/sub"}
{"Action":"fail","Test":"TestB"}
{"Action":"skip","Test":"TestC"}
`)
	tests := GoTestJSON(out)
	got := Results([]string{"AC-0001-01", "AC-0001-02", "AC-0001-03", "AC-0001-04"},
		[]TestRef{{"AC-0001-01", "TestA"}, {"AC-0001-02", "TestA"}, {"AC-0001-02", "TestB"}, {"AC-0001-03", "TestC"}}, tests)
	want := map[string]string{"AC-0001-01": "pass", "AC-0001-02": "fail", "AC-0001-03": "not_run", "AC-0001-04": "not_run"}
	for k, v := range want {
		if got[k] != v {
			t.Errorf("%s = %s, want %s", k, got[k], v)
		}
	}
}
