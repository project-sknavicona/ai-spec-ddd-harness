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
		[]TestRef{{AC: "AC-0001-01", Test: "TestA"}, {AC: "AC-0001-02", Test: "TestA"}, {AC: "AC-0001-02", Test: "TestB"}, {AC: "AC-0001-03", Test: "TestC"}}, tests)
	want := map[string]string{"AC-0001-01": "pass", "AC-0001-02": "fail", "AC-0001-03": "not_run", "AC-0001-04": "not_run"}
	for k, v := range want {
		if got[k] != v {
			t.Errorf("%s = %s, want %s", k, got[k], v)
		}
	}
}

// JUnit の XML：Maven Surefire・Gradle（JUnit 5 の "name()"）・pytest（引数の "[case]"）・jest-junit（"<describe> <title>"）の形を読み、
// 受入基準に結び付いたテストの名前と照らし合わせる。
func TestJUnitResults(t *testing.T) {
	tests := map[string]string{}
	files := []string{
		// Maven Surefire（Java）。同じメソッド名が別のクラスにもある
		`<testsuite name="com.shop.ordering.domain.OrderTest">
  <testcase name="placesOrder" classname="com.shop.ordering.domain.OrderTest"/>
  <testcase name="roundsPerLine" classname="com.shop.ordering.domain.OrderTest"><failure message="x"/></testcase>
</testsuite>`,
		`<testsuites><testsuite name="other">
  <testcase name="placesOrder" classname="com.shop.billing.InvoiceTest"><error/></testcase>
  <testcase name="discount()" classname="com.shop.ordering.domain.CouponTest"/>
</testsuite></testsuites>`,
		// pytest
		`<testsuites><testsuite name="pytest">
  <testcase classname="settlement.domain.test_settlement" name="test_floor[case1]"/>
  <testcase classname="settlement.domain.test_settlement" name="test_floor[case2]"/>
  <testcase classname="settlement.domain.test_settlement" name="test_skip"><skipped/></testcase>
</testsuite></testsuites>`,
		// jest-junit（既定の題は "<describe> <title>"）
		`<testsuites><testsuite name="payment">
  <testcase classname="Payment approves total" name="Payment approves total"/>
</testsuite></testsuites>`,
	}
	for _, f := range files {
		if err := JUnitXML([]byte(f), tests); err != nil {
			t.Fatal(err)
		}
	}
	refs := []TestRef{
		{AC: "AC-0001-01", Test: "placesOrder", File: "src/java/com/shop/ordering/domain/OrderTest.java"},
		{AC: "AC-0001-02", Test: "roundsPerLine", File: "src/java/com/shop/ordering/domain/OrderTest.java"},
		{AC: "AC-0001-03", Test: "discount", File: "src/java/com/shop/ordering/domain/CouponTest.java"},
		{AC: "AC-0001-04", Test: "test_floor", File: "src/py/settlement/domain/test_settlement.py"},
		{AC: "AC-0001-05", Test: "test_skip", File: "src/py/settlement/domain/test_settlement.py"},
		{AC: "AC-0001-06", Test: "approves total", File: "src/ts/payment/domain/payment.test.ts"},
		{AC: "AC-0001-07", Test: "missing", File: "x.java"},
	}
	acs := []string{"AC-0001-01", "AC-0001-02", "AC-0001-03", "AC-0001-04", "AC-0001-05", "AC-0001-06", "AC-0001-07"}
	got := Results(acs, refs, tests)
	want := map[string]string{
		"AC-0001-01": "pass", // InvoiceTest の同名のエラーは、ファイル名で外す
		"AC-0001-02": "fail",
		"AC-0001-03": "pass",
		"AC-0001-04": "pass",
		"AC-0001-05": "not_run",
		"AC-0001-06": "pass",
		"AC-0001-07": "not_run",
	}
	for k, v := range want {
		if got[k] != v {
			t.Errorf("%s = %s, want %s", k, got[k], v)
		}
	}
}
