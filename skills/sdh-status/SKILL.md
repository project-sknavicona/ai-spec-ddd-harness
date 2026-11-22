---
name: sdh-status
description: 作業の再開・引き継ぎの入口。sdh status で工程の位置と審査・承認の状態を確かめ、次にすることを示す。どの工程にいても使える。
---

# 工程の位置と次にすること（sdh-status）

## 手順

1. `sdh status` を実行します。
2. 「次にすること」が審査か承認なら、人に、端末でそのコマンドを実行するよう伝えます。AI は `sdh examine`・`sdh approve` を実行しません（フックが止めます）。
3. 「次にすること」が書く工程なら、その工程の skill（下の表）を示します。

| まとまり | 書く工程の skill |
|---|---|
| field | sdh-field |
| strategy | sdh-strategy |
| model | sdh-model |
| feature:<ID> | sdh-feature |
| verify:<ID> | sdh-implement → sdh-verify |
| change:<ID> | sdh-change |

## 人に出すもの

01 の P7 に従います。人に示すのは、人が決めることの問いと、その答えに要る材料だけです。やったことの一覧や、道具が確かめて通ったことは出しません（聞かれたら出します）。詳細は AI の領域（`spec/detail/`）に書いて残します。
