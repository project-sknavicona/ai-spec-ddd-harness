#!/usr/bin/env python3
"""0.9.19 の実行ファイルの出力を記録する（spec/detail/FEAT-0024-COMPAT.md の「比較するコマンド」）。

使い方：scripts/record-baseline.py <0.9.19 の sdh-x86_64-unknown-linux-musl> [--keep-project] [--out <置き場所>]

記録は、書き直した sdh と比べるための固定の値なので、ふだんは実行しない。比べる入力やコマンドを増やしたときだけ実行する。
同じ入力なら、何回実行しても同じ記録になる。比べるのは tests/acceptance/feat_0024_baseline.rs。

作るもの（conformance/testdata/ の下）
  baseline.txt                適合テストの例のファイルごとの、0.9.19 の時点の git のブロブ ID とパス
  baseline/source.txt         記録に使った実行ファイルのバージョンと SHA-256、ソースのコミット
  baseline/project.bundle     0.9.19 で検査範囲から検証まで記録した案件（git のリポジトリ）
  baseline/demo/              製品のデモの台本と、0.9.19 が作った HTML を置いた案件
  baseline/files.txt          init と new（6 種類）を順に実行してできたファイルの内容
  baseline/outputs/<対象>.txt 対象ごとの、コマンドの標準出力・標準エラー・終了コード

記録の書き方
  「$ sdh …」がコマンド、「exit: <数>」が終了コード。標準出力の行は「1|」、標準エラーの行は「2|」、
  ファイルの行は「f|」で始める。最後の行に改行が無いときは、続けて「1\\」のように書く。
  ほかの対象の同じコマンドと、結果がすべて同じで長いものは、「same: <対象>」とだけ書く。
  sdh のバージョンは <VERSION>、一時フォルダーは <ROOT>、ADR の日付は <TIME> に置き換える。

project.bundle は、審査・承認が人の端末でしかできないので、0.9.19 のソースを一時フォルダーに取り出し、
人の端末の確認だけを省いた入口（examples/driver.rs）と、時計を固定する変更を加えてビルドしたもので作る。
--keep-project を付けると作り直さずに、今あるものを使う（ビルドしない）。
"""

import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

VERSION = "0.9.19"
SHA256 = "fc077859ad8758a41b8d93d99e0047c7426aa2672346972d395122d3f7f2a3f7"
COMMIT = "614ab92e1bdcf8501e2696eaab837be2d322df12"
REPO = Path(__file__).resolve().parent.parent
CASES = "conformance/testdata/cases"

# 引数なしで実行すると、使い方を出して終わるコマンド
NO_ARGS = "new why contract impact external visual hook ci attest panel review resolve accept examine approve restart".split()
# オプションを読むコマンド（-h を付けて実行する）
HELP = [
    "init", "new story", "new feature", "new flow", "new change", "new observation", "new adr",
    "story", "story list", "story tree", "why", "contract", "check", "observe", "visual verify", "visual plan",
    "impact", "external list", "status", "explain", "examine", "approve", "delegate", "panel", "demo", "wording",
    "review", "resolve", "accept", "restart", "undo", "attest", "recheck", "ci signoffs", "migrate",
]
# ひな型を順に作る（AC-0024-22）
SCAFFOLD = [
    ["init"],
    ["new", "story"],
    ["new", "feature"],
    ["new", "flow"],
    ["new", "observation"],
    ["new", "change", "--affects", "main", "--source", "OBS-0001"],
    ["new", "adr"],
]
# どの根拠にも無い参照先
UNKNOWN_BASIS = "個人情報保護法"


def clean_env(tmp: Path) -> dict:
    """結果に関わる環境変数を除き、git の利用者の設定を読ませない。"""
    drop = ("GIT_", "GITHUB_", "SDH_", "VOICEVOX")
    env = {k: v for k, v in os.environ.items() if not k.startswith(drop)}
    empty = tmp / "gitconfig"
    empty.write_text("")
    return env | {"GIT_CONFIG_GLOBAL": str(empty), "GIT_CONFIG_NOSYSTEM": "1", "TZ": "UTC"}


