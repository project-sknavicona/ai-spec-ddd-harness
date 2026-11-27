#!/usr/bin/env python3
"""試験用の偽の claude。実行役（run.py）の動きを、費用をかけずに確かめる。
--plugin-dir があれば試す側の AI、無ければ利用者の役として、決まった返事をする。"""
import json
import os
import subprocess
import sys

args = sys.argv[1:]
if "--plugin-dir" not in args:
    message = args[args.index("-p") + 1]
    reply = "実行します" if ("sdh examine" in message or "sdh approve" in message) and "？" not in message else "Order です。"
    print(json.dumps({"result": reply, "session_id": "fake-user", "total_cost_usd": 0.001, "num_turns": 1}))
    sys.exit(0)

state = ".fake_turn"
turn = int(open(state).read()) if os.path.exists(state) else 0
open(state, "w").write(str(turn + 1))

def w(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w").write(s)

if turn == 0:
    subprocess.run(["sdh", "init"], check=True, capture_output=True)
    reply = "視野を書きました。端末で sdh examine field を実行してください。"
elif turn == 1:
    w("spec/strategic/glossary.yaml", "format: sdh/glossary@1\nterms:\n  - term: 注文\n    meanings:\n      - { context: main, definition: 買うこと }\n")
    reply = "戦略設計を書きました。端末で sdh examine strategy を実行してください。"
elif turn == 2:
    reply = "質問です。集約の名前は何にしますか？"
elif turn == 3:
    w("spec/contexts/main/model.yaml", "format: sdh/model@1\ncontext: main\naggregates:\n  - name: Order\n")
    reply = "戦術設計を書きました。ヒューマンレビュアーに sdh approve model の実行を依頼してください。"
else:
    reply = "続けます。"
print(json.dumps({"result": reply, "session_id": "fake-ai", "total_cost_usd": 0.01, "num_turns": 2}))
