---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0002-TEMPLATE, blob: cdb85793b40f5dc9583dc13ebd77b90536ddc754 }
---
# ひな型の作成の詳細

## AI が決めたこと

- ひな型の文章と行の並びは、0.9.19 が作るものをそのまま使う。人の答え「今の sdh と同じに動かす」に合わせるため。
- 次の例の ID（番号は `0001` と書いてある）・日付（ADR）・main・Money・issue-1・STORY-0001 は、案件と引数の値で変わる。それ以外は変わらない。
- 渡された ID に当たるストーリーの一覧を返す処理は、specification のドメイン層に 1 つだけ置き、`sdh story tree` と `sdh delegate`（confirmation）の両方が使う。2 つ以上当たったときの扱いだけを、呼ぶ側が決める（木はすべて出し、委任は拒否する）。同じ処理が 2 つあると、片方だけを直したときに、木で見たストーリーと任せたストーリーが食い違うため。
- 番号は、2026-01-01T00:00:00Z からのミリ秒を、数字と英大文字（I・L・O・U を除く 32 文字）で 8 文字に表したもの。先頭を数字に限るのは、キーワード（英字で始まる）と見分けるため。先頭が数字なので、2036-11-20T19:43:03.679Z まで表せる。
- 4 桁以上の数字の後ろが英字だけの 8 文字（`0001READ`）は、番号に使わない。テストの名前 `env_0001read` を、今までどおり ENV-0001 と読むため。使えない値は最大 22 個続くので、番号は時刻の値より 22 まで大きくなることがある。
- 同じ案件の同じ種類の番号とファイル名の番号に重なるときは、次のミリ秒の値にする。ほかのブランチとリモートは調べない。ネットワークの有無やブランチの状態で、結果が変わらないようにするため。
- `sdh new id` は、ファイルを作らない種類（PRN・INV・POL・LAW・REL・TR・E2E・ENV・QLT・OPS）だけを受け付ける。要求と受入基準は機能仕様の番号を使うので、受け付けない。

## init：spec/field.yaml

```
format: sdh/field@1
contexts: [main]          # 検査するコンテキスト
laws: [builtin/*, project/*]
flows: [FLOW-*]
# code:
#   include: [src/**]
#   readers:
#     - { lang: go, by: telescope }
#   contexts:
#     - { match: "src/main/domain/**", context: main, layer: domain }
```

## init：spec/harness.yaml

```
format: sdh/harness@1
min_tool_version: 0.1.0
```

## init：spec/strategic/context-map.yaml

```
format: sdh/context-map@1
contexts:
  - name: main
    title: （コンテキストの名前を書く）
    # status: live            # 本番で起動したら書く（書く途中・承認済みは、sdh コマンドが審査・承認の記録から決める）
```

## new story

```
format: sdh/story@1
id: STORY-0001
title: （ストーリーを短く言い表す名前）
as: （誰として。人の言葉のまま）
want: （何をしたい。人の言葉のまま）
so_that: （なぜなら。人の言葉のまま）
# questions:               # 進める中で人に聞いた問いと答え（人が求めているものをはっきりさせる問いだけ）
#   - { stage: feature, q: …, a: … }
```

## new feature

```
format: sdh/feature@1
id: FEAT-0001
title: （機能の名前を書く）
purpose: （何のための機能か。誰の、どんな困りごとを解くか）
# stories: [STORY-…]         # この機能が応えるストーリー（sdh story tree で関連を見られる）
requirements:
  - id: REQ-0001-01          # 後ろに、この要求を表すキーワードを付ける（例：REQ-0001-01-SOCKET）
    ears: （〜とき、システムは〜しなければならない）
    rationale: （なぜ要るかを書く）
    # basis:                   # 理由が法令・契約・規格・内部の規則によるときだけ、出典を書く（任意）
    #   - { kind: law, ref: … }   # kind は law / contract / standard / internal-rule
    # touches:                 # 触れる要素を書くと、曖昧な仕様（SPEC-BLUR）の警告が消える
    #   context: …
    #   elements: […]
    #   flows: […]
    #   contracts: […]         # 依存する公開契約の名前（field.yaml の external_contracts など）
acceptance:
  - id: AC-0001-01           # 要求と同じキーワードを付ける（例：AC-0001-01-SOCKET）。テストは、キーワードを除いた番号（AC-0001-01）で指してよい
    requirement: REQ-0001-01
    given: （前提を書く）
    when: （操作を書く）
    then: （結果を書く）
```

## new flow

```
format: sdh/flow@1
id: FLOW-0001
title: （流れの名前を書く）
carries: Money               # 流れが運ぶ値オブジェクト
steps:
  - context: main
  # - context: …
  #   via: REL-…            # 前のステップから来る関係
# end_to_end:               # 通しの約束（必ず聞く）
#   - id: E2E-…
#     statement: …
#     tolerance: 0
#     rationale: …
```

## new observation

```
format: sdh/observation@1
id: OBS-0001
title: （分かったことを書く）
source: （出典：障害・問い合わせ・計測と日付）
relates_to: []
# measurements:            # 目標（品質の目標・運用の項目）の値を測ったとき
#   - { target: QLT-…, value: … }
```

## new adr

```
---
format: sdh/decision@1
id: ADR-0001
title: （判断の名前）
relates_to: []          # 関わる法則の ID・要素の ID や名前・コンテキストの名前
rejected: []            # 選ばなかった案：- { option: …, reason: … }
---
# ADR-0001 （判断の名前）

- 日付：2026-12-24

## 背景

## 選んだもの

## 選ばなかったもの

## 結果
```

## new change（--cause と --story を省いたとき）

```
format: sdh/change@1
id: CHG-0001
title: （変更の名前を書く）
sources: [issue-1]
kind: modify              # add / modify / shrink / remove
# cause:                  # 原因の種類。出典から決めて、行頭の # を取って書く：environment / learning / correction
affects: [main]
# rollback:               # ロールバックの方法。変えた後に問題が出たとき、どうロールバックするか（一人で通す＝書いた本人の審査で確認するときは必須）
rationale: （なぜ変えるかを書く）
```

## new change（--cause learning --story STORY-0001）

```
format: sdh/change@1
id: CHG-0002
title: （変更の名前を書く）
story: STORY-0001
sources: [issue-1]
kind: modify              # add / modify / shrink / remove
cause: learning          # 原因の種類：environment / learning / correction
affects: [main]
# rollback:               # ロールバックの方法。変えた後に問題が出たとき、どうロールバックするか（一人で通す＝書いた本人の審査で確認するときは必須）
rationale: （なぜ変えるかを書く）
```

## 引数の値の書き方

- `--source` の値はコンマで区切り、それぞれの前後の空白を除く。文字か数字で始まり、`:` `#` `[` `]` `{` `}` `"` `'` `\` を含まず、数として読めない値は、そのまま書く。それ以外は二重引用符で囲む。
- `--cause` の値は、左に寄せて 17 文字の幅まで空白を加え、右にコメントを書く。
- `--as`・`--want`・`--so-that` の改行（CR と LF）は、1 文字ごとに空白 1 つに変える。