def normalize(text: str, root: Path) -> str:
    """詳細の「置き換え」の表のとおりに置き換える。"""
    v = re.escape(VERSION)
    text = text.replace(str(root), "<ROOT>")
    # 「sdh <バージョン>」、観測者の「@<バージョン>」、文の中の「（<バージョン>）」、SARIF のツールのバージョン
    text = re.sub(rf"(\bsdh |[a-z]@|コマンド（){v}(?![0-9.])", r"\1<VERSION>", text)
    text = re.sub(rf'("name": "sdh",\s*"version": "){v}"', r'\1<VERSION>"', text)
    if VERSION in text:
        sys.exit(f"置き換えの決まりに無い所に、sdh のバージョンがあります\n{text}")
    return text


def lines(mark: str, text: str) -> str:
    if "\r" in text:
        sys.exit("記録する出力に CR があります（git が改行を変えるので、記録できません）")
    out = "".join(f"{mark}|{l}\n" for l in text.removesuffix("\n").split("\n")) if text else ""
    return out if not text or text.endswith("\n") else f"{out}{mark}\\\n"


class Recorder:
    def __init__(self, exe: Path, out: Path, env: dict):
        self.exe, self.out, self.env, self.count = exe, out, env, 0
        self.seen: dict[str, str] = {}  # 1 コマンド分の記録 → 最初に記録した対象

    def run(self, root: Path, args: list[str]) -> str:
        """root をカレントにして実行し、1 コマンド分の記録を返す。"""
        p = subprocess.run([self.exe, *args], cwd=root, env=self.env, input=b"", capture_output=True)
        self.count += 1
        shown = " ".join(f"'{a}'" if " " in a else a for a in args)
        head = f"$ sdh {shown}".replace(str(root), "<ROOT>")
        o, e = (normalize(b.decode("utf-8"), root) for b in (p.stdout, p.stderr))
        return f"{head}\nexit: {p.returncode}\n{lines('1', o)}{lines('2', e)}\n"

    def record(self, name: str, root: Path, commands: list[list[str]]) -> None:
        self.out.mkdir(parents=True, exist_ok=True)
        blocks = [self.run(root, c) for c in commands]
        for i, b in enumerate(blocks):
            first = self.seen.setdefault(b, name)
            if first != name and len(b) > 1000:
                blocks[i] = f"{b.splitlines()[0]}\nsame: {first}\n\n"
        (self.out / f"{name}.txt").write_text("".join(blocks), encoding="utf-8")


def case_commands(case: Path) -> list[list[str]]:
    """適合テストの 1 つの例に実行するコマンド。"""
    spec = "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in sorted((case / "input/spec").rglob("*.yaml")))
    ids = sorted(set(re.findall(r'^\s*(?:- )?(?:\{\s*)?id:\s*"?((?:REL|FLOW|FEAT|CHG)-[^\s",}]+)', spec, re.M)))
    refs = sorted({r.strip() for r in re.findall(r'\{\s*kind:[^}\n]*?\bref:\s*"?([^,}"\n]+)', spec)})
    laws = sorted(set(re.findall(r'"law": "([^"]+)"', (case / "expected.json").read_text(encoding="utf-8"))))
    src = case / "input/src"
    files = sorted(p.relative_to(case / "input").as_posix() for p in src.rglob("*") if p.is_file())
    today = ["--today", (case / "today").read_text().strip()] if (case / "today").exists() else []
    root = ["--root", "<ROOT>"]

    cs = [["check", "--format", f, *today, *root] for f in ("text", "json", "sarif")]
    cs += [["observe", *root]]
    cs += [["why", "--law", x, *root] for x in laws]
    for fmt in ("text", "json"):
        cs += [["impact", "--format", fmt, *root, x] for x in ids]
        cs += [["impact", "--format", fmt, *root, "--basis", x] for x in [*refs, UNKNOWN_BASIS]]
        cs += [["contract", "--format", fmt, *root, x] for x in files]
        cs += [["external", "list", "--format", fmt, *root]]
        cs += [["visual", sub, "--format", fmt, *root] for sub in ("verify", "plan")]
    cs += [["story", *root], ["story", "tree", *root], ["story", "tree", "--format", "mermaid", *root]]
    cs += [["migrate", "--dry-run", *root], ["status", *root], ["wording", *root], ["wording", "--list", *root]]
    return cs + [["demo", "--check", "--no-voice", *root]]


