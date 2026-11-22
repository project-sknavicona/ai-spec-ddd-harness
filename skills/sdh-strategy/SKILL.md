---
name: sdh-strategy
description: 戦略設計を書く。業務の区切り（コンテキスト）・関係・変換・流れ・言葉を質問して書く。流れごとに通しの約束を必ず聞く。工程 2。
---

# 戦略設計（sdh-strategy）

## 前提

field の審査が有効でなければ始めません（`sdh status`）。

## 手順

1. 担当者に質問して、`spec/strategic/context-map.yaml`（コンテキスト・関係・変換）と `glossary.yaml`（言葉）を書きます。
   - 変換には、必ず理由（rationale）を聞きます。
2. 業務の値がコンテキストをまたいで進む道筋ごとに、`sdh new flow` で流れを作ります。
   - **流れごとに、通しの約束（end_to_end）と許容差を必ず聞きます。** 聞かずに空のままにしません。
3. `sdh check` を実行し、エラーを直します。通しのずれ・経路のずれ（FLOW-*・ROUTE-*）の指摘は、反例と一緒に担当者に問いとして示します。
4. AI レビュアー（spec-reviewer・domain-reviewer・flow-reviewer）を起動し、指摘を片付けます。
5. デベロッパーに、`sdh examine strategy` を端末で実行するよう伝えます。

## しないこと

- 審査・承認・受容（`sdh examine`・`sdh approve`・`sdh accept`）を実行しません。人の端末でしかできず、フックが止めます。
- 決まった判断を自分でしません。判断は `sdh check` に任せます（例：変更要求が要るかは SPEC-LIVE-CHANGE が決める）。

## 人に出すもの

01 の P7 に従います。人に示すのは、人が決めることの問いと、その答えに要る材料だけです。やったことの一覧や、道具が確かめて通ったことは出しません（聞かれたら出します）。詳細は AI の領域（`spec/detail/`）に書いて残します。
