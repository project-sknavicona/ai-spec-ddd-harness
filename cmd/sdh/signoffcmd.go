package main

import (
	"bufio"
	"bytes"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/attest"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/check"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/forge/github"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/gitx"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// stdin は、確認の答えを読む入力（テストで差し替える）。
var stdin io.Reader = os.Stdin

// checkHuman は、人の端末からかを確かめる（テストで差し替える）。
var checkHuman = signoff.CheckHuman

// cmdSignoff は sdh examine / sdh approve。
func cmdSignoff(kind string, args []string, stdout, stderr io.Writer) int {
	name := map[string]string{signoff.KindExamination: "examine", signoff.KindApproval: "approve"}[kind]
	fs := flag.NewFlagSet(name, flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	if fs.NArg() != 1 {
		fmt.Fprintf(stderr, "使い方: sdh %s <まとまり>（field・strategy・model・feature:<ID>・verify:<ID>・change:<ID>）\n", name)
		return exitUsage
	}
	bundle := fs.Arg(0)
	if err := checkHuman(); err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	st, _, err := signoff.Parse(bundle)
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	if st.Kind != kind {
		fmt.Fprintf(stderr, "まとまり %s は%sで確かめます（sdh %s %s）\n", bundle, signoff.KindText(st.Kind),
			map[string]string{signoff.KindExamination: "examine", signoff.KindApproval: "approve"}[st.Kind], bundle)
		return exitUsage
	}
	s, _, err := spec.Load(*root)
	if err != nil {
		return reportErr(stderr, err)
	}
	if prev := signoff.PreviousBundle(bundle); prev != "" {
		if ps := signoff.Evaluate(s, prev, Version); ps.Status != signoff.Valid {
			fmt.Fprintf(stderr, "前の工程 %s の%sが有効ではありません。先に確かめてください（sdh status）\n", prev, signoff.KindText(ps.Kind))
			return exitFail
		}
	}
	files, err := signoff.Files(s, bundle)
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	in := map[string]bool{}
	for _, f := range files {
		in[f] = true
	}
	who := gitx.UserEmail(*root)
	if who == "" {
		fmt.Fprintln(stderr, "確かめた人が分かりません。git config user.email を設定してください")
		return exitUsage
	}

	// 承認は、書いた人以外しかできない。手元で分かる範囲で止める（最後の砦は CI）。
	if kind == signoff.KindApproval {
		for _, f := range files {
			if gitx.Dirty(*root, f) {
				fmt.Fprintf(stderr, "%s にコミットしていない変更があります。書いた人以外が、コミットした内容を承認します\n", f)
				return exitFail
			}
			if a := gitx.LastAuthor(*root, f); a != "" && strings.EqualFold(a, who) {
				fmt.Fprintf(stderr, "%s を最後に書いたのはあなた（%s）です。承認は書いた人以外しかできません\n", f, who)
				return exitFail
			}
		}
	}

	if st.Name == "verify" {
		if msg := receiptProblem(*root, s, bundle); msg != "" {
			fmt.Fprintln(stdout, msg)
			return exitFail
		}
	}

	r, err := check.Run(*root, Version)
	if err != nil {
		return reportErr(stderr, err)
	}
	var blocking, decide []report.Finding
	for _, f := range r.Findings {
		related := st.Name == "verify" || touches(f, in)
		if !related {
			continue
		}
		if f.Severity == report.SeverityError {
			blocking = append(blocking, f)
		} else {
			decide = append(decide, f)
		}
	}
	if len(blocking) > 0 {
		fmt.Fprintf(stdout, "このまとまりに関わるエラーが %d 件あります。直してから確かめてください\n", len(blocking))
		for _, f := range blocking {
			fmt.Fprintf(stdout, "  [エラー] %s %s %s\n", f.Law, first(f.Trace), f.Message)
		}
		return exitFail
	}

	// 01 の P7：人が決めることだけを示す。
	fmt.Fprintf(stdout, "%s の%s\n", bundle, signoff.KindText(kind))
	if len(decide) > 0 {
		fmt.Fprintln(stdout, "\n■ 決めること")
		for _, f := range decide {
			if f.Accepted {
				fmt.Fprintf(stdout, "  [受容済み] %s %s %s\n", f.Law, first(f.Trace), f.Message)
				continue
			}
			fmt.Fprintf(stdout, "  [警告] %s %s %s\n    問い: %s\n", f.Law, first(f.Trace), f.Message, f.Question)
		}
	}
	if len(r.Assumptions) > 0 {
		fmt.Fprintln(stdout, "\n■ 仮定（道具はこれを前提に判定しています）")
		for _, a := range r.Assumptions {
			fmt.Fprintf(stdout, "  - %s\n", a)
		}
	}
	if len(r.Unobserved) > 0 {
		fmt.Fprintln(stdout, "\n■ 未観測（道具が確かめていない範囲）")
		for _, u := range r.Unobserved {
			fmt.Fprintf(stdout, "  - %s：%s\n", u.What, u.Reason)
		}
	}
	snap, err := signoff.Snapshot(s, bundle)
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	prevRec, _ := signoff.Load(*root, kind, bundle)
	if prevRec == nil && kind == signoff.KindApproval && st.Name == "model" {
		// model の承認では、視野と戦略設計の審査の時点からの差分を示す（04）
		prevRec = mergeRecords(*root, "field", "strategy")
	}
	showContent(stdout, *root, snap, prevRec)

	fmt.Fprintf(stdout, "\n%s しますか？ [y/N] ", signoff.KindText(kind))
	ans, _ := bufio.NewReader(stdin).ReadString('\n')
	if a := strings.TrimSpace(strings.ToLower(ans)); a != "y" && a != "yes" {
		fmt.Fprintln(stdout, "やめました")
		return exitFail
	}
	rec := &signoff.Record{
		Format: signoff.Format, Kind: kind, Bundle: bundle, By: who,
		At: time.Now().Format(time.RFC3339), ToolVersion: Version, Files: snap,
	}
	path, err := signoff.Save(*root, rec)
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	fmt.Fprintf(stdout, "記録しました：%s（この記録をコミットしてください）\n", path)
	return exitOK
}

func mergeRecords(root string, bundles ...string) *signoff.Record {
	out := &signoff.Record{}
	for _, b := range bundles {
		if r, _ := signoff.Load(root, signoff.KindExamination, b); r != nil {
			out.Files = append(out.Files, r.Files...)
		}
	}
	if len(out.Files) == 0 {
		return nil
	}
	return out
}

// showContent は、前回の記録からの差分を示す。前回が無ければ、ファイルの一覧と行数を示す。
func showContent(w io.Writer, root string, snap []signoff.FileBlob, prev *signoff.Record) {
	old := map[string]string{}
	if prev != nil {
		for _, f := range prev.Files {
			old[f.Path] = f.Blob
		}
	}
	fmt.Fprintln(w, "\n■ 中身")
	for _, f := range snap {
		if strings.Contains(f.Path, "#") {
			fmt.Fprintf(w, "  %s（受容した警告）\n", f.Path)
			continue
		}
		cur, _ := os.ReadFile(filepath.Join(root, filepath.FromSlash(f.Path)))
		ob, had := old[f.Path]
		switch {
		case !had:
			fmt.Fprintf(w, "  %s（%d 行。前回の確かめに無いファイル）\n", f.Path, strings.Count(string(cur), "\n"))
		case ob == f.Blob:
			fmt.Fprintf(w, "  %s（前回から変わっていない）\n", f.Path)
		default:
			oldText, ok := gitx.Show(root, ob)
			if !ok {
				fmt.Fprintf(w, "  %s（変わった。前回の中身を git から取り出せないので、差分は示せない）\n", f.Path)
				continue
			}
			d, add, del := signoff.Diff(oldText, strings.TrimRight(string(cur), "\n"))
			fmt.Fprintf(w, "  %s（+%d 行 / -%d 行）\n%s", f.Path, add, del, indent(d))
		}
	}
}

func indent(s string) string {
	var b strings.Builder
	for _, l := range strings.Split(strings.TrimRight(s, "\n"), "\n") {
		b.WriteString("    " + l + "\n")
	}
	return b.String()
}

func touches(f report.Finding, files map[string]bool) bool {
	for _, t := range f.Trace {
		if i := strings.LastIndex(t, ":"); i >= 0 {
			if files[t[:i]] {
				return true
			}
		}
		if files[t] {
			return true
		}
	}
	return false
}

func first(xs []string) string {
	if len(xs) == 0 {
		return ""
	}
	return xs[0]
}

// cmdAccept は sdh accept：警告を、理由を付けて受け容れる。
func cmdAccept(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("accept", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	law := fs.String("law", "", "法則の ID（例：SPEC-BLUR）")
	at := fs.String("at", "", "指摘の位置（sdh check の結果の位置。例：spec/features/FEAT-0012.yaml:6）")
	reason := fs.String("reason", "", "受け容れる理由（必須）")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	if *law == "" || *at == "" || strings.TrimSpace(*reason) == "" {
		fmt.Fprintln(stderr, "使い方: sdh accept --law <法則> --at <位置> --reason <理由>")
		return exitUsage
	}
	if err := checkHuman(); err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	r, err := check.Run(*root, Version)
	if err != nil {
		return reportErr(stderr, err)
	}
	var hits []report.Finding
	for _, f := range r.Findings {
		if f.Law == *law && first(f.Trace) == *at {
			if f.Severity == report.SeverityError {
				fmt.Fprintf(stderr, "エラーは受け容れられません：%s\n", f.Message)
				return exitFail
			}
			if !f.Accepted {
				hits = append(hits, f)
			}
		}
	}
	if len(hits) == 0 {
		fmt.Fprintln(stderr, "受け容れていない警告で、その法則と位置のものはありません")
		return exitFail
	}
	s, _, _ := spec.Load(*root)
	file := *at
	if i := strings.LastIndex(file, ":"); i >= 0 {
		file = file[:i]
	}
	bundle := ""
	for _, b := range signoff.AllBundles(s) {
		fs, _ := signoff.Files(s, b)
		for _, f := range fs {
			if f == file && bundle == "" {
				bundle = b
			}
		}
	}
	if bundle == "" {
		fmt.Fprintf(stderr, "%s が、どの工程のまとまりにも入っていません\n", file)
		return exitFail
	}
	for _, f := range hits {
		fmt.Fprintf(stdout, "[警告] %s %s %s\n", f.Law, *at, f.Message)
	}
	fmt.Fprintf(stdout, "上の %d 件を受け容れます。まとまり %s の確かめ直しが要ります。よいですか？ [y/N] ", len(hits), bundle)
	ans, _ := bufio.NewReader(stdin).ReadString('\n')
	if a := strings.TrimSpace(strings.ToLower(ans)); a != "y" && a != "yes" {
		fmt.Fprintln(stdout, "やめました")
		return exitFail
	}
	acc, err := signoff.LoadAcceptances(*root)
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	who := gitx.UserEmail(*root)
	for _, f := range hits {
		acc.Acceptances = append(acc.Acceptances, signoff.Acceptance{
			Law: f.Law, Trace: *at, Message: f.Message, Reason: *reason, Bundle: bundle, By: who, At: time.Now().Format(time.RFC3339),
		})
	}
	if err := signoff.SaveAcceptances(*root, acc); err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	fmt.Fprintf(stdout, "記録しました：%s\n", signoff.AcceptancesPath)
	return exitOK
}

// cmdStatus は sdh status：工程のどこにいるか、審査・承認の状態、次にすべきことを出す。
func cmdStatus(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("status", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	s, _, err := spec.Load(*root)
	if err != nil {
		return reportErr(stderr, err)
	}
	next := ""
	var anytime []string // 前の工程の要らない承認（変更要求）。工程の順とは別に、いつでもできる
	for _, b := range signoff.AllBundles(s) {
		st := signoff.Evaluate(s, b, Version)
		label := map[string]string{signoff.Valid: "有効", signoff.Stale: "失効", signoff.Missing: "まだ"}[st.Status]
		line := fmt.Sprintf("%-22s %s：%s", b, signoff.KindText(st.Kind), label)
		if st.Status == signoff.Stale {
			line += "（" + st.Reason + "）"
		}
		fmt.Fprintln(stdout, line)
		if st.Status == signoff.Valid {
			continue
		}
		cmd := map[string]string{signoff.KindExamination: "examine", signoff.KindApproval: "approve"}[st.Kind]
		item := fmt.Sprintf("%s の%s（sdh %s %s）", b, signoff.KindText(st.Kind), cmd, b)
		if signoff.PreviousBundle(b) == "" && strings.HasPrefix(b, "change:") {
			anytime = append(anytime, item)
			continue
		}
		if next == "" {
			next = item
		}
	}
	switch {
	case next == "" && len(anytime) == 0:
		fmt.Fprintln(stdout, "\n次にすること：すべての工程が確かめ済みです")
	case next == "":
		fmt.Fprintf(stdout, "\n次にすること：%s\n", anytime[0])
		anytime = anytime[1:]
	default:
		fmt.Fprintf(stdout, "\n次にすること：%s\n", next)
	}
	if len(anytime) > 0 {
		// 変更要求の承認は、工程の順と別にいつでもできる。中身（affects の要素）が変わると失効するので、仕様が固まってから打つと、やり直しが少ない
		fmt.Fprintln(stdout, "工程の順と別に、いつでもできること（変更要求の承認。仕様が固まってから打つと、やり直しが少ない）：")
		for _, a := range anytime {
			fmt.Fprintf(stdout, "  %s\n", a)
		}
	}
	return exitOK
}

// cmdAttest は sdh attest：テストを実行して、受領証を残す。
// 受入基準ごとの合否は、go test -json の出力（標準出力）か、JUnit の XML（--junit で場所を指定）から読む。
// Java・Python・TypeScript は JUnit の XML で受け取る。NetCOBOL のテストは Go で書く。
func cmdAttest(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("attest", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	var junit multiFlag
	fs.Var(&junit, "junit", "テストのコマンドが書く JUnit の XML の場所（リポジトリの根からの相対。* を使える。何度でも書ける）")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	command := fs.Args()
	if len(command) == 0 {
		fmt.Fprintln(stderr, "使い方: sdh attest [--root <パス>] [--junit <XML の場所>]... -- <テストのコマンド>")
		fmt.Fprintln(stderr, "  例：sdh attest -- go test -json ./...")
		fmt.Fprintln(stderr, "  例：sdh attest --junit 'target/surefire-reports/*.xml' -- mvn -q test")
		fmt.Fprintln(stderr, "  例：sdh attest --junit report.xml -- pytest --junitxml=report.xml")
		return exitUsage
	}
	facts, _, err := check.Observe(*root, Version)
	if err != nil {
		return reportErr(stderr, err)
	}
	s, _, _ := spec.Load(*root)
	var acs []string
	for _, f := range s.Features {
		for _, a := range f.Value.Acceptance {
			acs = append(acs, a.ID)
		}
	}
	var refs []attest.TestRef
	for _, f := range facts {
		if f.Kind == "trace" && f.Predicate == "tested_by" {
			if m, ok := f.Content.Value.(map[string]any); ok {
				refs = append(refs, attest.TestRef{AC: f.Subject, Test: fmt.Sprint(m["test"]), File: fmt.Sprint(m["file"])})
			}
		}
	}
	// この実行の後に書かれた XML だけを読む。ファイルの時刻が秒単位の環境でも読めるよう、秒に切り捨てた時刻を基点にする
	started := time.Now().Truncate(time.Second)
	cmd := exec.Command(command[0], command[1:]...)
	cmd.Dir = *root
	var out bytes.Buffer
	cmd.Stdout = io.MultiWriter(&out)
	cmd.Stderr = stderr
	code := 0
	if err := cmd.Run(); err != nil {
		var ee *exec.ExitError
		if errors.As(err, &ee) {
			code = ee.ExitCode()
		} else {
			fmt.Fprintln(stderr, err)
			return exitUsage
		}
	}
	// 標準出力の go test -json と、--junit の XML の両方を読み、合わせる（Go のバックエンドと TypeScript のフロントエンドを 1 回で確かめるため）
	tests := attest.GoTestJSON(out.Bytes())
	var readers []string
	if len(tests) > 0 {
		readers = append(readers, "go-test-json")
	}
	var reports []string
	if len(junit) > 0 {
		var jt map[string]string
		jt, reports, err = attest.ReadJUnitFiles(*root, junit, started)
		if err != nil {
			fmt.Fprintln(stderr, err)
			return exitUsage
		}
		if len(reports) == 0 {
			fmt.Fprintf(stderr, "テストの実行の後に書かれた JUnit の XML が、%s にありません。テストのコマンドが XML を書くか、場所が合っているかを確かめてください\n", strings.Join(junit, "・"))
		}
		if len(jt) > 0 {
			readers = append(readers, "junit-xml")
		}
		for k, v := range jt {
			tests[k] = v
		}
	}
	reader := strings.Join(readers, "+")
	if len(tests) == 0 {
		reader = "none"
		if len(junit) == 0 {
			fmt.Fprintln(stderr, "テストごとの結果を読めませんでした（go test -json の出力ではない）。Go 以外のテストは、--junit で JUnit の XML の場所を渡してください。受入基準ごとの合否は not_run になります")
		}
	}
	commit := gitx.Head(*root)
	dirty := false
	if st, err := gitx.Run(*root, "status", "--porcelain"); err == nil && strings.TrimSpace(st) != "" {
		dirty = true
	}
	rec := &attest.Receipt{
		Format: "sdh/attest@1", Commit: commit, Dirty: dirty, Command: command, ExitCode: code,
		At: time.Now().Format(time.RFC3339), ToolVersion: Version, Reader: reader,
		Results: attest.Results(acs, refs, tests),
		Tests:   tests,
		Reports: reports,
	}
	path, err := attest.Save(*root, rec)
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	counts := map[string]int{}
	for _, v := range rec.Results {
		counts[v]++
	}
	fmt.Fprintf(stdout, "受領証：%s（受入基準 %d 件：pass %d、fail %d、not_run %d）\n", path, len(rec.Results), counts["pass"], counts["fail"], counts["not_run"])
	for _, ac := range attest.SortedKeys(rec.Results) {
		if rec.Results[ac] != "pass" {
			fmt.Fprintf(stdout, "  %s：%s\n", ac, rec.Results[ac])
		}
	}
	if code != 0 || counts["fail"] > 0 {
		return exitFail
	}
	return exitOK
}

// multiFlag は、何度でも書けるオプション。
type multiFlag []string

func (m *multiFlag) String() string     { return strings.Join(*m, ",") }
func (m *multiFlag) Set(v string) error { *m = append(*m, v); return nil }

// receiptProblem は、実装と検証の承認の前に、テストの受領証が揃っているかを確かめる。
// 受領証は、今のコミットか、その後に記録（受領証・審査・承認）しか足していないコミットのものを使う。
// 受領証をコミットすると、コミットの ID が変わるため。
func receiptProblem(root string, s *spec.Spec, bundle string) string {
	_, id, _ := signoff.Parse(bundle)
	var acs []string
	for _, f := range s.Features {
		if f.Value.ID == id {
			for _, a := range f.Value.Acceptance {
				acs = append(acs, a.ID)
			}
		}
	}
	rc, _, err := attest.FindReceipt(root, func(args ...string) (string, error) { return gitx.Run(root, args...) })
	if err != nil {
		return err.Error()
	}
	if rc.Dirty {
		return "受領証は、コミットしていない変更がある状態で作られています。コミットしてから sdh attest をやり直してください"
	}
	var bad []string
	for _, ac := range acs {
		if rc.Results[ac] != "pass" {
			bad = append(bad, ac+"："+orDash(rc.Results[ac]))
		}
	}
	if len(bad) > 0 {
		return "受領証で、通っていない受入基準があります：" + strings.Join(bad, "、")
	}
	return ""
}

func orDash(s string) string {
	if s == "" {
		return "結果なし"
	}
	return s
}

// cmdRecheck は sdh recheck：CI で、受領証のテストの一部を決まった種で選んで再実行し、結果が受領証と一致するかを確かめる。
func cmdRecheck(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("recheck", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	n := fs.Int("n", 10, "再実行するテストの数")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	rc, commit, err := attest.FindReceipt(*root, func(args ...string) (string, error) { return gitx.Run(*root, args...) })
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitFail
	}
	if rc.Dirty {
		fmt.Fprintln(stdout, "受領証は、コミットしていない変更がある状態で作られています。照合に使えません")
		return exitFail
	}
	var names []string
	for t, st := range rc.Tests {
		if st == "pass" || st == "fail" {
			names = append(names, t)
		}
	}
	if len(names) == 0 {
		fmt.Fprintln(stdout, "受領証に、再実行できるテストの結果がありません")
		return exitFail
	}
	picked := attest.Pick(names, commit, *n)
	cmdline, ok := attest.RunFilter(rc.Command, picked)
	if !ok {
		fmt.Fprintf(stdout, "受領証のコマンド（%s）は go test ではないので、再実行できません（初版で再実行できるのは go test だけ）\n", strings.Join(rc.Command, " "))
		return exitFail
	}
	cmd := exec.Command(cmdline[0], cmdline[1:]...)
	cmd.Dir = *root
	var out bytes.Buffer
	cmd.Stdout = &out
	cmd.Stderr = stderr
	_ = cmd.Run() // 落ちたテストがあれば終了コードは 0 でない。結果は出力で照合する
	got := attest.GoTestJSON(out.Bytes())
	var bad []string
	for _, t := range picked {
		if got[t] != rc.Tests[t] {
			bad = append(bad, fmt.Sprintf("%s（受領証：%s、再実行：%s）", t, rc.Tests[t], orDash(got[t])))
		}
	}
	if len(bad) > 0 {
		fmt.Fprintf(stdout, "受領証と再実行の結果が合いません：%s\n", strings.Join(bad, "、"))
		return exitFail
	}
	fmt.Fprintf(stdout, "受領証（%s）のテスト %d 件のうち %d 件を再実行し、結果が一致しました\n", commit, len(names), len(picked))
	return exitOK
}

// cmdCI は sdh ci signoffs：CI で、範囲の中で足された審査・承認の記録を確かめる。
// GitHub Actions の中では、確かめる範囲をイベントから取り、結果を注記として出す（internal/forge/github）。
func cmdCI(args []string, stdout, stderr io.Writer) int {
	if len(args) == 0 || args[0] != "signoffs" {
		fmt.Fprintln(stderr, "使い方: sdh ci signoffs [--root <パス>] [--base <基点>] [--head <先端>]")
		return exitUsage
	}
	fs := flag.NewFlagSet("ci signoffs", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	base := fs.String("base", "", "確かめる範囲の基点（省略すると、GitHub Actions ではイベントから取る。それ以外では全履歴）")
	head := fs.String("head", "HEAD", "確かめる範囲の先端")
	if err := fs.Parse(args[1:]); err != nil {
		return exitUsage
	}
	if *base == "" && github.Detected() {
		b, h, err := github.Range()
		if err != nil {
			fmt.Fprintln(stderr, err)
			return exitUsage
		}
		*base = b
		if h != "" {
			*head = h
		}
	}
	s, _, err := spec.Load(*root)
	if err != nil {
		return reportErr(stderr, err)
	}
	problems := signoff.CheckRecords(s, func(a ...string) (string, error) { return gitx.Run(*root, a...) }, *base, *head, Version)
	for _, p := range problems {
		if github.Detected() {
			github.Annotate(stdout, "error", p.File, 0, p.Message)
		} else {
			fmt.Fprintf(stdout, "[エラー] %s  %s\n", p.File, p.Message)
		}
	}
	if len(problems) > 0 {
		return exitFail
	}
	fmt.Fprintln(stdout, "審査・承認の記録に問題はありません")
	return exitOK
}
