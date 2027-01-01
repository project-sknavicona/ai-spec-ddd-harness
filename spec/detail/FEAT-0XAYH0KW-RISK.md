---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0XAYH0KW-RISK, blob: 54ebae2c35b8d575158272b161e93155a44b36af }
---
# FEAT-0XAYH0KW-RISK の詳細

## AI が決めたこと

- 容認は、内容と位置が同じ指摘のうち、容認したレベル以下のものに当てる。後でレベルが上がった指摘は、残ったリスクに戻る。
- `sdh status` は、レベルの無い指摘と気になったことの数を出さない。数は `sdh complete` の承諾の前にだけ出す。
- 残ったリスクは、レベルの高い順に並べる。
- 期限を過ぎた容認は「期限切れ」と示し、残ったリスクに戻す。作業は止めない。
- 委任の無い作業では、`sdh status` は記録の日時で絞らず、すべての工程成果物の残ったリスクを出す。
- `sdh accept` と `sdh complete` の `-y` は、`-h` の一覧に出さない（`sdh delegate` と同じ）。