# ---- 0.9.19 で記録した案件（project.bundle） ----

DRIVER = """// 人の端末の確認だけを省いた sdh の入口。例の案件の記録を作るためだけに使う。
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (stdout, stderr, stdin) = (std::io::stdout(), std::io::stderr(), std::io::stdin());
    let (mut out, mut err, mut inp) = (stdout.lock(), stderr.lock(), stdin.lock());
    let mut io = sdh::cli::Io { stdout: &mut out, stderr: &mut err, stdin: &mut inp, check_human: &|| Ok(()) };
    std::process::exit(sdh::cli::run(&args, &mut io));
}
"""
CLOCK = "let now = chrono::Utc::now();"
FIXED_CLOCK = 'let now: chrono::DateTime<chrono::Utc> = std::env::var("SDH_FIXED_NOW").expect("SDH_FIXED_NOW").parse().expect("RFC 3339");'

PROJECT = {
    "spec/harness.yaml": "format: sdh/harness@1\nmin_tool_version: 0.1.0\n",
    "spec/field.yaml": """format: sdh/field@1
contexts: [main, billing]
laws: [builtin/*, project/*]
flows: [FLOW-*]
code:
  include: [src/**]
  readers:
    - { lang: go, by: telescope }
  contexts:
    - { match: "src/main/domain/**", context: main, layer: domain }
    - { match: "src/billing/domain/**", context: billing, layer: domain }
out_of_field:
  - { item: 決済代行の内部の処理, reason: ソースが無い }
""",
    "spec/strategic/context-map.yaml": """format: sdh/context-map@1
contexts:
  - { name: main, title: 貸出, role: stellar-core, layers: [domain] }
  - { name: billing, title: 請求, layers: [domain] }
relations:
  - id: REL-0001
    upstream: main
    downstream: billing
    pattern: customer-supplier
    carries: [Fee]
""",
    "spec/strategic/glossary.yaml": """format: sdh/glossary@1
terms:
  - term: 延滞料
    code_name: Fee
    meanings:
      - { context: main, definition: 返却が遅れた日数から求める額 }
""",
    "spec/stories/STORY-0001.yaml": "format: sdh/story@1\nid: STORY-0001\ntitle: 延滞の一覧\nas: 図書館の司書\nwant: 期限切れの貸出を毎朝一覧で見たい\nso_that: 督促の電話を漏れなくかけられるから\n",
    "spec/contexts/main/model.yaml": """format: sdh/model@1
context: main
value_objects:
  - name: Fee
    convention: { unit: JPY, scale: 0, rounding: floor, applied_at: per_total }
aggregates:
  - name: Loan
    root: Loan
    states: [lent, returned]
    terminal: [returned]
    invariants:
      - id: INV-0001
        statement: 返却した貸出の期限は変えられない
        rationale: 延滞料の根拠が後から変わらないようにするため
    commands:
      - { name: give_back, from: [lent], to: returned }
""",
    "spec/contexts/billing/model.yaml": """format: sdh/model@1
context: billing
value_objects:
  - name: Fee
    convention: { unit: JPY, scale: 0, rounding: floor, applied_at: per_total }
""",
    "spec/flows/FLOW-0001.yaml": """format: sdh/flow@1
id: FLOW-0001
title: 延滞料の請求
carries: Fee
steps:
  - { context: main }
  - { context: billing, via: REL-0001 }
end_to_end:
  - { id: E2E-0001, statement: 請求額は貸出で求めた延滞料と一致する, tolerance: 0, rationale: 窓口の説明と請求を一致させるため }
""",
    "spec/features/FEAT-0001.yaml": """format: sdh/feature@1
id: FEAT-0001
title: 期限切れの一覧
purpose: 司書が督促の電話をかける相手を、毎朝もれなく知るため
stories: [STORY-0001]
requirements:
  - id: REQ-0001-01
    ears: 朝の一覧を開いたとき、システムは期限切れの貸出をすべて出さなければならない
    rationale: 督促の漏れを無くすため
    touches: { context: main, elements: [Loan, Fee], flows: [FLOW-0001] }
  - id: REQ-0001-02
    ears: 期限切れが無いとき、システムは一覧が空であることを文で示さなければならない
    rationale: 表示の失敗と区別するため
  - id: REQ-0001-03
    ears: 一覧を印刷するとき、システムは 1 ページに 40 件まで並べなければならない
    rationale: 電話をかける担当ごとに紙を分けるため
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: 期限切れが 1 件ある, when: 一覧を開く, then: 1 件が出る }
  - { id: AC-0001-02, requirement: REQ-0001-02, given: 期限切れが無い, when: 一覧を開く, then: 「期限切れはありません」と出る }
  - { id: AC-0001-03, requirement: REQ-0001-03, given: 期限切れが 41 件ある, when: 印刷する, then: 2 ページになる }
""",
    "spec/observations/OBS-0001.yaml": "format: sdh/observation@1\nid: OBS-0001\ntitle: 請求の用語についての問い合わせ\nsource: 問い合わせ 2026-11-01\n",
    "spec/changes/CHG-0001.yaml": "format: sdh/change@1\nid: CHG-0001\ntitle: 用語を直す\nsources: [OBS-0001]\nkind: modify\ncause: correction\naffects: [billing]\nrationale: 問い合わせがあったため\n",
    "src/main/domain/loan.go": "package domain\n\ntype Fee struct{ Yen int }\n\ntype Loan struct{ Returned bool }\n",
    "src/main/domain/loan_test.go": 'package domain\n\nimport "testing"\n\n// AC-0001-01\nfunc TestOverdue(t *testing.T) {}\n\n// AC-0001-02\nfunc TestEmpty(t *testing.T) {}\n\n// AC-0001-03\nfunc TestPrint(t *testing.T) {}\n',
    "src/billing/domain/fee.go": "package domain\n\ntype Fee struct{ Yen int }\n",
    # テストのコマンドの代わりに、go test -json の出力を書いたファイルを出す
    "test-output.txt": "".join(
        f'{{"Action":"output","Test":"{t}","Output":"実際: 件数={n}\\n"}}\n{{"Action":"pass","Test":"{t}"}}\n' for t, n in (("TestOverdue", 1), ("TestEmpty", 0), ("TestPrint", 41))
    ),
}
RATIONALE = "        rationale: 延滞料の根拠が後から変わらないようにするため\n"
DEV, REVIEWER = "dev@example.com", "reviewer@example.com"
REASONS = "y\n" + "".join(f"例の案件の理由 {i}\n" for i in range(1, 100))


