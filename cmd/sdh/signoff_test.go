package main

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func git(t *testing.T, root string, args ...string) {
	t.Helper()
	cmd := exec.Command("git", append([]string{"-C", root}, args...)...)
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("git %v: %v\n%s", args, err, out)
	}
}

func sdh(t *testing.T, answer string, args ...string) (int, string) {
	t.Helper()
	stdin = strings.NewReader(answer)
	checkHuman = func() error { return nil }
	var out, errb bytes.Buffer
	code := run(args, &out, &errb)
	return code, out.String() + errb.String()
}

// 審査・承認の一連の流れ：書いた本人は審査できるが承認できない、別の人は承認できる、内容が変わると失効し、後の工程も失効する。
func TestSignoffFlow(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	t.Setenv("CLAUDECODE", "")
	t.Setenv("CLAUDE_CODE_ENTRYPOINT", "")
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		if err := os.WriteFile(p, []byte(s), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	w("spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Thing\n")
	git(t, root, "init", "-q")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "config", "user.name", "dev")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "spec")

	if code, out := sdh(t, "y\n", "examine", "--root", root, "field"); code != 0 {
		t.Fatalf("書いた本人の審査ができません: %s", out)
	}
	if code, out := sdh(t, "y\n", "examine", "--root", root, "strategy"); code != 0 {
		t.Fatalf("strategy の審査ができません: %s", out)
	}
	if code, out := sdh(t, "y\n", "approve", "--root", root, "field"); code == 0 || !strings.Contains(out, "審査で確かめます") {
		t.Fatalf("field を承認で受け付けました: %s", out)
	}
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "examinations")
	if code, out := sdh(t, "y\n", "approve", "--root", root, "model"); code == 0 || !strings.Contains(out, "書いた人以外") {
		t.Fatalf("書いた本人が承認できてしまいました: %s", out)
	}
	git(t, root, "config", "user.email", "reviewer@example.com")
	code, out := sdh(t, "y\n", "approve", "--root", root, "model")
	if code != 0 {
		t.Fatalf("別の人が承認できません: %s", out)
	}
	if !strings.Contains(out, "■ 中身") {
		t.Errorf("承認のときに中身を示していません: %s", out)
	}
	if _, out := sdh(t, "", "status", "--root", root); !strings.Contains(out, "model") || strings.Contains(out, "失効") {
		t.Fatalf("status が違います: %s", out)
	}

	// 視野を直すと、視野の審査が失効し、それを入力にした model の承認も失効する。
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n")
	_, out = sdh(t, "", "status", "--root", root)
	if !strings.Contains(out, "field                  審査：失効") || !strings.Contains(out, "model                  承認：失効") {
		t.Fatalf("失効が伝わっていません: %s", out)
	}
	_, out = sdh(t, "", "check", "--root", root)
	if !strings.Contains(out, "SIGNOFF-STALE") {
		t.Fatalf("check に失効が出ていません: %s", out)
	}
	// 答えが y でなければ記録しない
	if code, _ := sdh(t, "n\n", "examine", "--root", root, "field"); code == 0 {
		t.Fatal("n と答えたのに記録しました")
	}
}

func TestSignoffRefusesAI(t *testing.T) {
	checkHuman = func() error { return os.ErrPermission }
	defer func() { checkHuman = nil }()
	var out bytes.Buffer
	if code := run([]string{"examine", "field"}, &out, &out); code == 0 {
		t.Fatal("人の端末でないのに審査できました")
	}
}

// 基点との比較：稼働中の仕様を変更要求なしに変えるとエラー、変更要求の affects に書けば解消。--new-only は新たな指摘だけ。
func TestCheckBase(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\nlaws: [SPEC-*]\n")
	w("spec/strategic/context-map.yaml", `format: sdh/context-map@1
contexts:
  - { name: a, status: live }
  - { name: b, status: live }
relations:
  - { id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier }
`)
	w("spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: 問い合わせ\nsource: 問い合わせ 2026-11-01\n")
	git(t, root, "init", "-q")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "config", "user.name", "dev")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "spec")

	w("spec/strategic/context-map.yaml", `format: sdh/context-map@1
contexts:
  - { name: a, status: live }
  - { name: b, status: live }
relations:
  - { id: REL-0001, upstream: a, downstream: b, pattern: conformist }
`)
	code, out := sdh(t, "", "check", "--root", root, "--new-only")
	if code == 0 || !strings.Contains(out, "SPEC-LIVE-CHANGE") || !strings.Contains(out, "新規 1 件") {
		t.Fatalf("稼働中の仕様の変更が出ていません: %s", out)
	}
	w("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: 関係の型を変える\nsources: [OBS-0001]\nkind: modify\naffects: [REL-0001]\nrationale: 上流の仕様に合わせるため\n")
	if code, out := sdh(t, "", "check", "--root", root, "--base", "HEAD"); code != 0 || strings.Contains(out, "SPEC-LIVE-CHANGE") {
		t.Fatalf("変更要求があるのにエラーです: %s", out)
	}
}

