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


if __name__ == "__main__":
    unittest.main()
