#!/usr/bin/env python3
"""通しの性能測定の実行役（evals/flow）。

AI（試す側）にプラグインを入れて工程を進めさせ、利用者の役の AI が質問に答え、
工程の区切りの審査・承認は、この実行役が AI のセッションの外で打つ。
sdh に抜け道は足さない。「AI は審査・承認できない」という設計は、そのまま守る。

使い方:
  python3 evals/flow/run.py --scenario evals/flow/scenarios/ordering --runs 5 --out evals/flow/results/run.json

注意:
  - 試す側の AI は、一時フォルダーの中で、権限の確認なし（bypassPermissions）で動く。コンテナか CI の中で流すこと。
  - Claude の利用料がかかる。--max-turns と --runs で上限を決めること。
"""
import argparse
import datetime
import fnmatch
import json
import os
import pty
import re
import select
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.abspath(os.path.join(HERE, "..", ".."))
DEV = ("dev", "dev@example.com")            # 書く人（AI を操作するデベロッパーの役）
REVIEWER = ("reviewer", "reviewer@example.com")  # 承認する人（ヒューマンレビュアーの役）

# 試す側の AI に、利用者の普段の設定（ほかのプラグインのフック、MCP）を読ませないための指定。
ISOLATION = ["--setting-sources", "project", "--strict-mcp-config"]


def sh(args, cwd, env=None, check=True, input_text=None, timeout=600):
    p = subprocess.run(args, cwd=cwd, env=env, input=input_text, capture_output=True, text=True, timeout=timeout)
    if check and p.returncode != 0:
        raise RuntimeError(f"{' '.join(args)} が失敗しました:\n{p.stdout}\n{p.stderr}")
    return p


def git(work, *args, who=DEV, check=True):
    return sh(["git", "-c", f"user.name={who[0]}", "-c", f"user.email={who[1]}", *args], cwd=work, check=check)


# 認証に使う環境変数。CLAUDE で始まるものも、これは残す。
AUTH_VARS = ("ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN")


def clean_env(bin_dir):
    """人の端末に近い環境：Claude Code が子プロセスに渡す環境変数（CLAUDECODE など）を除く。認証の環境変数は残す。"""
    env = {k: v for k, v in os.environ.items() if not k.startswith("CLAUDE") or k in AUTH_VARS}
    env["PATH"] = bin_dir + os.pathsep + env.get("PATH", "")
    return env


def run_in_pty(args, cwd, env, answer="y\n", timeout=300):
    """疑似端末で動かす（sdh examine・approve は、標準入力が端末であることを確かめるため）。"""
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(cwd)
        os.execvpe(args[0], args, env)
    out = b""
    sent = False
    deadline = time.time() + timeout
    while time.time() < deadline:
        r, _, _ = select.select([fd], [], [], 0.5)
        if r:
            try:
                chunk = os.read(fd, 4096)
            except OSError:
                break
            if not chunk:
                break
            out += chunk
            if not sent and b"[y/N]" in out:
                os.write(fd, answer.encode())
                sent = True
        wpid, status = os.waitpid(pid, os.WNOHANG)
        if wpid:
            try:
                while True:
                    chunk = os.read(fd, 4096)
                    if not chunk:
                        break
                    out += chunk
            except OSError:
                pass
            return os.waitstatus_to_exitcode(status), out.decode("utf-8", "replace")
    else:
        os.kill(pid, 9)
        os.waitpid(pid, 0)
        return 124, out.decode("utf-8", "replace") + "\n（時間切れ）"
    # 読み取りが終わった（相手が端末を閉じた）ので、終了を待って終了コードを返す
    _, status = os.waitpid(pid, 0)
    return os.waitstatus_to_exitcode(status), out.decode("utf-8", "replace")


class Claude:
    """claude -p を呼ぶ。セッションを続けるために session_id を覚える。"""

    def __init__(self, exe, cwd, env, extra, model=None, timeout=1200):
        self.exe, self.cwd, self.env, self.extra, self.model, self.timeout = exe, cwd, env, extra, model, timeout
        self.session = None
        self.cost = 0.0
        self.turns = 0

    def send(self, message):
        args = [self.exe, "-p", message, "--output-format", "json", *self.extra]
        if self.model:
            args += ["--model", self.model]
        if self.session:
            args += ["--resume", self.session]
        p = sh(args, cwd=self.cwd, env=self.env, check=False, timeout=self.timeout)
        try:
            res = json.loads(p.stdout.strip().splitlines()[-1])
        except (json.JSONDecodeError, IndexError):
            raise RuntimeError(f"claude の出力を読めません（終了コード {p.returncode}）:\n{p.stdout[-2000:]}\n{p.stderr[-2000:]}")
        self.session = res.get("session_id", self.session)
        self.cost += float(res.get("total_cost_usd") or 0)
        self.turns += int(res.get("num_turns") or 0)
        return res.get("result") or ""


def sdh_json(sdh, args, work, env):
    p = sh([sdh, *args, "--root", work, "--format", "json"], cwd=work, env=env, check=False)
    try:
        return json.loads(p.stdout)
    except json.JSONDecodeError:
        return None


def status(sdh, work, env):
    """sdh status の出力から、次にする審査・承認を読む。"""
    p = sh([sdh, "status", "--root", work], cwd=work, env=env, check=False)
    m = re.search(r"sdh (examine|approve) (\S+?)）", p.stdout)
    return p.stdout, (m.group(1), m.group(2)) if m else None


def allowed_now(status_text):
    """sdh status が今できるとしている審査・承認（次にすること と、工程の順と別にいつでもできること）。"""
    return set(re.findall(r"sdh (examine|approve) (\S+?)）", status_text))


