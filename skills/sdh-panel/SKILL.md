---
name: sdh-panel
description: sdh-run が使う手順。人が sdh delegate で審査・承認を AI に任せている間、工程成果物を AI の合議（賛成派 2・中立 1・反対派 2 の 5 体）にかけ、多数決の票を sdh panel で記録する。過半数が賛成なら審査・承認の記録ができ、次の工程へ進む。
user-invocable: false
---

# AI の合議で確かめる（sdh-panel）

人が `sdh delegate` で、この作業の審査・承認を AI に任せているときだけ使います（`sdh status` の「審査・承認の任せ方」が「AI の合議に任されています」）。任されていなければ使わず、今までどおり人に頼みます。

合議は、人の審査・承認の代わりです。AI レビュアー（spec-reviewer など）の代わりではありません。工程の手順どおりに AI レビュアーの指摘を片付け、`sdh review` で記録してから、合議にかけます。

## 顔ぶれ

| 立場 | エージェント | 数 | 見方 |
|---|---|---|---|
| 賛成派 | `sdh:panel-advocate` | 2 | ストーリーに応えている点、前へ進めてよい根拠を探す。ただし、ストーリーに背く重い欠けがあれば反対する |
| 中立 | `sdh:panel-neutral` | 1 | 賛否の両面を比べ、人がこれを見たら通すかで決める |
| 反対派 | `sdh:panel-skeptic` | 2 | 欠け・食い違い・ストーリーとのずれを探す。止めるほどの問題が無ければ賛成する |

5 体は、互いの票を見ずに、別々に判断します（1 つのメッセージで 5 つ並べて起動する）。同じ立場の 2 体には、見る順を変えるよう伝えます（例：1 体目はストーリーから仕様へ、2 体目は仕様からストーリーへ）。

## 手順

1. `sdh status` で、次に確かめる工程成果物と、AI に任されていることを確かめます。
2. 材料をそろえます。どの合議役にも同じものを渡します。
   - ストーリー（`spec/stories/STORY-*.yaml`。`questions` の答えも）と `sdh story tree <STORY-…>` の出力
   - 工程成果物のファイル（`sdh explain --targets <工程成果物>` か、docs/04 の表の中身）。前回の確かめからの差分があれば、それも
   - `sdh check` の結果（エラー・警告・未観測・仮定）と、判断票の項目（`sdh resolve <工程成果物>`）
   - AI レビューの記録（`spec/reviews/<工程成果物>.yaml`。直さずに残した指摘と理由）
   - verify と change では、受領証の結果（`sdh attest` の出力）。verify では、画面のある製品なら画面の写しも
   - 前の合議で通らなかったときは、前の反対の理由と、それをどう直したか
3. 5 体を起動し、それぞれから、票（approve か reject）・理由（1〜3 文。ストーリーのどこに照らしたかを含める）・気になったことを受け取ります。
4. 票を YAML に書きます。置き場所は `.sdh/log/panel-input.yaml` です。票の中身は、合議役が返したとおりに写します。AI が書き換えたり、まとめたりしません。

   ```yaml
   votes:
     - { panelist: advocate-1, stance: advocate, vote: approve, reason: …, concerns: [] }
     - { panelist: advocate-2, stance: advocate, vote: approve, reason: … }
     - { panelist: neutral-1, stance: neutral, vote: approve, reason: … }
     - { panelist: skeptic-1, stance: skeptic, vote: reject, reason: …, concerns: [ … ] }
     - { panelist: skeptic-2, stance: skeptic, vote: approve, reason: … }
   items:            # 判断票に残っている項目を、そのままでよいとする理由（賛成が過半数のときに要る）
     - { key: "R9:spec/features/FEAT-0001.yaml", reason: 合議でそのままでよいとした理由 }
   ```

   - `items` には、判断票に残っている項目（`sdh resolve <工程成果物>` の鍵）ごとに、合議がそのままでよいとした理由を書きます。理由は、合議役の理由から写します。合議役のだれも触れていない項目は、合議にかけ直して、その項目についての判断を聞きます。
5. `sdh panel --from .sdh/log/panel-input.yaml <工程成果物>` を実行します。
   - **通った（賛成 3 票以上）**：審査・承認の記録（確かめた人は `ai-panel`）と、票の記録（`spec/panels/`）ができます。記録をコミットし、次の工程へ進みます。人には止まらずに進めます（止まって確認を頼みません）。
   - **通らなかった**：票の記録だけが残ります。反対の理由を片付けてから（仕様・コードを直し、AI レビューをし直して記録し直す）、もう一度合議にかけます。
   - 同じ工程成果物で **3 回続けて通らなければ**、`sdh panel` が止めます。直し続けずに、そこで止まり、人に「AI の合議で通らなかったので、人に確かめてもらいます」と伝え、反対の理由と、`sdh status` が示す確かめのコマンド（`sdh examine`・`sdh approve`）を示します（`sdh:sdh-explain` で解説も書きます）。
   - 反対の理由が、ストーリーそのものの曖昧さ（人が何を求めているか分からない）なら、直す前に人に聞きます（`sdh:sdh-story` の「人に聞いてよいこと」の範囲で）。
6. 合議で決められないことは、人に聞きます。作りの内部の問いにしません。

## しないこと

- 合議役の票を、AI が書き換えたり、足したり、減らしたりしません。5 体の顔ぶれ（賛成派 2・中立 1・反対派 2）を変えません。
- 任されていないときに、合議で進めません（`sdh panel` が止めます）。`sdh delegate` を実行しません。
- `spec/panels/`・`spec/delegations.yaml`・審査・承認の記録を直接書き換えません（フックが止めます）。
