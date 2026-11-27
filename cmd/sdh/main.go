// sdh は、仕様駆動＋ドメイン駆動のハーネスの検査の道具。
// ネットワークに出ず、AI を呼ばず、同じ入力なら同じ結果を返す。
package main

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/check"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/hook"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/impact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/visual"
)

// Version は道具の版。
const Version = "0.1.0"

// 終了コード。
const (
	exitOK    = 0 // 合格、条件付きの合格
	exitFail  = 1 // 不合格
	exitUsage = 2 // 使い方の誤り、検査ができない
)

func main() {
	os.Exit(run(os.Args[1:], os.Stdout, os.Stderr))
}

func run(args []string, stdout, stderr io.Writer) int {
	if len(args) == 0 {
		usage(stderr)
		return exitUsage
	}
	switch args[0] {
	case "check":
		return cmdCheck(args[1:], stdout, stderr)
	case "observe":
		return cmdObserve(args[1:], stdout, stderr)
	case "visual":
		return cmdVisual(args[1:], stdout, stderr)
	case "examine":
		return cmdSignoff(signoff.KindExamination, args[1:], stdout, stderr)
	case "approve":
		return cmdSignoff(signoff.KindApproval, args[1:], stdout, stderr)
	case "accept":
		return cmdAccept(args[1:], stdout, stderr)
	case "status":
		return cmdStatus(args[1:], stdout, stderr)
	case "impact":
		return cmdImpact(args[1:], stdout, stderr)
	case "init":
		return cmdInit(args[1:], stdout, stderr)
	case "new":
		return cmdNew(args[1:], stdout, stderr)
	case "explain":
		return cmdExplain(args[1:], stdout, stderr)
	case "attest":
		return cmdAttest(args[1:], stdout, stderr)
	case "recheck":
		return cmdRecheck(args[1:], stdout, stderr)
	case "ci":
		return cmdCI(args[1:], stdout, stderr)
	case "migrate":
		return cmdMigrate(args[1:], stdout, stderr)
	case "hook":
		return cmdHook(args[1:], stdout, stderr)
	case "version", "--version":
		fmt.Fprintln(stdout, "sdh "+Version)
		return exitOK
	case "help", "-h", "--help":
		usage(stdout)
		return exitOK
	default:
		fmt.Fprintf(stderr, "知らないコマンドです: %s\n", args[0])
		usage(stderr)
		return exitUsage
	}
}

func usage(w io.Writer) {
	fmt.Fprint(w, `使い方: sdh <コマンド> [オプション]

コマンド:
  init      spec/ のひな型を作る（作った直後に check が通る）
  new feature|flow|change|observation|adr   ひな型を、次の ID で作る
  explain --law <法則> [--at <位置>]   指摘の根拠の鎖を出す
  check     観測 → 判定 → 報告 を行う（--base <基点> で基点と比べる。--new-only で新たな指摘だけ）
  observe   観測事実を集めて出す（判定はしない）
  visual verify   AI の目視の形・出典・指紋を確かめ、古いものを一覧にする
  visual plan     目視が無い・古い部分を、今の指紋と一緒に一覧にする
  impact <CHG または ID>   影響範囲を求める
  status    工程のどこにいるか、審査・承認の状態、次にすること
  examine <まとまり>   審査する（人の端末だけ。書いた本人でもできる）
  approve <まとまり>   承認する（人の端末だけ。書いた人以外）
  accept --law <法則> --at <位置> --reason <理由>   警告を受け容れる（人の端末だけ）
  attest -- <テストのコマンド>   テストを実行して受領証を残す
  recheck [--n <数>]   CI で、受領証のテストの一部を再実行して照合する
  ci signoffs   CI で、足された審査・承認の記録を確かめる（承認した人と書いた人が別か）
  migrate   仕様の形式を新しい版に移す
  hook pre-tool-use|post-tool-use|stop   Claude Code のフックから呼ばれ、許可・拒否を返す
  version   道具の版を出す

共通のオプション:
  --root <パス>   リポジトリの根（spec/ の親）。既定はカレント
`)
}