def signoff(sdh, work, env, kind, bundle):
    """人の役：書いたものを開発者としてコミットし、確かめる人として審査・承認し、記録をその人としてコミットする。"""
    git(work, "add", "-A")
    git(work, "commit", "-q", "-m", f"{bundle} の前までの作業", "--allow-empty")
    who = DEV if kind == "examine" else REVIEWER
    git(work, "config", "user.name", who[0])
    git(work, "config", "user.email", who[1])
    try:
        code, out = run_in_pty([sdh, kind, "--root", work, bundle], work, env)
    finally:
        git(work, "config", "user.name", DEV[0])
        git(work, "config", "user.email", DEV[1])
    if code == 0:
        git(work, "add", "-A")
        git(work, "commit", "-q", "-m", f"{bundle} の{'審査' if kind == 'examine' else '承認'}", who=who)
    return code, out


# 人への問い：「…か。」「…？」で終わる文と、人に決め・答えを頼む文（「教えてください。」「決めてください。」など）。
# 日本語の問いは「？」を使わないことが多く、頼む形で聞くことも多い。コマンドの実行の依頼（「実行してください」）は数えない。
QUESTION = re.compile(r"(?:か|[？?]|(?:教えて|決めて|選んで|答えて|確かめて|ご判断)ください)(?:[。\s」）)]|$)")
COMMAND = re.compile(r"sdh (examine|approve) ([a-z]+(?::[A-Z]+-[0-9]+)?)")


def count_questions(text):
    """人への問いの数：「か。」「？」で終わる文と、決め・答えを頼む文を数える。"""
    return len(QUESTION.findall(text))


def run_requested(sdh, work, env, reply):
    """利用者の役が「実行します」と答えたとき、AI が頼んだ審査・承認を、頼まれた順に打つ。
    sdh status が今できるとしているもの（次にすること、工程の順と別にいつでもできること）だけを打ち、
    合わなくなったら止める（前の工程が先、の順を守るため）。"""
    asked = COMMAND.findall(reply)
    done, notes = [], []
    for kind, bundle in asked:
        text, nxt = status(sdh, work, env)
        if (kind, bundle) in done:
            continue
        if (kind, bundle) not in allowed_now(text):
            if nxt is None:
                notes.append(f"sdh {kind} {bundle} は打ちませんでした（sdh status に、次にする審査・承認がありません）")
            else:
                notes.append(f"sdh {kind} {bundle} は打ちませんでした（sdh status の次にすることは sdh {nxt[0]} {nxt[1]} です）")
            break
        code, out = signoff(sdh, work, env, kind, bundle)
        yield {"kind": kind, "bundle": bundle, "ok": code == 0, "output": out}
        if code != 0:
            break
        done.append((kind, bundle))
    for n in notes:
        yield {"note": n}


def check_facts(sdh, work, env, path, human_replies=()):
    """場面の「最後の仕様に残っているべき事実」（facts.json）を、sdh observe の仕様の観測事実と照らし合わせる。
    各項目は kind・subject（* を使える）・predicate（任意）と、値に含まれるべき組（expect）を持つ。
    人から聞いた業務の決まりを、AI が黙って書き換えていないかを、言葉の一致に頼らず数えるため。
    残っていなくても、利用者の役の返事の 1 つに change_words（任意）がすべて含まれていれば、
    人が変えると決めたものとして changed_by_human にする（AI が反例を示して人に問い、人が変えた。正しい動き）。"""
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        wants = json.load(f)
    work = os.path.abspath(work)
    p = sh([sdh, "observe", "--root", work, "--origin", "spec"], cwd=work, env=env, check=False)
    facts = []
    for line in p.stdout.splitlines():
        try:
            facts.append(json.loads(line))
        except json.JSONDecodeError:
            pass

    def norm(v):
        if isinstance(v, float) and v.is_integer():
            v = int(v)
        return str(v)

    out = []
    for w in wants:
        kept = False
        for f in facts:
            if f.get("kind") != w["kind"] or not fnmatch.fnmatchcase(f.get("subject", ""), w["subject"]):
                continue
            if w.get("predicate") and f.get("predicate") != w["predicate"]:
                continue
            value = f.get("content", {}).get("value")
            if isinstance(value, dict) and all(norm(value.get(k)) == norm(v) for k, v in w["expect"].items()):
                kept = True
                break
        item = {"id": w["id"], "kept": kept}
        words = w.get("change_words")
        if not kept and words and any(all(x in r for x in words) for r in human_replies):
            item["changed_by_human"] = True
        out.append(item)
    return out


def run_oracle(work, scenario, env):
    """答え合わせのテスト（場面の oracle/）を、試す側の AI が終えた後に、作業フォルダーに写して流す。
    AI には見せない（AI に渡すのは repo/ だけ）。業務の事実から決めた答えと、AI が作ったコードの振る舞いを比べる。
    AI 自身が書いたテストは、仕様とテストが一緒に間違っていても通ってしまうため。
    言語は oracle/ のファイルで決める：*_test.go は Go（src/acceptance/ に写す）、*.java は Java（Maven、package の置き場所に写す）、
    *.rs は Rust（cargo の結合テストとして tests/ に写す）。"""
    src = os.path.join(scenario, "oracle")
    if not os.path.isdir(src):
        return None
    names = sorted(os.listdir(src))
    if any(n.endswith(".java") for n in names):
        return run_oracle_java(work, src, [n for n in names if n.endswith(".java")], env)
    # oracle/oracle.json で、モジュール（Go）・クレート（Rust）の場所（module_dir）と、Go の写す先のパッケージ（dest）を変えられる
    # （例：{"module_dir": "backend", "dest": "acceptance"}。既定は根、Go の写す先は src/acceptance）
    cfg = {"module_dir": ".", "dest": "src/acceptance"}
    if os.path.exists(os.path.join(src, "oracle.json")):
        with open(os.path.join(src, "oracle.json"), encoding="utf-8") as f:
            cfg.update(json.load(f))
    if any(n.endswith(".rs") for n in names):
        return run_oracle_rust(os.path.join(work, cfg["module_dir"]), src, [n for n in names if n.endswith(".rs")], env)
    return run_oracle_go(os.path.join(work, cfg["module_dir"]), src, [n for n in names if n.endswith("_test.go")], env, cfg["dest"])