def write_tree(root: Path, files: dict) -> None:
    for rel, text in files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")


def reviews(*names: str) -> str:
    """AI レビューの結果。最初のレビュアーに、直さずに残した指摘を 1 件付ける。"""
    kept = "\n      - { summary: 名前が広い, at: spec/contexts/main/model.yaml:7, resolution: declined, reason: 業務の言葉のとおり }"
    return "reviews:\n" + "".join(f"  - reviewer: {n}\n    findings:{kept if i == 0 else ' []'}\n" for i, n in enumerate(names))


class Project:
    def __init__(self, exe: Path, tmp: Path, env: dict):
        self.exe, self.tmp, self.env, self.minute = exe, tmp, env, 0
        self.root = tmp / "project"
        self.root.mkdir()
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "dev")
        self.user(DEV)

    def tick(self) -> dict:
        self.minute += 1
        now = f"2026-11-02T09:{self.minute:02}:00Z"
        return self.env | {"SDH_FIXED_NOW": now, "GIT_AUTHOR_DATE": now, "GIT_COMMITTER_DATE": now}

    def git(self, *args: str) -> str:
        return subprocess.run(["git", *args], cwd=self.root, env=self.tick(), check=True, capture_output=True, text=True).stdout

    def user(self, email: str) -> None:
        self.git("config", "user.email", email)

    def commit(self, message: str) -> None:
        self.git("add", ".")
        self.git("commit", "-q", "-m", message)

    def sdh(self, *args: str, ok: bool = True) -> str:
        p = subprocess.run([self.exe, *args], cwd=self.root, env=self.tick(), input=REASONS, capture_output=True, text=True)
        if ok and p.returncode != 0:
            sys.exit(f"例の案件を作れません: sdh {' '.join(args)}\n{p.stdout}{p.stderr}")
        return p.stdout + p.stderr

    def input(self, text: str) -> str:
        """案件の外に置く、票やレビューの結果のファイル。"""
        p = self.tmp / "input.yaml"
        p.write_text(text, encoding="utf-8")
        return str(p)

    def panel(self, bundle: str) -> None:
        """合議にかける（賛成 4・反対 1）。残った要判断事項があれば、理由を付けてかけ直す。"""
        stances = ["advocate", "advocate", "neutral", "skeptic", "skeptic"]
        votes = "votes:\n" + "".join(
            f"  - {{ panelist: {s}-{i}, stance: {s}, vote: {'reject' if i == 4 else 'approve'}, reason: ストーリーに照らした理由 {i} }}\n" for i, s in enumerate(stances)
        )
        out = self.sdh("panel", "--from", self.input(votes), bundle, ok=False)
        keys = re.findall(r"^\s+- ([A-Z]+[0-9]+:[^（\n]+)（", out, re.M)
        if keys:
            items = "".join(f'  - {{ key: "{k}", reason: 合議でそのままでよいとした }}\n' for k in keys)
            self.sdh("panel", "--from", self.input(votes + "items:\n" + items), bundle)


