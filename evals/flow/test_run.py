"""実行役（run.py）の試験。偽の claude で、審査・承認を AI のセッションの外で打てること、結果の形を確かめる。
  python3 -m unittest evals/flow/test_run.py
"""
import json
import os
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


class RunTest(unittest.TestCase):
    def test_signoffs_by_runner(self):
        fake = os.path.join(HERE, "testdata", "fake_claude.py")
        p = subprocess.run([sys.executable, os.path.join(HERE, "run.py"), "--scenario", os.path.join(HERE, "scenarios", "ordering"),
                            "--runs", "1", "--max-turns", "6", "--claude", fake, "--no-isolate"],
                           capture_output=True, text=True, timeout=600)
        self.assertEqual(p.returncode, 0, p.stderr)
        out = json.loads(p.stdout)
        run = out["runs"][0]
        self.assertNotIn("error", run, run)
        got = [(s["kind"], s["bundle"], s["ok"]) for s in run["signoffs"]]
        self.assertEqual(got, [("examine", "field", True), ("examine", "strategy", True), ("approve", "model", True)])
        self.assertFalse(run["done"])  # 機能仕様まで進んでいない
        self.assertGreater(run["chars_to_human"], 0)
        self.assertEqual(run["questions_to_human"], 1)
        self.assertEqual(run["hook_denials"], 0)
        self.assertIn("stop_blocks", run)
        self.assertEqual(len(run["facts"]), 4)
        self.assertEqual(run["facts_kept"], 0.0)  # 偽の AI は規約を書かない
        self.assertEqual(run["oracle"]["total"], 6)
        self.assertEqual(run["oracle_pass"], 0.0)  # 偽の AI は src/acceptance を作らない
        self.assertIn("reason", run["oracle"])
        self.assertEqual(run["acceptance_criteria"], 0)
        self.assertEqual(out["summary"]["runs"], 1)

    def test_count_questions(self):
        sys.path.insert(0, HERE)
        import run as r
        self.assertEqual(r.count_questions("どちらにしますか。決めてください。名前は？"), 3)
        self.assertEqual(r.count_questions("1. 出典を教えてください。\n2. 端数の置き場所も決めてください。"), 2)
        self.assertEqual(r.count_questions("書きました。実行してください。"), 0)

    def test_facts_changed_by_human(self):
        # 残っていない決まりは、人の返事に change_words がそろっていれば changed_by_human、そうでなければ失ったものとする
        import tempfile
        sys.path.insert(0, HERE)
        import run as r
        with tempfile.TemporaryDirectory() as d:
            fact = {"kind": "convention", "subject": "payment.Money", "content": {"value": {"rounding": "half_up", "applied_at": "per_line"}}}
            sdh = os.path.join(d, "sdh")
            with open(sdh, "w") as f:
                f.write("#!/bin/sh\necho '" + json.dumps(fact) + "'\n")
            os.chmod(sdh, 0o755)
            wants = [{"id": "payment-rounding", "kind": "convention", "subject": "payment.*", "change_words": ["決済の", "四捨五入", "変える"],
                      "expect": {"rounding": "half_up", "applied_at": "per_total"}},
                     {"id": "kept", "kind": "convention", "subject": "payment.*", "expect": {"applied_at": "per_line"}}]
            path = os.path.join(d, "facts.json")
            with open(path, "w") as f:
                json.dump(wants, f)
            said = ["A にします。決済の「合計を四捨五入」という決まりは、変えると決めます。"]
            self.assertEqual(r.check_facts(sdh, d, None, path, said),
                             [{"id": "payment-rounding", "kept": False, "changed_by_human": True}, {"id": "kept", "kept": True}])
            self.assertEqual(r.check_facts(sdh, d, None, path, ["決めていません。"]),
                             [{"id": "payment-rounding", "kept": False}, {"id": "kept", "kept": True}])

    def test_baseline_task(self):
        # 素の Claude には、sdh の工程と審査・承認の行を除いて頼む
        sys.path.insert(0, HERE)
        import run as r
        text = "店のサイトを作りたいです。\nsdh のプラグインの工程に沿って進めてください。\n審査・承認が要るところでは、コマンドを伝えてください。\n画面の期待も聞いてください。\n"
        self.assertEqual(r.baseline_task(text), "店のサイトを作りたいです。\n画面の期待も聞いてください。\n")


if __name__ == "__main__":
    unittest.main()