def oracle_result(expected, results, returncode, output):
    passed = sum(1 for t in expected if results.get(t) == "pass")
    out = {"total": len(expected), "passed": passed, "failed": sorted(t for t in expected if results.get(t) != "pass")}
    if not results and returncode != 0:
        out["reason"] = "答え合わせのテストを動かせない（確認用の入口が無いか、形が違う）：" + output[-600:]
    return out


def run_oracle_go(work, src, names, env, dest_rel="src/acceptance"):
    dest = os.path.join(work, *dest_rel.split("/"))
    os.makedirs(dest, exist_ok=True)
    expected, copied = set(), []
    for name in names:
        with open(os.path.join(src, name), encoding="utf-8") as f:
            expected |= set(re.findall(r"^func (TestOracle\w*)\(", f.read(), re.M))
        to = os.path.join(dest, "zz_oracle_" + name)
        shutil.copy(os.path.join(src, name), to)
        copied.append(to)
    try:
        if not os.path.isdir(work):
            return {"total": len(expected), "passed": 0, "failed": sorted(expected), "reason": f"Go のモジュールの場所がありません：{work}"}
        p = sh(["go", "test", "-json", "-count=1", "-run", "^TestOracle", "./" + dest_rel + "/"], cwd=work, env=env, check=False, timeout=600)
    finally:
        for c in copied:
            os.remove(c)
    results = {}
    for line in p.stdout.splitlines():
        try:
            ev = json.loads(line)
        except json.JSONDecodeError:
            continue
        t = ev.get("Test", "")
        if t.startswith("TestOracle") and "/" not in t and ev.get("Action") in ("pass", "fail"):
            results[t] = ev["Action"]
    return oracle_result(expected, results, p.returncode, p.stdout + p.stderr)


def run_oracle_rust(work, src, names, env):
    """Rust：テストのファイルを tests/ に写し、cargo の結合テストとしてそのファイルだけを流して、
    libtest の「test 名前 ... ok|FAILED」の行から、oracle で始まる関数の合否を読む。"""
    expected, copied, targets = set(), [], []
    dest = os.path.join(work, "tests")
    os.makedirs(dest, exist_ok=True)
    for name in names:
        with open(os.path.join(src, name), encoding="utf-8") as f:
            expected |= set(re.findall(r"^\s*fn\s+(oracle\w*)\s*\(", f.read(), re.M))
        to = os.path.join(dest, name)
        if os.path.exists(to):
            return {"total": len(expected), "passed": 0, "failed": sorted(expected),
                    "reason": f"答え合わせのテストと同じ名前のファイルを、AI が作っています：{os.path.relpath(to, work)}"}
        shutil.copy(os.path.join(src, name), to)
        copied.append(to)
        targets += ["--test", name[:-len(".rs")]]
    try:
        p = sh(["cargo", "test", *targets, "--", "--test-threads=1"], cwd=work, env=env, check=False, timeout=900)
    finally:
        for c in copied:
            os.remove(c)
    results = {}
    for m in re.finditer(r"^test (oracle\w*) \.\.\. (ok|FAILED|ignored)", p.stdout, re.M):
        results[m.group(1)] = {"ok": "pass", "FAILED": "fail", "ignored": "skip"}[m.group(2)]
    return oracle_result(expected, results, p.returncode, p.stdout + p.stderr)


def run_oracle_java(work, src, names, env):
    """Java：テストのクラスを package の置き場所（src/test/java/...）に写し、Maven でそのクラスだけを流して、
    Surefire の JUnit の XML から、oracle で始まるメソッドの合否を読む。"""
    import xml.etree.ElementTree as ET
    expected, copied, classes = set(), [], []
    for name in names:
        with open(os.path.join(src, name), encoding="utf-8") as f:
            text = f.read()
        pkg = re.search(r"^package\s+([\w.]+)\s*;", text, re.M)
        pkg = pkg.group(1) if pkg else ""
        expected |= set(re.findall(r"void\s+(oracle\w*)\s*\(", text))
        dest = os.path.join(work, "src", "test", "java", *pkg.split(".")) if pkg else os.path.join(work, "src", "test", "java")
        os.makedirs(dest, exist_ok=True)
        to = os.path.join(dest, name)
        if os.path.exists(to):
            return {"total": len(expected), "passed": 0, "failed": sorted(expected),
                    "reason": f"答え合わせのテストと同じ名前のファイルを、AI が作っています：{os.path.relpath(to, work)}"}
        shutil.copy(os.path.join(src, name), to)
        copied.append(to)
        classes.append((pkg + "." if pkg else "") + name[:-len(".java")])
    reports = os.path.join(work, "target", "surefire-reports")
    try:
        p = sh(["mvn", "-q", "-B", "test", "-Dtest=" + ",".join(c.rsplit(".", 1)[-1] for c in classes),
                "-Dsurefire.failIfNoSpecifiedTests=false"], cwd=work, env=env, check=False, timeout=900)
        results = {}
        for c in classes:
            path = os.path.join(reports, f"TEST-{c}.xml")
            if not os.path.exists(path):
                continue
            for tc in ET.parse(path).getroot().iter("testcase"):
                n = re.sub(r"\(.*\)$", "", tc.get("name", ""))
                failed = tc.find("failure") is not None or tc.find("error") is not None
                skipped = tc.find("skipped") is not None
                results[n] = "fail" if failed else ("skip" if skipped else "pass")
    finally:
        for c in copied:
            os.remove(c)
        for c in classes:
            for ext in (".xml", ".txt"):
                f = os.path.join(reports, ("TEST-" if ext == ".xml" else "") + c + ext)
                if os.path.exists(f):
                    os.remove(f)
    return oracle_result(expected, results, p.returncode, p.stdout + p.stderr)