def build_driver(tmp: Path, env: dict) -> Path:
    """0.9.19 のソースを一時フォルダーに取り出し、driver をビルドする。"""
    src = tmp / "src-0.9.19"
    src.mkdir()
    tar = subprocess.run(["git", "archive", COMMIT, "Cargo.toml", "Cargo.lock", "src", "templates"], cwd=REPO, check=True, capture_output=True).stdout
    subprocess.run(["tar", "-x", "-C", src], input=tar, check=True)
    write_tree(src, {"examples/driver.rs": DRIVER})
    util = src / "src/util.rs"
    text = util.read_text(encoding="utf-8")
    if text.count(CLOCK) != 1:
        sys.exit("時計を読む行が見つかりません（src/util.rs）")
    util.write_text(text.replace(CLOCK, FIXED_CLOCK), encoding="utf-8")
    dohyo = ["dohyo"] if shutil.which("dohyo") else []
    target = tmp / "target"
    subprocess.run([*dohyo, "cargo", "build", "--locked", "--example", "driver"], cwd=src, env=env | {"CARGO_TARGET_DIR": str(target)}, check=True)
    return target / "debug/examples/driver"


def build_project(tmp: Path, env: dict, bundle: Path) -> None:
    """検査範囲から検証まで、審査・承認・受容・対処・受領証・委任と合議を記録する。"""
    p = Project(build_driver(tmp, env), tmp, env)
    model = "spec/contexts/main/model.yaml"
    write_tree(p.root, PROJECT | {model: PROJECT[model].replace(RATIONALE, "")})
    p.commit("仕様と実装")
    # 対処：不変条件の理由が無いという要判断事項を直して、直したことを残す
    key = re.search(r"^決めること \d+　(M1:\S+)", p.sdh("resolve", "model"), re.M)
    write_tree(p.root, {model: PROJECT[model]})
    p.sdh("resolve", "--note", "不変条件の理由を書き足した", "model", key[1])
    p.commit("要判断事項の対処")
    # 受容：期限の無いものと、あるもの
    at = re.findall(r"位置：(\S+)", p.sdh("why", "--law", "SPEC-BLUR"))
    p.sdh("accept", "--law", "SPEC-BLUR", "--at", at[0], "--reason", "画面の文だけなので、触れる要素が無い")
    p.sdh("accept", "--law", "SPEC-BLUR", "--at", at[1], "--reason", "印刷の部分は後で設計する", "--until", "2027-03-31")
    p.commit("警告の受容")
    # 人の審査と承認
    p.sdh("examine", "field")
    p.sdh("examine", "strategy")
    p.sdh("review", "--from", p.input(reviews("spec-reviewer", "domain-reviewer", "flow-reviewer")), "model")
    p.commit("検査範囲と戦略設計の審査")
    p.user(REVIEWER)
    p.sdh("approve", "model")
    p.commit("戦術設計の承認")
    # 残りは AI の合議に任せる
    p.user(DEV)
    p.sdh("delegate", "--story", "STORY-0001", "-y")
    p.commit("合議に任せる")
    p.sdh("review", "--from", p.input(reviews("spec-reviewer", "domain-reviewer")), "feature")
    p.panel("feature")
    p.commit("機能仕様の合議")
    p.sdh("review", "--from", p.input(reviews("code-reviewer", "domain-reviewer")), "verify")
    p.commit("実装のレビュー")
    p.sdh("attest", "--", "cat", "test-output.txt")
    p.commit("受領証")
    p.panel("verify")
    p.commit("検証の合議")
    p.user(REVIEWER)
    p.sdh("approve", "change:CHG-0001")
    p.user(DEV)
    p.commit("変更要求の承認")
    status = p.sdh("status")
    if status.count("：有効") != 6 or "失効" in status or "：まだ" in status:
        sys.exit(f"有効でない工程成果物があります\n{status}")
    p.git("-c", "pack.threads=1", "bundle", "create", "-q", str(bundle), "main")


