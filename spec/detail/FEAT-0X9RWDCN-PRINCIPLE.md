---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0X9RWDCN-PRINCIPLE, blob: a384e98d60409a6fde35cf407fe0bcaad3d03cd0 }
---
# FEAT-0X9RWDCN-PRINCIPLE の詳細

## AI が決めたこと

### spec/principles.yaml の形

```yaml
format: sdh/principles@1
principles:
  - id: PRN-0001-KEEP
    statement: 利用者のデータは、確認なしに削除しない
    rationale: 削除したデータは復元できない
    stories: [STORY-0001]
    doubts: []        # 迷った点。無ければ空の一覧
```

要求は `principles: [PRN-0001-KEEP]` で参照する。

### 審査の進め方

- 1 回の y/N で、表示した内容をまとめて確定する。原則を 1 つずつ選ぶ操作は作らない。違うと思う原則があれば n と答え、AI に直させる。
- 直した原則は、直した後の文だけを示す。記録は文のハッシュ値だけを持つので、直す前の文は git の履歴で見る。

### 表示

- 候補は「新しい原則」か「直した原則」かを付けて、ID・文・理由・迷った点の順に出す。
- 迷った点が無ければ「迷った点：なし」と出す。

## 限界

- マージで原則の審査の記録が片方の内容になると、もう片方で確定した原則は候補に戻り、人が審査し直す。