// ひな型は、作った直後に sdh check が通る（エラーが無い）。
func TestInitAndNewPassCheck(t *testing.T) {
	root := t.TempDir()
	if code, out := sdh(t, "", "init", "--root", root); code != 0 {
		t.Fatal(out)
	}
	for _, k := range [][]string{{"feature"}, {"flow"}, {"observation"}, {"adr"}, {"change", "--affects", "main", "--source", "OBS-0001"}, {"feature"}} {
		if code, out := sdh(t, "", append(append([]string{"new"}, k...), "--root", root)...); code != 0 {
			t.Fatalf("new %v: %s", k, out)
		}
	}
	if _, err := os.Stat(filepath.Join(root, "spec/features/FEAT-0002.yaml")); err != nil {
		t.Fatal("2 つ目の機能仕様が次の ID になっていません")
	}
	if code, out := sdh(t, "", "check", "--root", root); code != 0 {
		t.Fatalf("ひな型で check がエラーになります: %s", out)
	}
}

// 影響範囲は、変えると影響が及ぶ向きにだけたどる（機能仕様から、それが触れる別の要素へは戻らない）。
func TestImpactDirection(t *testing.T) {
	_, out := sdh(t, "", "impact", "--root", "../../conformance/testdata/cases/01-example-valid/input", "TR-0002")
	for _, want := range []string{"FLOW-0001", "E2E-0001", "FEAT-0012", "AC-0012-01", "コンテキスト settlement", "外部の決済代行"} {
		if !strings.Contains(out, want) {
			t.Errorf("%s がありません:\n%s", want, out)
		}
	}
	for _, not := range []string{"ordering.Order", "REL-0001", "POL-0001"} {
		if strings.Contains(out, not) {
			t.Errorf("%s まで広がっています:\n%s", not, out)
		}
	}
}

// CI の確かめ：承認した人が記録をコミットしていれば通る。別の人が記録を書いてコミットしたり、書いた人が承認したりすると止まる。
func TestCISignoffs(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	t.Setenv("GITHUB_ACTIONS", "")
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	git(t, root, "init", "-q")
	git(t, root, "config", "user.name", "x")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "spec")
	sdh(t, "y\n", "examine", "--root", root, "field")
	sdh(t, "y\n", "examine", "--root", root, "strategy")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "examinations")
	git(t, root, "config", "user.email", "rev@example.com")
	if code, out := sdh(t, "y\n", "approve", "--root", root, "model"); code != 0 {
		t.Fatal(out)
	}
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "approval")
	if code, out := sdh(t, "", "ci", "signoffs", "--root", root); code != 0 {
		t.Fatalf("正しい記録で CI が落ちます: %s", out)
	}

	// 書いた人（dev）が仕様を直し、承認の記録を「rev が承認した」と書き換えてコミットする
	git(t, root, "config", "user.email", "dev@example.com")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a, title: A }\n")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "edit")
	rec, _ := os.ReadFile(filepath.Join(root, "spec/approvals/model.yaml"))
	b, _ := exec.Command("git", "-C", root, "hash-object", "spec/strategic/context-map.yaml").Output()
	forged := strings.Replace(string(rec), blobOf(string(rec), "spec/strategic/context-map.yaml"), strings.TrimSpace(string(b)), 1)
	w("spec/approvals/model.yaml", forged)
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "forged approval")
	code, out := sdh(t, "", "ci", "signoffs", "--root", root)
	if code == 0 || !strings.Contains(out, "記録をコミットした人") {
		t.Fatalf("書き換えた承認の記録を見逃しました: %s", out)
	}
}

func blobOf(rec, path string) string {
	lines := strings.Split(rec, "\n")
	for i, l := range lines {
		if strings.Contains(l, "path: "+path) && i+1 < len(lines) {
			return strings.TrimSpace(strings.TrimPrefix(strings.TrimSpace(lines[i+1]), "blob:"))
		}
	}
	return "?"
}