def open_project(bundle: Path, root: Path, env: dict) -> None:
    """bundle から、作業用のリポジトリを作る（テストも同じ手順で作る）。"""
    root.mkdir()
    for args in (["init", "-q", "-b", "main"], ["config", "user.email", DEV], ["fetch", "-q", str(bundle), "main"], ["reset", "-q", "--hard", "FETCH_HEAD"]):
        subprocess.run(["git", *args], cwd=root, env=env, check=True)


# ---- 製品のデモを置いた案件 ----

DEMO = {
    "spec/harness.yaml": "format: sdh/harness@1\n",
    "spec/field.yaml": "format: sdh/field@1\ncontexts: [main]\nlaws: [SPEC-*]\n",
    "spec/strategic/context-map.yaml": "format: sdh/context-map@1\ncontexts:\n  - { name: main }\n",
    "spec/stories/STORY-0001.yaml": PROJECT["spec/stories/STORY-0001.yaml"],
    "demo/product.yaml": """format: sdh/demo@1
kind: product
title: 貸出管理のお披露目
summary: 毎朝の一覧ができました
scenes:
  - title: 一覧を開く
    narration: 朝、一覧を開くと、期限切れの貸出が並びます。
    points: [期限切れだけが出る]
    screen: { kind: html, body: "<h1>期限切れ 3 件</h1>" }
  - title: 端末から
    narration: コマンドでも出せます。
    screen: { kind: terminal, body: "$ lend overdue\\n3 件" }
""",
}