func cmdCheck(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("check", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	format := fs.String("format", "text", "出力の形（text / json）")
	base := fs.String("base", "", "比べる基点（git のコミット・枝・タグ）")
	newOnly := fs.Bool("new-only", false, "基点から新たに生じた指摘だけを出す（基点の既定は HEAD）")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	if *format != "text" && *format != "json" {
		fmt.Fprintf(stderr, "--format は text か json です: %s\n", *format)
		return exitUsage
	}
	if *newOnly && *base == "" {
		*base = "HEAD"
	}
	var r *report.Result
	var err error
	if *base != "" {
		r, err = check.RunBase(*root, *base, Version, *newOnly)
	} else {
		r, err = check.Run(*root, Version)
	}
	if err != nil {
		return reportErr(stderr, err)
	}
	if *format == "json" {
		err = report.WriteJSON(stdout, r)
	} else {
		err = report.WriteText(stdout, r)
	}
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	if r.Verdict == report.VerdictFail {
		return exitFail
	}
	return exitOK
}

func cmdObserve(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("observe", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	origin := fs.String("origin", "", "出どころで絞る（spec / telescope / visual）")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	facts, problems, err := check.Observe(*root, Version)
	if err != nil {
		return reportErr(stderr, err)
	}
	if len(problems) > 0 {
		fmt.Fprintf(stderr, "仕様の形の問題が %d 件あります（sdh check で見られます）。読めた範囲の観測事実を出します\n", len(problems))
	}
	enc := json.NewEncoder(stdout)
	enc.SetEscapeHTML(false)
	for _, f := range facts {
		if *origin != "" && f.Content.Evidence.Origin != *origin {
			continue
		}
		if err := enc.Encode(f); err != nil {
			fmt.Fprintln(stderr, err)
			return exitUsage
		}
	}
	return exitOK
}

func reportErr(stderr io.Writer, err error) int {
	if errors.Is(err, spec.ErrNoSpec) {
		fmt.Fprintln(stderr, "spec/ がありません。--root でリポジトリの根を指定してください")
	} else {
		fmt.Fprintln(stderr, err)
	}
	return exitUsage
}

func cmdVisual(args []string, stdout, stderr io.Writer) int {
	if len(args) == 0 || (args[0] != "verify" && args[0] != "plan") {
		fmt.Fprintln(stderr, "使い方: sdh visual verify|plan [--root <パス>] [--format text|json]")
		return exitUsage
	}
	sub := args[0]
	fs := flag.NewFlagSet("visual "+sub, flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	format := fs.String("format", "text", "出力の形（text / json）")
	if err := fs.Parse(args[1:]); err != nil {
		return exitUsage
	}
	if _, err := os.Stat(filepath.Join(*root, "spec")); err != nil {
		return reportErr(stderr, spec.ErrNoSpec)
	}
	if sub == "plan" {
		items, err := check.VisualPlan(*root)
		if err != nil {
			return reportErr(stderr, err)
		}
		if *format == "json" {
			enc := json.NewEncoder(stdout)
			enc.SetIndent("", "  ")
			enc.SetEscapeHTML(false)
			if items == nil {
				items = []visual.PlanItem{}
			}
			_ = enc.Encode(items)
			return exitOK
		}
		if len(items) == 0 {
			fmt.Fprintln(stdout, "目視が要る部分はありません")
		}
		for _, it := range items {
			why := "目視が無い"
			if it.Reason == "stale" {
				why = "目視が古い"
			}
			fmt.Fprintf(stdout, "%s  %s  %s\n", it.File, why, it.Digest)
		}
		return exitOK
	}
	entries := visual.Load(*root)
	bad := 0
	type row struct {
		File   string `json:"file"`
		Status string `json:"status"`
		Reason string `json:"reason,omitempty"`
	}
	var rows []row
	for _, e := range entries {
		if e.Status == visual.StatusInvalid {
			bad++
		}
		if e.Status != visual.StatusOK {
			rows = append(rows, row{File: fmt.Sprintf("%s:%d", e.File, e.Line), Status: e.Status, Reason: e.Reason})
		}
	}
	if *format == "json" {
		if rows == nil {
			rows = []row{}
		}
		enc := json.NewEncoder(stdout)
		enc.SetIndent("", "  ")
		enc.SetEscapeHTML(false)
		_ = enc.Encode(rows)
	} else {
		fmt.Fprintf(stdout, "目視 %d 件：誤り %d 件、古い %d 件\n", len(entries), bad, len(rows)-bad)
		for _, r := range rows {
			label := "古い"
			if r.Status == visual.StatusInvalid {
				label = "誤り"
			}
			fmt.Fprintf(stdout, "[%s] %s  %s\n", label, r.File, r.Reason)
		}
	}
	if bad > 0 {
		return exitFail
	}
	return exitOK
}

// cmdHook は sdh hook：Claude Code のフックから呼ばれ、標準入力の JSON を読んで、許可・拒否を返す。
func cmdHook(args []string, stdout, stderr io.Writer) int {
	if len(args) != 1 || (args[0] != "pre-tool-use" && args[0] != "post-tool-use" && args[0] != "stop") {
		fmt.Fprintln(stderr, "使い方: sdh hook pre-tool-use|post-tool-use|stop（標準入力に Claude Code のフックの JSON）")
		return exitUsage
	}
	var in hook.Input
	if err := json.NewDecoder(os.Stdin).Decode(&in); err != nil {
		fmt.Fprintln(stderr, "フックの入力を読めません:", err)
		return exitOK // 読めないときは止めない（フックの故障で作業を止めないため）。最後の砦は CI
	}
	root := findRoot(in.Cwd)
	if root == "" {
		return exitOK
	}
	enc := json.NewEncoder(stdout)
	enc.SetEscapeHTML(false)
	if args[0] == "pre-tool-use" {
		if d := hook.PreToolUse(root, in, Version); d.Deny != "" {
			hook.Log(root, "PreToolUse", in.ToolName, d.Deny)
			_ = enc.Encode(map[string]any{"hookSpecificOutput": map[string]any{
				"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": d.Deny,
			}})
		}
		return exitOK
	}
	if args[0] == "stop" {
		// 作業の終了時：この作業で新たに生じたエラーが残っていれば、終わらせずに戻す（05）。
		// 2 回目（戻した後）は止めない。止め続けると、AI が終われなくなるため。
		if in.StopHookActive {
			return exitOK
		}
		r, err := check.RunBase(root, "HEAD", Version, true)
		if err != nil {
			return exitOK // git が無い・コミットが無いときは判定しない
		}
		var errs []string
		for _, f := range r.Findings {
			if f.Severity == report.SeverityError {
				errs = append(errs, fmt.Sprintf("%s %s %s", f.Law, firstTrace(f.Trace), f.Message))
			}
		}
		if len(errs) > 0 {
			if len(errs) > 5 {
				errs = append(errs[:5], fmt.Sprintf("ほか %d 件", len(errs)-5))
			}
			reason := "この作業で新たに生じたエラーが残っています（sdh check --new-only）：" + strings.Join(errs, "／")
			hook.Log(root, "Stop", "", reason)
			_ = enc.Encode(map[string]any{"decision": "block", "reason": reason})
		}
		return exitOK
	}
	if d := hook.PostToolUse(root, in, Version); d.Deny != "" {
		hook.Log(root, "PostToolUse", in.ToolName, d.Deny)
		_ = enc.Encode(map[string]any{"decision": "block", "reason": d.Deny})
	}
	return exitOK
}

// findRoot は、dir から上にたどって、spec/ のあるフォルダーを探す。
func findRoot(dir string) string {
	if dir == "" {
		dir, _ = os.Getwd()
	}
	for {
		if st, err := os.Stat(filepath.Join(dir, "spec")); err == nil && st.IsDir() {
			return dir
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return ""
		}
		dir = parent
	}
}

func firstTrace(t []string) string {
	if len(t) == 0 {
		return ""
	}
	return t[0]
}

// cmdImpact は sdh impact：変更要求か仕様の ID から、影響範囲を求める。
func cmdImpact(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("impact", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	format := fs.String("format", "text", "出力の形（text / json）")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	if fs.NArg() != 1 {
		fmt.Fprintln(stderr, "使い方: sdh impact <CHG または ID>")
		return exitUsage
	}
	s, _, err := spec.Load(*root)
	if err != nil {
		return reportErr(stderr, err)
	}
	facts, _, _ := check.Observe(*root, Version)
	r, err := check.Run(*root, Version)
	if err != nil {
		return reportErr(stderr, err)
	}
	res, err := impact.Compute(s, facts, r.Unobserved, fs.Arg(0))
	if err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	if *format == "json" {
		enc := json.NewEncoder(stdout)
		enc.SetIndent("", "  ")
		enc.SetEscapeHTML(false)
		_ = enc.Encode(res)
		return exitOK
	}
	fmt.Fprintf(stdout, "起点：%s\n", strings.Join(res.Origin, "・"))
	section := func(title string, xs []string) {
		fmt.Fprintf(stdout, "%s：\n", title)
		if len(xs) == 0 {
			fmt.Fprintln(stdout, "  （なし）")
		}
		for _, x := range xs {
			fmt.Fprintf(stdout, "  %s\n", x)
		}
	}
	section("影響あり（仕様）", res.Spec)
	section("影響あり（コード）", res.Code)
	section("影響あり（テスト）", res.Tests)
	section("たどれない部分", res.Untraceable)
	for _, n := range res.NonClaims {
		fmt.Fprintf(stdout, "※ %s\n", n)
	}
	return exitOK
}