// 受領証と再実行：受領証のとおりなら通り、受領証を偽ると止まる。
func TestAttestAndRecheck(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	if _, err := exec.LookPath("go"); err != nil {
		t.Skip("go がありません")
	}
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("go.mod", "module example.com/t\n\ngo 1.22\n")
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [test/**]\n  readers:\n    - { lang: go, by: telescope }\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	w("spec/features/FEAT-0001.yaml", `format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
`)
	w("test/a/a_test.go", "package a\n\nimport \"testing\"\n\n// AC-0001-01\nfunc TestOne(t *testing.T) {}\n\nfunc TestAC_0001_02_Two(t *testing.T) {}\n")
	git(t, root, "init", "-q")
	git(t, root, "config", "user.name", "x")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "init")
	code, out := sdh(t, "", "attest", "--root", root, "--", "go", "test", "-json", "./...")
	if code != 0 || !strings.Contains(out, "pass 2") {
		t.Fatalf("受領証が違います: %s", out)
	}
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "receipt")
	if code, out := sdh(t, "", "recheck", "--root", root); code != 0 {
		t.Fatalf("受領証のとおりなのに recheck が落ちます: %s", out)
	}
	// 受領証を偽る（通ったテストを落ちたことにする）
	matches, _ := filepath.Glob(filepath.Join(root, ".sdh/attest/*.json"))
	b, _ := os.ReadFile(matches[0])
	os.WriteFile(matches[0], []byte(strings.Replace(string(b), `"TestOne": "pass"`, `"TestOne": "fail"`, 1)), 0o644)
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "forged")
	if code, out := sdh(t, "", "recheck", "--root", root); code == 0 || !strings.Contains(out, "合いません") {
		t.Fatalf("偽った受領証を見逃しました: %s", out)
	}
}

// 公開の契約：中身を変えて版を上げないとエラー、版を上げれば通る。
func TestContractVersion(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	model := func(version int, fields string) string {
		return fmt.Sprintf("format: sdh/model@1\ncontext: a\nevents:\n  - name: Done\n    version: %d\n    published: true\n    fields:\n%s", version, fields)
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*, CONTRACT-VERSION]\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	w("spec/contexts/a/model.yaml", model(1, "      - { name: id, type: string }\n"))
	git(t, root, "init", "-q")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "config", "user.name", "dev")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "spec")

	w("spec/contexts/a/model.yaml", model(1, "      - { name: id, type: string }\n      - { name: at, type: time }\n"))
	if code, out := sdh(t, "", "check", "--root", root, "--base", "HEAD"); code == 0 || !strings.Contains(out, "CONTRACT-VERSION") {
		t.Fatalf("版の付け忘れを見逃しました: %s", out)
	}
	w("spec/contexts/a/model.yaml", model(2, "      - { name: id, type: string }\n      - { name: at, type: time }\n"))
	if code, out := sdh(t, "", "check", "--root", root, "--base", "HEAD"); code != 0 || strings.Contains(out, "CONTRACT-VERSION") {
		t.Fatalf("版を上げたのにエラーです: %s", out)
	}
	w("spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\nevents:\n  - name: Done\n    version: 1\n    published: true\n")
	if code, out := sdh(t, "", "check", "--root", root); code == 0 || !strings.Contains(out, "fields") {
		t.Fatalf("中身の無い公開のイベントを見逃しました: %s", out)
	}
}

// 状態は審査・承認の記録から決まる：機能仕様の承認が有効になると、テストの無い受入基準を警告し、テストを 1 つも読めていない原因も示す。
// status に draft を書くと、書かないよう示す。
func TestStatusDerivedFromSignoffs(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	t.Setenv("CLAUDECODE", "")
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("go.mod", "module example.com/t\n\ngo 1.22\n")
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	w("spec/features/FEAT-0001.yaml", "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - { id: REQ-0001-01, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }\n")
	w("test/a_test.go", "package a\n\n// AC-0001-01\nfunc TestA(t *testing.T) {}\n") // 視野（src/**）の外
	git(t, root, "init", "-q")
	git(t, root, "config", "user.name", "x")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "spec")
	if _, out := sdh(t, "", "check", "--root", root); strings.Contains(out, "AC-TEST") {
		t.Fatalf("書く途中の機能仕様で AC-TEST が出ました: %s", out)
	}
	sdh(t, "y\n", "examine", "--root", root, "field")
	sdh(t, "y\n", "examine", "--root", root, "strategy")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "examinations")
	git(t, root, "config", "user.email", "rev@example.com")
	sdh(t, "y\n", "approve", "--root", root, "model")
	if code, out := sdh(t, "y\n", "approve", "--root", root, "feature:FEAT-0001"); code != 0 {
		t.Fatal(out)
	}
	_, out := sdh(t, "", "check", "--root", root)
	if !strings.Contains(out, "[警告] AC-TEST") || !strings.Contains(out, "承認済み") || !strings.Contains(out, "1 つも読めていません") {
		t.Fatalf("承認済みの機能仕様のテストの抜けが出ていません: %s", out)
	}
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a, status: draft }\n")
	if _, out := sdh(t, "", "check", "--root", root); !strings.Contains(out, "status \"draft\" は書きません") {
		t.Fatalf("status: draft を見逃しました: %s", out)
	}
}

// 受領証（JUnit の XML）：Java のテストと受入基準を結び付け、テストのコマンドが書いた XML から合否を読む。
// 実行の前からあった古い XML は読まない。
func TestAttestJUnit(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	if _, err := exec.LookPath("sh"); err != nil {
		t.Skip("sh がありません")
	}
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: java, by: telescope }\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	w("spec/features/FEAT-0001.yaml", `format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-03, requirement: REQ-0001-01, given: a, when: b, then: c }
`)
	w("src/test/java/com/shop/OrderTest.java", `package com.shop;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class OrderTest {
    @Test
    @DisplayName("AC-0001-01 places an order")
    void placesOrder() {}

    @Test
    @DisplayName("AC-0001-02 rounds per line")
    void roundsPerLine() {}

    @Test
    @DisplayName("AC-0001-03 discount")
    void discount() {}
}
`)
	// 前の実行の残り（すべて落ちた結果）。時刻を古くしておく
	w("target/surefire-reports/TEST-old.xml", `<testsuite><testcase name="placesOrder" classname="com.shop.OrderTest"><failure/></testcase></testsuite>`)
	old := filepath.Join(root, "target/surefire-reports/TEST-old.xml")
	past := time.Now().Add(-time.Hour)
	os.Chtimes(old, past, past)
	w("fixture.xml", `<testsuite name="com.shop.OrderTest">
  <testcase name="placesOrder()" classname="com.shop.OrderTest"/>
  <testcase name="roundsPerLine()" classname="com.shop.OrderTest"><failure message="expected 210"/></testcase>
</testsuite>`)
	git(t, root, "init", "-q")
	git(t, root, "config", "user.name", "x")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "init")
	code, out := sdh(t, "", "attest", "--root", root, "--junit", "target/surefire-reports/*.xml", "--",
		"sh", "-c", "cp fixture.xml target/surefire-reports/TEST-com.shop.OrderTest.xml")
	if code == 0 {
		t.Fatalf("落ちた受入基準があるのに、受領証が通りました: %s", out)
	}
	for _, want := range []string{"pass 1", "fail 1", "not_run 1", "AC-0001-02：fail", "AC-0001-03：not_run"} {
		if !strings.Contains(out, want) {
			t.Errorf("%s がありません: %s", want, out)
		}
	}
	matches, _ := filepath.Glob(filepath.Join(root, ".sdh/attest/*.json"))
	b, _ := os.ReadFile(matches[0])
	if !strings.Contains(string(b), `"reader": "junit-xml"`) || strings.Contains(string(b), "TEST-old.xml") {
		t.Errorf("受領証の読んだ形・読んだファイルが違います: %s", b)
	}
	// XML を書かないコマンドなら、そう伝える
	_, out = sdh(t, "", "attest", "--root", root, "--junit", "build/*.xml", "--", "true")
	if !strings.Contains(out, "JUnit の XML が") {
		t.Errorf("XML が無いことを伝えていません: %s", out)
	}
}

// 受領証（Go と JUnit の両方）：バックエンドの go test -json（標準出力）と、フロントエンドの JUnit の XML を 1 回で合わせる。
func TestAttestMixed(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	if _, err := exec.LookPath("sh"); err != nil {
		t.Skip("sh がありません")
	}
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [backend/**, frontend/src/**]\n  readers:\n    - { lang: go, by: telescope }\n    - { lang: typescript, by: telescope }\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
	w("spec/features/FEAT-0001.yaml", `format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
`)
	w("backend/go.mod", "module example.com/b\n\ngo 1.22\n")
	w("backend/a/a_test.go", "package a\n\nimport \"testing\"\n\n// AC-0001-01\nfunc TestOne(t *testing.T) {}\n")
	w("frontend/src/a.test.ts", "// AC-0001-02\nit(\"shows\", () => {});\n")
	w("gojson.txt", `{"Action":"pass","Test":"TestOne"}`+"\n")
	w("fixture.xml", `<testsuites><testsuite name="a"><testcase classname="src/a.test.ts" name="shows"/></testsuite></testsuites>`)
	git(t, root, "init", "-q")
	git(t, root, "config", "user.name", "x")
	git(t, root, "config", "user.email", "dev@example.com")
	git(t, root, "add", ".")
	git(t, root, "commit", "-q", "-m", "init")
	code, out := sdh(t, "", "attest", "--root", root, "--junit", "frontend/junit.xml", "--", "sh", "-c", "cat gojson.txt; cp fixture.xml frontend/junit.xml")
	if code != 0 || !strings.Contains(out, "pass 2") {
		t.Fatalf("Go と JUnit を合わせた受領証が違います: %s", out)
	}
	matches, _ := filepath.Glob(filepath.Join(root, ".sdh/attest/*.json"))
	b, _ := os.ReadFile(matches[0])
	if !strings.Contains(string(b), `"reader": "go-test-json+junit-xml"`) {
		t.Errorf("読んだ形が違います: %s", b)
	}
}