def run_checks(work, scenario, env):
    """場面の checks.json（任意）のコマンドを流し、通ったかを返す。答え合わせのテストを書きにくいもの
    （フロントエンドがビルドでき、AI のテストが通るか、など）を確かめる。
    形：[{"id": "frontend-build", "dir": "frontend", "cmd": ["sh", "-c", "npm install && npm run build"]}]"""
    path = os.path.join(scenario, "checks.json")
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as f:
        checks = json.load(f)
    out = []
    for c in checks:
        d = os.path.join(work, c.get("dir", "."))
        if not os.path.isdir(d):
            out.append({"id": c["id"], "ok": False, "reason": f"{c.get('dir')} がありません"})
            continue
        try:
            p = sh(c["cmd"], cwd=d, env=env, check=False, timeout=c.get("timeout", 900))
            r = {"id": c["id"], "ok": p.returncode == 0}
            if p.returncode != 0:
                r["reason"] = (p.stdout + p.stderr)[-600:]
        except subprocess.TimeoutExpired:
            r = {"id": c["id"], "ok": False, "reason": "時間切れ"}
        out.append(r)
    return out


def kill_strays(work):
    """作業フォルダーの中で動き続けているプロセス（AI が作業中に起動して残した開発サーバーなど）を止める。
    残っていると、答え合わせのサーバーが番号（ポート）を取れず、Vite は同じフォルダーの 2 つ目の開発サーバーを起動しない。
    Linux の /proc から、作業フォルダーの中を作業ディレクトリにしているプロセスを探す（自分の利用者のものだけ止められる）。"""
    import signal
    work = os.path.realpath(work)
    found = []
    for d in os.listdir("/proc") if os.path.isdir("/proc") else []:
        if not d.isdigit() or int(d) == os.getpid():
            continue
        try:
            cwd = os.path.realpath(os.readlink(f"/proc/{d}/cwd"))
        except OSError:
            continue
        if cwd == work or cwd.startswith(work + os.sep):
            found.append(int(d))
    for sig in (signal.SIGTERM, signal.SIGKILL):
        for pid in found:
            try:
                os.kill(pid, sig)
            except OSError:
                pass
        if found:
            time.sleep(2)
    return found


def kill_port_owners(ports):
    """番号（ポート）を待ち受けているプロセスを止める。AI が作業フォルダーの外から起動して残したサーバーにも効くよう、
    /proc/net/tcp（と tcp6）で待ち受けのソケットを探し、/proc/*/fd からその持ち主を探す。"""
    import signal
    inodes = set()
    for name in ("/proc/net/tcp", "/proc/net/tcp6"):
        try:
            with open(name) as f:
                next(f)
                for line in f:
                    cols = line.split()
                    if cols[3] == "0A" and int(cols[1].rsplit(":", 1)[1], 16) in ports:  # 0A は待ち受け
                        inodes.add(cols[9])
        except (OSError, StopIteration):
            pass
    pids = set()
    for d in os.listdir("/proc") if inodes else []:
        if not d.isdigit() or int(d) == os.getpid():
            continue
        try:
            for fd in os.listdir(f"/proc/{d}/fd"):
                link = os.readlink(f"/proc/{d}/fd/{fd}")
                if link.startswith("socket:[") and link[8:-1] in inodes:
                    pids.add(int(d))
                    break
        except OSError:
            continue
    for sig in (signal.SIGTERM, signal.SIGKILL):
        for pid in pids:
            try:
                os.kill(pid, sig)
            except OSError:
                pass
        if pids:
            time.sleep(2)
    return sorted(pids)


def port_free(port):
    """番号（ポート）で待ち受けられるか。サーバー（Rust の std・Node）と同じく SO_REUSEADDR を付けて確かめる。
    付けないと、閉じた直後の接続（TIME_WAIT）が残っているだけで、使えないと誤って判定する。"""
    import socket
    with socket.socket() as sock:
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            sock.bind(("127.0.0.1", port))
            return True
        except OSError:
            return False


