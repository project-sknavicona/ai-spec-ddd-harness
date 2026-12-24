---
format: sdh/decision@1
id: ADR-0002-EXTERNAL-LIST
title: 外部のソフトは検査範囲の一覧に書き、仕様書のコピーは置かない
relates_to: [EXTERNAL-SNAPSHOT, foundation, specification, attestation, verdict, confirmation, gate, showcase, procedure]
rejected:
  - { option: Claude Code・VOICEVOX などを外部のコンテキストとして書き、仕様書のコピーのハッシュ値を検査する, reason: git・コンテナ・テストの出力などは、1 つのファイルとして配られる仕様書が無い。一部だけをコピーで検査すると、ほかも検査していると誤解される }
---
# ADR-0002-EXTERNAL-LIST 外部のソフトは検査範囲の一覧に書き、仕様書のコピーは置かない

- 日付：2026-12-24

## 背景

sdh は、Claude Code・git・GitHub・VOICEVOX・コンテナの実行環境・各言語のテストの出力を使う。人は、前提にする外部を今と同じにすると答えた（STORY-0001）。

## 選んだもの

使っている操作を `spec/field.yaml` の `external_contracts` に書き、実例を使うテストで確認する。

## 選ばなかったもの

先頭の `rejected` のとおり。

## 結果

相手の仕様が変わったことは、実例を使うテストではなく、実際に動かしたときに分かる。Claude Code と VOICEVOX は、検証のときに実際のものを動かして確認する。
