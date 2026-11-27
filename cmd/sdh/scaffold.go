package main

import (
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/check"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// ひな型は、作った直後に sdh check が通る形にする（02 の「ID の規則」）。書く途中の項目は「（書く）」としておく。

var initFiles = map[string]string{
	"spec/harness.yaml": "format: sdh/harness@1\nmin_tool_version: 0.1.0\n",
	"spec/field.yaml": `format: sdh/field@1
contexts: [main]          # 判定で見るコンテキスト
laws: [builtin/*, project/*]
flows: [FLOW-*]
# code:
#   include: [src/**]
#   readers:
#     - { lang: go, by: telescope }
#   contexts:
#     - { match: "src/main/domain/**", context: main, layer: domain }
`,
	"spec/strategic/context-map.yaml": `format: sdh/context-map@1
contexts:
  - name: main
    title: （コンテキストの名前を書く）
    # status: live            # 本番で動き出したら書く（書く途中・承認済みは、道具が審査・承認の記録から決める）
`,
}

func cmdInit(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("init", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	if _, err := os.Stat(filepath.Join(*root, "spec")); err == nil {
		fmt.Fprintln(stderr, "spec/ はもうあります。上書きしません")
		return exitUsage
	}
	names := make([]string, 0, len(initFiles))
	for n := range initFiles {
		names = append(names, n)
	}
	sort.Strings(names)
	for _, n := range names {
		if err := writeNew(*root, n, initFiles[n]); err != nil {
			fmt.Fprintln(stderr, err)
			return exitUsage
		}
		fmt.Fprintln(stdout, "作りました："+n)
	}
	return exitOK
}

func writeNew(root, rel, content string) error {
	abs := filepath.Join(root, filepath.FromSlash(rel))
	if _, err := os.Stat(abs); err == nil {
		return fmt.Errorf("%s はもうあります", rel)
	}
	if err := os.MkdirAll(filepath.Dir(abs), 0o755); err != nil {
		return err
	}
	return os.WriteFile(abs, []byte(content), 0o644)
}

// nextID は、ID の種類ごとに、使われていない次の番号を返す。消した ID も再利用しないよう、
// 今の仕様にある番号の最大の次を使う（廃止は消さずに deprecated にする決まりなので、最大は残っている）。
func nextID(s *spec.Spec, prefix string) string {
	re := regexp.MustCompile(`^` + prefix + `-([0-9]{4,})$`)
	max := 0
	for id := range s.IDPos {
		if m := re.FindStringSubmatch(id); m != nil {
			if n, _ := strconv.Atoi(m[1]); n > max {
				max = n
			}
		}
	}
	// ADR は Markdown なので、ファイル名から数える
	if prefix == "ADR" {
		ms, _ := filepath.Glob(filepath.Join(s.Root, "spec", "decisions", "ADR-*.md"))
		for _, m := range ms {
			if n, err := strconv.Atoi(strings.TrimSuffix(strings.TrimPrefix(filepath.Base(m), "ADR-"), ".md")); err == nil && n > max {
				max = n
			}
		}
	}
	return fmt.Sprintf("%s-%04d", prefix, max+1)
}

func cmdNew(args []string, stdout, stderr io.Writer) int {
	if len(args) == 0 {
		fmt.Fprintln(stderr, "使い方: sdh new feature|flow|change|observation|adr [オプション]")
		return exitUsage
	}
	kind := args[0]
	fs := flag.NewFlagSet("new "+kind, flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	affects := fs.String("affects", "", "変更要求が影響する要素（コンマ区切り。change のとき必須）")
	source := fs.String("source", "", "変更要求の出典（観測記録の ID か課題の番号。change のとき必須）")
	if err := fs.Parse(args[1:]); err != nil {
		return exitUsage
	}
	s, _, err := spec.Load(*root)
	if err != nil {
		return reportErr(stderr, err)
	}
	var rel, content string
	switch kind {
	case "feature":
		id := nextID(s, "FEAT")
		num := strings.TrimPrefix(id, "FEAT-")
		rel = "spec/features/" + id + ".yaml"
		content = fmt.Sprintf(`format: sdh/feature@1
id: %s
title: （機能の名前を書く）
requirements:
  - id: REQ-%s-01
    ears: （〜とき、システムは〜しなければならない）
    rationale: （なぜ要るかを書く）
    # touches:                 # 触れる要素を書くと、ピンぼけ（SPEC-BLUR）の警告が消える
    #   context: …
    #   elements: […]
    #   flows: […]
acceptance:
  - id: AC-%s-01
    requirement: REQ-%s-01
    given: （前提を書く）
    when: （操作を書く）
    then: （結果を書く）
`, id, num, num, num)
	case "flow":
		id := nextID(s, "FLOW")
		ctx, vo := "main", "Money"
		if s.ContextMap != nil && len(s.ContextMap.Value.Contexts) > 0 {
			ctx = s.ContextMap.Value.Contexts[0].Name
		}
		for _, m := range s.Models {
			if len(m.Value.ValueObjects) > 0 {
				vo = m.Value.ValueObjects[0].Name
				break
			}
		}
		rel = "spec/flows/" + id + ".yaml"
		content = fmt.Sprintf(`format: sdh/flow@1
id: %s
title: （流れの名前を書く）
carries: %s               # 流れが運ぶ値オブジェクト
steps:
  - context: %s
  # - context: …
  #   via: REL-…            # 前のステップから来る関係
# end_to_end:               # 通しの約束（必ず聞く）
#   - id: E2E-…
#     statement: …
#     tolerance: 0
#     rationale: …
`, id, vo, ctx)
	case "change":
		if *affects == "" || *source == "" {
			fmt.Fprintln(stderr, "sdh new change には --affects（影響する要素）と --source（出典）が要ります")
			return exitUsage
		}
		id := nextID(s, "CHG")
		rel = "spec/changes/" + id + ".yaml"
		var items []string
		for _, a := range strings.Split(*affects, ",") {
			items = append(items, strings.TrimSpace(a))
		}
		content = fmt.Sprintf("format: sdh/change@1\nid: %s\ntitle: （変更の名前を書く）\nsources: [%s]\nkind: modify              # add / modify / shrink / remove\naffects: [%s]\nrationale: （なぜ変えるかを書く）\n", id, *source, strings.Join(items, ", "))
	case "observation":
		id := nextID(s, "OBS")
		rel = "spec/observations/" + id + ".yaml"
		content = fmt.Sprintf("format: sdh/observation@1\nid: %s\ntitle: （分かったことを書く）\nsource: （出典：障害・問い合わせ・計測と日付）\nrelates_to: []\n", id)
	case "adr":
		id := nextID(s, "ADR")
		rel = "spec/decisions/" + id + ".md"
		content = fmt.Sprintf("# %s （判断の名前）\n\n- 日付：%s\n\n## 背景\n\n## 選んだもの\n\n## 選ばなかったもの\n\n## 結果\n", id, time.Now().Format("2006-01-02"))
	default:
		fmt.Fprintf(stderr, "知らない種類です: %s（feature・flow・change・observation・adr）\n", kind)
		return exitUsage
	}
	if err := writeNew(*root, rel, content); err != nil {
		fmt.Fprintln(stderr, err)
		return exitUsage
	}
	fmt.Fprintln(stdout, "作りました："+rel)
	return exitOK
}

// cmdExplain は sdh explain：指摘の根拠の鎖（観測事実 → ソースの位置、仕様の位置）を出す。
func cmdExplain(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("explain", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	law := fs.String("law", "", "法則の ID")
	at := fs.String("at", "", "指摘の位置（sdh check の結果の位置）")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	if *law == "" {
		fmt.Fprintln(stderr, "使い方: sdh explain --law <法則> [--at <位置>]")
		return exitUsage
	}
	r, err := check.Run(*root, Version)
	if err != nil {
		return reportErr(stderr, err)
	}
	facts, _, _ := check.Observe(*root, Version)
	byID := map[string]int{}
	for i, f := range facts {
		byID[f.ID] = i
	}
	n := 0
	for _, f := range r.Findings {
		if f.Law != *law || (*at != "" && first(f.Trace) != *at) {
			continue
		}
		n++
		fmt.Fprintf(stdout, "[%s] %s（%s、主張の強さ：%s）\n", f.Law, f.Message, f.Gap, f.Strength)
		if f.Counterexample != nil {
			fmt.Fprintf(stdout, "  反例：%v\n", f.Counterexample)
		}
		for _, id := range f.Facts {
			if i, ok := byID[id]; ok {
				x := facts[i]
				fmt.Fprintf(stdout, "  観測事実 %s：%s %s %s %v\n    出どころ：%s（%s、%s）\n", id, x.Kind, x.Subject, x.Predicate, x.Content.Value,
					x.Content.Evidence.Source, x.Content.Evidence.Origin, x.Content.Evidence.Observer)
			} else {
				fmt.Fprintf(stdout, "  観測事実 %s\n", id)
			}
		}
		for _, t := range f.Trace {
			fmt.Fprintf(stdout, "  位置：%s\n", t)
		}
	}
	if n == 0 {
		fmt.Fprintln(stderr, "その法則と位置の指摘はありません")
		return exitFail
	}
	return exitOK
}