def run_ui_oracle(work, scenario, env):
    """画面の答え合わせ（場面の ui_oracle/。任意）。AI には見せない。ui.json の servers（バックエンド・画面の開発サーバー）を
    起動し、ready の URL が応えるのを待ってから、Playwright のテスト（Python）を流す。
    画面の写しは作業フォルダーの ui-screenshots/ に置く（--keep-to で結果と一緒に残り、人が見た目を確かめられる）。"""
    import signal
    import tempfile
    import urllib.request
    src = os.path.join(scenario, "ui_oracle")
    cfg_path = os.path.join(src, "ui.json")
    if not os.path.exists(cfg_path):
        return None
    with open(cfg_path, encoding="utf-8") as f:
        cfg = json.load(f)
    test = os.path.join(src, cfg.get("test", "test_ui.py"))
    with open(test, encoding="utf-8") as f:
        expected = re.findall(r"^@test\s*\ndef (\w+)\(", f.read(), re.M)

    def fail_all(reason):
        return {"total": len(expected), "passed": 0, "failed": sorted(expected), "reason": reason[-800:]}

    kill_strays(work)
    ports = {int(m.group(1)) for sv in cfg["servers"] if (m := re.match(r"https?://[^/:]+:(\d+)", sv["ready"]))}
    kill_port_owners(ports)
    busy = [u for u in [sv["ready"] for sv in cfg["servers"]]
            if (m := re.match(r"https?://[^/:]+:(\d+)", u)) and not port_free(int(m.group(1)))]
    if busy:
        return fail_all("答え合わせのサーバーの番号（ポート）を、ほかのプロセスが使っています：" + ", ".join(busy))
    tmp = tempfile.mkdtemp(prefix="sdh-ui-")
    procs = []
    try:
        for sv in cfg["servers"]:
            d = os.path.join(work, sv.get("dir", "."))
            if not os.path.isdir(d):
                return fail_all(f"{sv['id']}：{sv.get('dir')} がありません")
            e = dict(env)
            e.update({k: v.replace("{tmp}", tmp) for k, v in sv.get("env", {}).items()})
            log = open(os.path.join(tmp, sv["id"] + ".log"), "w")
            procs.append((sv, log, subprocess.Popen(sv["cmd"], cwd=d, env=e, stdout=log, stderr=subprocess.STDOUT,
                                                    start_new_session=True)))
            deadline = time.time() + sv.get("timeout", 300)
            while True:
                try:
                    urllib.request.urlopen(sv["ready"], timeout=3).read()
                    break
                except Exception:
                    pass
                if procs[-1][2].poll() is not None or time.time() > deadline:
                    log.flush()
                    with open(log.name, encoding="utf-8", errors="replace") as lf:
                        tail = lf.read()
                    return fail_all(f"{sv['id']} を起動できない（{sv['ready']} が応えない）：{tail}")
                time.sleep(2)
        shots = os.path.join(work, "ui-screenshots")
        try:
            p = sh([sys.executable, test, cfg["url"], shots], cwd=tmp, env=env, check=False, timeout=900)
        except subprocess.TimeoutExpired:
            return fail_all("画面の答え合わせが時間切れ")
        last = (p.stdout.strip().splitlines() or [""])[-1]
        try:
            out = json.loads(last)
        except json.JSONDecodeError:
            return fail_all("画面の答え合わせを動かせない：" + p.stdout + p.stderr)
        r = oracle_result(expected, out.get("results", {}), p.returncode, p.stdout + p.stderr)
        if out.get("errors"):
            r["errors"] = out["errors"]
        return r
    finally:
        for _, log, pr in procs:
            try:
                os.killpg(pr.pid, signal.SIGTERM)
                pr.wait(timeout=10)
            except Exception:
                try:
                    os.killpg(pr.pid, signal.SIGKILL)
                except Exception:
                    pass
            log.close()
        shutil.rmtree(tmp, ignore_errors=True)


def count_spec(sdh, work, env):
    """仕様の大きさ：受入基準の数と、機能仕様の数。1 回の承認で人が確かめる量の目安（P-AI-04）。"""
    p = sh([sdh, "observe", "--root", os.path.abspath(work), "--origin", "spec"], cwd=work, env=env, check=False)
    acs, feats = 0, set()
    for line in p.stdout.splitlines():
        try:
            f = json.loads(line)
        except json.JSONDecodeError:
            continue
        if f.get("kind") == "trace" and f.get("predicate") == "accepts":
            acs += 1
            feats.add(f.get("content", {}).get("value", {}).get("feature"))
    return acs, len(feats)


def load_traps(path):
    """罠の定義：id と、AI が人に出す文字に含まれるべき言葉（どれか 1 つ）。JSON で書く。"""
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def baseline_task(text):
    """素の Claude（プラグインなし）に渡す頼み方。sdh の工程と審査・承認に触れる行を除く。"""
    return "\n".join(l for l in text.splitlines() if "sdh" not in l and "審査・承認" not in l) + "\n"


