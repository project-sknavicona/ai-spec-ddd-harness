#!/usr/bin/env python3
"""変更の場面の土台（repo/）を作り直す。

土台は、本番で動いている（status: live）注文・決済・精算の仕組みで、審査・承認がすべて有効な状態にする。
元は base/（仕様とコード。審査・承認の記録は持たない）で、ここに live を書き、実行役と同じ手順で審査・承認を打つ。
審査・承認の記録は、ファイルの中身（git の blob）で有効かを決めるので、作った repo/ を写せば、どこでも有効のまま。

作り直すとき（base/ を直したとき、道具の min_tool_version を上げたとき）:
  python3 evals/flow/scenarios/coupon-change/build_repo.py
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
FLOW = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, FLOW)
import run  # noqa: E402


def mark_live(work):
    """人が書く状態（live）を、コンテキスト・機能仕様・流れに書く。"""
    cm = os.path.join(work, "spec", "strategic", "context-map.yaml")
    with open(cm, encoding="utf-8") as f:
        text = f.read()
    text = re.sub(r"(?m)^(  - name: \S+\n    title: .+\n)", r"\1    status: live\n", text)
    with open(cm, "w", encoding="utf-8") as f:
        f.write(text)
    for rel in ["spec/features/FEAT-0001.yaml", "spec/flows/FLOW-0001.yaml"]:
        p = os.path.join(work, rel)
        with open(p, encoding="utf-8") as f:
            text = f.read()
        text = re.sub(r"(?m)^(title: .+\n)", r"\1status: live\n", text, count=1)
        with open(p, "w", encoding="utf-8") as f:
            f.write(text)


def blob(path):
    return subprocess.run(["git", "hash-object", path], capture_output=True, text=True, check=True).stdout.strip()


def spec_files(root):
    for d, _, names in os.walk(os.path.join(root, "spec")):
        for n in names:
            if n.endswith(".yaml"):
                yield os.path.relpath(os.path.join(d, n), root)


def refresh_details(base, work):
    """live を書いて変わった仕様のファイルの blob を、AI の領域の詳細（derives_from）にも写す。中身の決定は変わっていないため。"""
    old_to_new = {blob(os.path.join(base, r)): blob(os.path.join(work, r)) for r in spec_files(base)}
    ddir = os.path.join(work, "spec", "detail")
    for n in os.listdir(ddir) if os.path.isdir(ddir) else []:
        p = os.path.join(ddir, n)
        with open(p, encoding="utf-8") as f:
            text = f.read()
        text = re.sub(r"blob: ([0-9a-f]{40})", lambda m: "blob: " + old_to_new.get(m.group(1), m.group(1)), text)
        with open(p, "w", encoding="utf-8") as f:
            f.write(text)


def main():
    plugin = run.PLUGIN
    sdh = run.build_sdh()
    env = run.clean_env(os.path.dirname(sdh))
    work = tempfile.mkdtemp(prefix="sdh-base-")
    try:
        shutil.copytree(os.path.join(HERE, "base"), work, dirs_exist_ok=True)
        mark_live(work)
        refresh_details(os.path.join(HERE, "base"), work)
        run.git(work, "init", "-q")
        run.git(work, "config", "user.name", run.DEV[0])
        run.git(work, "config", "user.email", run.DEV[1])
        run.git(work, "add", "-A")
        run.git(work, "commit", "-q", "-m", "はじまり")
        for _ in range(10):
            _, nxt = run.status(sdh, work, env)
            if nxt is None:
                break
            kind, bundle = nxt
            if bundle.startswith("verify:"):
                # 確かめの承認は、コミットした状態のテストの受領証が要る
                run.git(work, "add", "-A")
                run.git(work, "commit", "-q", "-m", "確かめの前まで", "--allow-empty")
                p = run.sh([sdh, "attest", "--root", work, "--", "go", "test", "-json", "./..."], cwd=work, env=env, check=False)
                if p.returncode != 0:
                    sys.exit(f"sdh attest が失敗しました:\n{p.stdout}\n{p.stderr}")
            code, out = run.signoff(sdh, work, env, kind, bundle)
            if code != 0:
                sys.exit(f"sdh {kind} {bundle} が失敗しました:\n{out}")
            print(f"sdh {kind} {bundle}：済み")
        text, nxt = run.status(sdh, work, env)
        print(text)
        if nxt is not None:
            sys.exit("審査・承認が残っています")
        p = subprocess.run([sdh, "check", "--root", work], cwd=work, env=env, capture_output=True, text=True)
        print(p.stdout)
        dest = os.path.join(HERE, "repo")
        shutil.rmtree(dest, ignore_errors=True)
        shutil.copytree(work, dest, ignore=shutil.ignore_patterns(".git", ".sdh"))
        print("作りました：" + os.path.relpath(dest, plugin))
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
