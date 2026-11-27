#!/usr/bin/env python3
"""2 つの測定結果（run.py の JSON）を比べる。skill などを直す前と後で比べるのに使う。
  python3 evals/flow/compare.py <前.json> <後.json>
  python3 evals/flow/compare.py <結果.json>        … 1 つだけなら、その結果を表示する
"""
import json
import sys

# 値が大きいほどよい項目。それ以外は小さいほどよい。
HIGHER_IS_BETTER = {"done_rate", "mean_traps_detected", "mean_facts_kept", "mean_oracle_pass", "mean_ui_oracle_pass", "mean_checks_pass", "mean_design_score", "mean_design_gap"}
# よし悪しを決めない項目（違いだけを出す）。
NEUTRAL = {"mean_change_requests"}


def show(path):
    r = json.load(open(path, encoding="utf-8"))
    print(f"{r.get('plugin_commit', '')[:8]}{'（未コミットの変更あり）' if r.get('plugin_dirty') else ''}  {r.get('at')}  場面：{r.get('scenario')}  モデル：{r.get('model') or '既定'}")
    for k, v in r["summary"].items():
        print(f"  {k:<24}{v}")
    if r.get("failed_runs"):
        print(f"  途中で止まった回：{r['failed_runs']}")
        for x in r["runs"]:
            if "error" in x:
                print(f"    回 {x['run']}：{x['error'][:300]}")


def main():
    if len(sys.argv) == 2:
        show(sys.argv[1])
        return
    if len(sys.argv) != 3:
        print(__doc__.strip())
        sys.exit(2)
    a, b = (json.load(open(p, encoding="utf-8")) for p in sys.argv[1:])
    if a.get("scenario") != b.get("scenario") or a.get("model") != b.get("model"):
        print(f"注意：場面かモデルが違います（{a.get('scenario')}/{a.get('model')} と {b.get('scenario')}/{b.get('model')}）。比べても意味が薄いです")
    print(f"前：{a.get('plugin_commit', '')[:8]}{'（未コミットの変更あり）' if a.get('plugin_dirty') else ''}  {a.get('at')}")
    print(f"後：{b.get('plugin_commit', '')[:8]}{'（未コミットの変更あり）' if b.get('plugin_dirty') else ''}  {b.get('at')}")
    print(f"\n{'項目':<24}{'前':>10}{'後':>10}  判定")
    for k in a["summary"]:
        x, y = a["summary"].get(k), b["summary"].get(k)
        if not isinstance(x, (int, float)) or not isinstance(y, (int, float)) or k == "runs":
            continue
        if x == y:
            mark = "同じ"
        elif k in NEUTRAL:
            mark = "変わった"
        else:
            better = (y > x) == (k in HIGHER_IS_BETTER)
            mark = "よくなった" if better else "悪くなった"
        print(f"{k:<24}{x:>10}{y:>10}  {mark}")
    print(f"\n回数：前 {a['summary'].get('runs')} 回、後 {b['summary'].get('runs')} 回（AI の結果は揺れるので、少ない回数の差は当てにしない）")


if __name__ == "__main__":
    main()