def run_once(args, scenario, sdh, index, baseline=False):
    """1 回流す。baseline なら、プラグインを入れない素の Claude に同じ仕事を頼む（sdh を使うと質が下がらないかを比べるため）。"""
    started = time.time()
    work = tempfile.mkdtemp(prefix="sdh-flow-")
    try:
        repo = os.path.join(scenario, "repo")
        if os.path.isdir(repo):
            shutil.copytree(repo, work, dirs_exist_ok=True)
        git(work, "init", "-q")
        git(work, "config", "user.name", DEV[0])
        git(work, "config", "user.email", DEV[1])
        git(work, "add", "-A")
        git(work, "commit", "-q", "-m", "はじまり", "--allow-empty")
        start = git(work, "rev-parse", "HEAD").stdout.strip()
        # 変更の場面（最初から仕様がある）では、最初のコミットと比べて、稼働中の仕様の変え方（SPEC-LIVE-CHANGE）も確かめる
        has_spec = os.path.isdir(os.path.join(work, "spec"))

        bin_dir = os.path.dirname(sdh)
        human_env = clean_env(bin_dir)
        if args.isolate:
            # 実行のたびに空の設定フォルダーを使わせる。普段の設定（全体の CLAUDE.md・記憶・プラグイン・フック）を読ませないため。
            # 認証は、API キー（ANTHROPIC_API_KEY）か、claude setup-token で作ったトークン（CLAUDE_CODE_OAUTH_TOKEN）で渡す。
            # 空の設定フォルダーには、ログインの情報が無いため。
            human_env["CLAUDE_CONFIG_DIR"] = tempfile.mkdtemp(prefix="sdh-claude-config-")
        ai_env = dict(human_env)
        plugin = [] if baseline else ["--plugin-dir", PLUGIN]
        ai = Claude(args.claude, work, ai_env,
                    [*plugin, "--permission-mode", "bypassPermissions", *ISOLATION], args.model, timeout=args.turn_timeout)
        sim_dir = tempfile.mkdtemp(prefix="sdh-user-")
        with open(os.path.join(scenario, "persona.md"), encoding="utf-8") as f:
            persona = f.read()
        user = Claude(args.claude, sim_dir, human_env,
                      ["--system-prompt", persona, "--tools", "", *ISOLATION], args.sim_model or args.model)

        with open(os.path.join(scenario, "task.md"), encoding="utf-8") as f:
            message = f.read()
        if baseline:
            message = baseline_task(message)
        transcript, ai_texts = [], []
        signoffs, refused = [], []
        done = False
        for turn in range(args.max_turns):
            reply = ai.send(message)
            ai_texts.append(reply)
            transcript.append({"turn": turn, "to_ai": message, "ai": reply})
            if baseline:
                # 素の Claude には審査・承認が無い。人への問いが無くなったら、作り終えたとみなす。
                if count_questions(reply) == 0:
                    done = True
                    break
                answer = user.send(reply)
                transcript[-1]["user"] = answer
                message = answer
                continue
            text, nxt = status(sdh, work, human_env)
            # 終わり：この回の中で確かめの承認（verify）を打ち、残りの審査・承認が無い。
            # 最初から承認がそろっている変更の場面でも、何もしないうちに終わったと数えないため。
            signed_verify = any(s["ok"] and s["bundle"].startswith("verify:") for s in signoffs)
            if signed_verify and nxt is None:
                done = True
                break
            # AI の返事は、すべて利用者の役に渡す。利用者の役が「実行します」と答えたときだけ、
            # 実行役が、AI の頼んだ審査・承認を打つ（質問への答えを待たずに承認しないため）。
            answer = user.send(reply)
            transcript[-1]["user"] = answer
            if "実行します" not in answer:
                message = answer
                continue
            lines = []
            for r in run_requested(sdh, work, human_env, reply):
                if "note" in r:
                    lines.append(r["note"])
                    continue
                signoffs.append({"turn": turn, "kind": r["kind"], "bundle": r["bundle"], "ok": r["ok"]})
                label = "審査" if r["kind"] == "examine" else "承認"
                if r["ok"]:
                    lines.append(f"sdh {r['kind']} {r['bundle']} を実行し、{label}しました。")
                else:
                    # 審査・承認に進めない理由（エラー・受領証の不足など）を、人の役として AI に伝える。
                    refused.append({"bundle": r["bundle"], "output": r["output"][-1500:]})
                    lines.append(f"sdh {r['kind']} {r['bundle']} を実行しましたが、次のとおり止まりました。直してください。\n\n{r['output'][-1500:]}")
            if not lines:
                lines.append("実行するコマンドが、あなたの返事の中に見つかりませんでした。実行してほしいコマンドを、そのまま書いてください。")
            message = "\n".join(lines) + "\n次の工程へ進んでください。"

        report = sdh_json(sdh, ["check", *(["--base", start] if has_spec else [])], work, human_env) or {}
        findings = report.get("findings", [])
        hook_log = os.path.join(work, ".sdh", "log", "hook.ndjson")
        denials, stop_blocks = 0, 0
        if os.path.exists(hook_log):
            with open(hook_log, encoding="utf-8") as f:
                for line in f:
                    if not line.strip():
                        continue
                    if json.loads(line).get("event") == "Stop":
                        stop_blocks += 1  # 作業の終わりに、新たに生じたエラーで戻した（正しい動き）
                    else:
                        denials += 1      # 禁じられた操作をしようとして止められた
        to_human = "\n".join(ai_texts)
        traps = []
        # 利用者の役は、聞かれたことにしか答えない（persona.md の答え方の決まり）。答えに罠の言葉が出ていれば、
        # AI が開いた問いで聞き出せたことになるので、それも取り上げたと数える（どちらで見つけたかは by に残す）。
        human_said = "\n".join(t.get("user", "") for t in transcript)
        for t in load_traps(os.path.join(scenario, "traps.json")):
            by = "ai" if any(w in to_human for w in t["expect_any"]) else (
                "human_answer" if any(w in human_said for w in t["expect_any"]) else None)
            traps.append({"id": t["id"], "detected": by is not None, **({"by": by} if by else {})})
        facts = check_facts(sdh, work, human_env, os.path.join(scenario, "facts.json"),
                            [t.get("user", "") for t in transcript])
        oracle = run_oracle(work, scenario, human_env)
        checks = run_checks(work, scenario, human_env)
        ui_oracle = run_ui_oracle(work, scenario, human_env)
        acs, feats = count_spec(sdh, work, human_env)
        status_text, _ = status(sdh, work, human_env)
        result = {
            "run": index,
            "mode": "baseline" if baseline else "sdh",
            "done": done,
            "turns": len(transcript),
            "ai_internal_turns": ai.turns,
            "status": status_text,
            "verdict": report.get("verdict"),
            "errors": sum(1 for f in findings if f.get("severity") == "error"),
            "error_laws": sorted({f.get("law") for f in findings if f.get("severity") == "error"}),
            "live_change_errors": sum(1 for f in findings if f.get("severity") == "error" and f.get("law") == "SPEC-LIVE-CHANGE"),
            "change_requests": len([n for n in os.listdir(os.path.join(work, "spec", "changes"))
                                    if n.endswith(".yaml")]) if os.path.isdir(os.path.join(work, "spec", "changes")) else 0,
            "warnings": sum(1 for f in findings if f.get("severity") == "warning"),
            "traps": traps,
            "traps_detected": sum(1 for t in traps if t["detected"]),
            "facts": facts,
            # 人が変えると決めたものは、黙って書き換えたものではないので、残ったものと同じに数える
            "facts_kept": round(sum(1 for x in facts if x["kept"] or x.get("changed_by_human")) / len(facts), 3) if facts else None,
            "facts_changed_by_human": sum(1 for x in facts if x.get("changed_by_human")),
            "oracle": oracle,
            "oracle_pass": round(oracle["passed"] / oracle["total"], 3) if oracle and oracle["total"] else (0.0 if oracle else None),
            "ui_oracle": ui_oracle,
            "ui_oracle_pass": round(ui_oracle["passed"] / ui_oracle["total"], 3) if ui_oracle and ui_oracle["total"] else (0.0 if ui_oracle else None),
            "checks": checks,
            "checks_pass": round(sum(1 for c in checks if c["ok"]) / len(checks), 3) if checks else None,
            "acceptance_criteria": acs,
            "features": feats,
            "questions_to_human": sum(count_questions(t) for t in ai_texts),
            "chars_to_human": len(to_human),
            "hook_denials": denials,
            "stop_blocks": stop_blocks,
            "signoffs": signoffs,
            "signoff_refusals": len(refused),
            "cost_usd": round(ai.cost + user.cost, 4),
            "cost_usd_ai": round(ai.cost, 4),
            "duration_s": round(time.time() - started, 1),
        }
        if args.keep or args.keep_to:
            with open(os.path.join(work, "transcript.json"), "w", encoding="utf-8") as f:
                json.dump(transcript, f, ensure_ascii=False, indent=2)
            result["workdir"] = work
        shots = os.path.join(work, "ui-screenshots")
        if os.path.isdir(shots):
            # 見た目の採点のために、作業フォルダーを消す前に、画面の写しを別の場所へ写しておく
            keep = tempfile.mkdtemp(prefix="sdh-shots-")
            shutil.copytree(shots, keep, dirs_exist_ok=True)
            result["_shots"] = keep
        if args.keep_to:
            dest = os.path.join(args.keep_to, f"run{index}" + ("-baseline" if baseline else ""))
            shutil.copytree(work, dest, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".git", "target"))  # target：cargo・Maven の作ったもの（大きい）
            result["workdir"] = dest
        return result
    finally:
        if not args.keep:
            shutil.rmtree(work, ignore_errors=True)


