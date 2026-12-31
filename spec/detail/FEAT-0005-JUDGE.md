---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0005-JUDGE, blob: 6ffbb5e99d6cc313b6c9d98749635514467aae55 }
---
# FEAT-0005-JUDGE の詳細

## 0.9.19 と同じ出力にするために必要な細部

- **指摘の並び順**：エラー、警告の順。同じ重さなら、法則の ID、位置、メッセージの順。位置は、指摘の位置をすべて「,」で連結した 1 つの文字列を、最後の「:」で 2 つに分け、前の部分を文字列、後の部分の先頭の整数を数として比較する。整数を読めなければ、全体を文字列、行を 0 とする。
- **未観測と仮定**：並べ替えず、出た順に残す。まったく同じものは、最初の 1 件だけを残す。
- **法則の実行順**：未観測と仮定の並び順に影響する。コードの観測の未観測、SPEC-SCHEMA・SPEC-ID・SPEC-RATIONALE・FLOW-PAIR・FLOW-UNTRANSLATED・ROUTE-DECL・FLOW-THROUGH・ROUTE-CONSISTENT・LAYER-DIRECTION・CONTEXT-BOUNDARY・MODEL-CODE-NAME・CARRIES-TYPE・GLOSSARY-CODE-NAME・AC-TEST・VISUAL-STALE・SIGNOFF-STALE・SPEC-LIVE-CHANGE・SPEC-BLUR・CONTRACT-VERSION・EXTERNAL-SNAPSHOT・EXTERNAL-ACL-FIELDS・EXTERNAL-PUBLISHED・EXTERNAL-REFRESH・ENV-ASSUMPTION・ENV-DECLARED・STATE-UNDECLARED・STATE-UNREACHABLE・STATE-DEAD-END・DETAIL-REF・DETAIL-STALE・THRESHOLD-CHANGE、案件の法則、POLESTAR-CLEAN、受容の期限、形を検査していないファイル（format の無い quality.yaml・operations.yaml）の順である。
- **基点との比較の鍵**：法則・メッセージ・位置のファイルの並び。位置の最後の「:」の右が数字で始まるとき（符号があってもよい）だけ、「:」から右を除く。
- **基点との比較での、保留した指摘**：同じ鍵で比べる。基点で保留・今はエラーなら継続。基点でエラー・今は保留、基点で保留・今は指摘無し、基点で指摘無し・今は保留なら、新規・解消・継続のどれにも入れない。干渉の候補にも使わない。
- **--new-only の結果**：findings を新規の指摘に置き換え、合否を計算し直す。未観測と仮定は今の結果のまま残すので、エラーが無くても未観測があれば条件付きの合格になる。
- **SARIF の $schema**：https://json.schemastore.org/sarif-2.1.0.json
- **sdh why の値の書き方**：項目の集まりは map[キー:値 キー:値]（キーの文字の順）、一覧は [a b]、値が無いときは <nil> と書く。

## AI が決めたこと

- 基点を取り出すとき、リポジトリの index を使わず、一時フォルダーに作った index へ git read-tree で読み込み、git checkout-index でファイルにする。git archive は、export-ignore のファイルが抜けるので使わない。
- **常に実行する法則の数**（#103）：AC-0005-04 の一覧に PRINCIPLE-UNCHECKED を追加し、10 個にした。verdict の戦術設計が「検査範囲が選んでいなくても必ず実行する」としているため。