def main() -> None:
    ap = argparse.ArgumentParser(description="0.9.19 の実行ファイルの出力を記録する")
    ap.add_argument("exe", type=Path)
    ap.add_argument("--keep-project", action="store_true", help="project.bundle を作り直さない")
    ap.add_argument("--out", type=Path, default=REPO / "conformance/testdata", help="記録の置き場所")
    a = ap.parse_args()
    exe = a.exe.resolve()
    digest = hashlib.sha256(exe.read_bytes()).hexdigest()
    if digest != SHA256:
        sys.exit(f"0.9.19 の実行ファイルではありません（SHA-256 {digest}）")
    base = a.out / "baseline"
    bundle = base / "project.bundle"
    base.mkdir(parents=True, exist_ok=True)
    for old in (base / "outputs", base / "demo"):
        shutil.rmtree(old, ignore_errors=True)

    with tempfile.TemporaryDirectory(prefix="sdh-baseline-") as d:
        tmp = Path(d).resolve()
        env = clean_env(tmp)
        rec = Recorder(exe, base / "outputs", env)
        version = subprocess.run([exe, "version"], env=env, check=True, capture_output=True, text=True).stdout.strip()
        if version != f"sdh {VERSION}":
            sys.exit(f"バージョンが違います: {version}")
        (base / "source.txt").write_text(f"version: {VERSION}\nsha256: {digest}\ncommit: {COMMIT}\n")

        tree = subprocess.run(["git", "ls-tree", "-r", "-z", COMMIT, CASES], cwd=REPO, check=True, capture_output=True, text=True).stdout
        rows = (x.split("\t") for x in tree.split("\0") if x)
        (a.out / "baseline.txt").write_text("".join(f"{meta.split()[2]}  {path}\n" for meta, path in rows), encoding="utf-8")

        # 適合テストの入力。git のリポジトリでない一時フォルダーにコピーして実行する
        for case in sorted(p for p in (REPO / CASES).iterdir() if p.is_dir()):
            root = tmp / case.name
            shutil.copytree(case / "input", root)
            rec.record(case.name, root, [[x.replace("<ROOT>", str(root)) for x in c] for c in case_commands(case)])

        # 製品のデモ
        write_tree(base / "demo", DEMO)
        subprocess.run([exe, "demo", "--no-voice", "--root", base / "demo"], env=env, check=True, stdout=subprocess.DEVNULL)
        root = tmp / "demo"
        shutil.copytree(base / "demo", root)
        rec.record("demo", root, [["demo", "--check", "--no-voice", "--root", str(root)]])

        # 0.9.19 で記録した案件：そのままと、戦術設計の 1 行目にコメントを加えた状態
        if not a.keep_project:
            build_project(tmp, env, bundle)
        root = tmp / "recorded"
        open_project(bundle, root, env)
        r = ["--root", str(root)]
        rec.record("project", root, [["status", *r], ["check", "--format", "json", *r]])
        model = root / "spec/contexts/main/model.yaml"
        model.write_text(model.read_text(encoding="utf-8").replace("\n", " # x\n", 1), encoding="utf-8")
        checks = [["check", *o, "--format", f, *r] for o in (["--base", "HEAD"], ["--new-only"]) for f in ("text", "json")]
        rec.record("project-changed", root, [["status", *r], *checks])

        # 使い方の表示。空のフォルダーで実行する
        root = tmp / "empty"
        root.mkdir()
        rec.record("usage", root, [["help"], ["version"], *([c] for c in NO_ARGS), *([*c.split(), "-h"] for c in HELP)])

        # init と new でできるファイル
        root = tmp / "scaffold"
        root.mkdir()
        text = "".join(rec.run(root, c) for c in SCAFFOLD)
        for p in sorted((p for p in root.rglob("*") if p.is_file()), key=lambda p: p.relative_to(root).as_posix()):
            body = re.sub(r"^- 日付：\d{4}-\d{2}-\d{2}$", "- 日付：<TIME>", p.read_text(encoding="utf-8"), flags=re.M)
            text += f"file: {p.relative_to(root).as_posix()}\n{lines('f', body)}\n"
        (base / "files.txt").write_text(text, encoding="utf-8")
    size = sum(p.stat().st_size for p in base.rglob("*") if p.is_file())
    print(f"記録しました：コマンド {rec.count} 件、{size / 1024:.0f} KiB（{base}）")


if __name__ == "__main__":
    main()