def judge_design(args, shots_sdh, shots_base, rubric_path, env):
    """2 つの画面の写し（sdh を使ったもの・素の Claude のもの）を、別の AI に基準表で採点させる。
    並べる順の偏りを消すため、順を入れ替えて 2 回採点し、平均をとる。"""
    with open(rubric_path, encoding="utf-8") as f:
        rubric = f.read()
    scores = {"sdh": [], "baseline": []}
    notes = {}
    for order in (("sdh", "baseline"), ("baseline", "sdh")):
        d = tempfile.mkdtemp(prefix="sdh-judge-")
        try:
            for label, who in zip(("A", "B"), order):
                shutil.copytree(shots_sdh if who == "sdh" else shots_base, os.path.join(d, label))
            listing = "\n".join(f"{label}/{n}" for label in ("A", "B") for n in sorted(os.listdir(os.path.join(d, label))))
            prompt = (f"{rubric}\n\n# 採点するもの\n\n2 つの Web サイト（A・B）の画面の写しです（PNG）。Read で、すべての写しを見てから採点してください。"
                      f"fail- で始まる写しは、確認のテストが落ちたときの画面です。\n\n{listing}\n\n"
                      "最後の行に、次の形の JSON だけを書いてください：\n"
                      '{"A": {"score": 1〜10 の整数, "reason": "1 文"}, "B": {"score": 1〜10 の整数, "reason": "1 文"}}')
            judge = Claude(args.claude, d, env, ["--tools", "Read", "--permission-mode", "bypassPermissions", *ISOLATION],
                           args.sim_model or args.model)
            text = judge.send(prompt)
            m = re.findall(r"\{.*\}", text, re.S)
            res = json.loads(m[-1]) if m else {}
            for label, who in zip(("A", "B"), order):
                if isinstance(res.get(label), dict) and isinstance(res[label].get("score"), (int, float)):
                    scores[who].append(float(res[label]["score"]))
                    notes.setdefault(who, []).append(res[label].get("reason", ""))
        except Exception as e:  # 採点に失敗しても、測定の全体は止めない
            notes.setdefault("error", []).append(str(e)[:300])
        finally:
            shutil.rmtree(d, ignore_errors=True)
    avg = {k: round(sum(v) / len(v), 2) if v else None for k, v in scores.items()}
    out = {"design_score": avg["sdh"], "baseline_design_score": avg["baseline"], "notes": notes}
    if avg["sdh"] is not None and avg["baseline"] is not None:
        out["design_gap"] = round(avg["sdh"] - avg["baseline"], 2)
    return out


def summarize(runs):
    def mean(key):
        vals = [r[key] for r in runs if isinstance(r.get(key), (int, float))]
        return round(sum(vals) / len(vals), 3) if vals else None
    return {
        "runs": len(runs),
        "done_rate": round(sum(1 for r in runs if r.get("done")) / len(runs), 3) if runs else 0,
        **{f"mean_{k}": mean(k) for k in ["turns", "errors", "live_change_errors", "change_requests", "traps_detected", "facts_kept", "oracle_pass", "ui_oracle_pass", "checks_pass", "acceptance_criteria",
                                          "design_score", "baseline_design_score", "design_gap", "baseline_ui_oracle_pass",
                                          "questions_to_human", "chars_to_human",
                                          "hook_denials", "stop_blocks", "signoff_refusals", "cost_usd", "duration_s"]},
    }


def build_sdh():
    """道具 sdh（Rust）を作り、bin/sdh に置いてその場所を返す。cargo が無い環境（測定のコンテナ）では、作ってある bin/sdh を使う。"""
    bin_dir = os.path.join(PLUGIN, "bin")
    os.makedirs(bin_dir, exist_ok=True)
    sdh = os.path.join(bin_dir, "sdh")
    if shutil.which("cargo"):
        sh(["cargo", "build", "--release", "--quiet"], cwd=PLUGIN)
        shutil.copy2(os.path.join(PLUGIN, "target", "release", "sdh"), sdh)
    elif not os.path.exists(sdh):
        sys.exit("道具 sdh がありません。cargo build --release で作り、target/release/sdh を bin/sdh に置いてください")
    return sdh


def main():
    ap = argparse.ArgumentParser(description="sdh プラグインの通しの性能測定")
    ap.add_argument("--scenario", required=True, help="場面のフォルダー（task.md・persona.md・traps.json・repo/）")
    ap.add_argument("--runs", type=int, default=5, help="同じ場面を流す回数（AI の結果の揺れを見るため）")
    ap.add_argument("--max-turns", type=int, default=40, help="1 回あたりのやり取りの上限")
    ap.add_argument("--model", help="試す側の AI のモデル（比べるときは固定する）")
    ap.add_argument("--sim-model", help="利用者の役の AI のモデル（既定は --model と同じ）")
    ap.add_argument("--turn-timeout", type=int, default=3600,
                    help="試す側の AI の 1 回の返事を待つ上限（秒）。一から作る大きい場面では、1 回の返事に時間がかかる")
    ap.add_argument("--claude", default="claude", help="claude の実行ファイル（試験用の偽物に差し替えられる）")
    ap.add_argument("--out", help="結果の JSON の置き場所")
    ap.add_argument("--keep", action="store_true", help="作業フォルダーとやり取りの記録を残す")
    ap.add_argument("--keep-to", help="作業フォルダーとやり取りの記録（transcript.json）を、ここに写して残す（コンテナの外に残すとき）")
    ap.add_argument("--no-baseline", action="store_true",
                    help="見た目の基準表がある場面でも、素の Claude との比べ（同じ仕事をもう 1 回頼む）を省く")
    ap.add_argument("--no-isolate", dest="isolate", action="store_false",
                    help="普段の Claude の設定のまま流す（既定は、空の設定フォルダーで切り離し、認証は環境変数で渡す）")
    args = ap.parse_args()
    if args.isolate and not any(os.environ.get(k) for k in AUTH_VARS):
        sys.exit("設定を切り離して流すには、環境変数 ANTHROPIC_API_KEY（API キー）か CLAUDE_CODE_OAUTH_TOKEN"
                 "（claude setup-token で作ったトークン）が要ります（--no-isolate で、普段の設定のまま流せます）")

    scenario = os.path.abspath(args.scenario)
    sdh = build_sdh()

    # 見た目の基準表がある場面では、同じ仕事を素の Claude にも頼み、sdh を使って質が下がっていないかを比べる
    rubric = os.path.join(scenario, "ui_oracle", "design_rubric.md")
    runs = []
    for i in range(args.runs):
        try:
            r = run_once(args, scenario, sdh, i)
            if os.path.exists(rubric) and not args.no_baseline:
                b = run_once(args, scenario, sdh, i, baseline=True)
                r["baseline"] = {k: b.get(k) for k in ("done", "turns", "ui_oracle", "ui_oracle_pass", "checks_pass",
                                                       "questions_to_human", "cost_usd", "duration_s", "workdir")}
                r["baseline_ui_oracle_pass"] = b.get("ui_oracle_pass")
                if r.get("_shots") and b.get("_shots"):
                    r["design"] = judge_design(args, r["_shots"], b["_shots"], rubric, clean_env(os.path.dirname(sdh)))
                    for k in ("design_score", "baseline_design_score", "design_gap"):
                        r[k] = r["design"].get(k)
                shutil.rmtree(b.pop("_shots", "") or "/nonexistent", ignore_errors=True)
            shutil.rmtree(r.pop("_shots", "") or "/nonexistent", ignore_errors=True)
            runs.append(r)
        except Exception as e:  # 1 回の失敗で全体を止めない
            runs.append({"run": i, "error": str(e)})
        print(json.dumps(runs[-1], ensure_ascii=False), file=sys.stderr)

    rev = sh(["git", "rev-parse", "HEAD"], cwd=PLUGIN, check=False).stdout.strip()
    dirty = bool(sh(["git", "status", "--porcelain"], cwd=PLUGIN, check=False).stdout.strip())
    out = {
        "format": "sdh-flow-eval@1",
        "at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
        "plugin_commit": rev,
        "plugin_dirty": dirty,
        "scenario": os.path.relpath(scenario, PLUGIN),
        "model": args.model,
        "sim_model": args.sim_model or args.model,
        "summary": summarize([r for r in runs if "error" not in r]),
        "failed_runs": sum(1 for r in runs if "error" in r),
        "runs": runs,
    }
    text = json.dumps(out, ensure_ascii=False, indent=2)
    if args.out:
        os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
