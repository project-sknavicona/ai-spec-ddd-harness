//! 工程ごとの主な用語を、身近なものに例えて説明する。

use super::super::escape::esc;
use crate::specification::domain::bundle::Stage;

/// 用語 1 つの例え。
struct Analogy {
    term: &'static str,
    like: &'static str,
    same: &'static str,
    different: &'static str,
}

fn analogies_of(stage: Stage) -> &'static [Analogy] {
    match stage {
        Stage::Field => &[
            Analogy { term: "検査範囲", like: "健康診断の「受ける検査の一覧」", same: "何を検査し、何を検査しないかを、最初に決めておく。", different: "検査しないもの（検査対象外）にも、代わりにどう確認するかを書き添える。" },
            Analogy { term: "層", like: "建物の階", same: "上の階は下の階を使ってよいが、下の階は上の階を知らない（依存は一方向）。", different: "階の数は 4 つに決まっていて、どの階に置くかはフォルダーの場所で決まる。" },
            Analogy { term: "目視", like: "手書きの書類を読んで台帳に書き写す係", same: "機械で読めないファイルを読み、読んだ結果を出典（ファイルと行）付きで残す。", different: "読むのは人ではなく AI。だから人が 1〜2 件、元のファイルと照らして確認する。" },
        ],
        Stage::Strategy => &[
            Analogy { term: "コンテキスト", like: "会社の部署", same: "同じ用語でも部署ごとに意味が違う（経理の「伝票」と倉庫の「伝票」）。コンテキストごとに用語と規則を持つ。", different: "部署どうしは自由に話せるが、コンテキストのコードは、宣言した関係の向きにしか参照できない。" },
            Analogy { term: "関係", like: "部署のあいだの書類のやり取りの窓口", same: "何を渡すか（値）と、どちらからどちらへ渡すか（向き）が決まっている。", different: "両方向に関係を作ると、どちらのコードからも相手のコードを参照できるようになり、分けた意味が小さくなる（図の赤の破線）。" },
            Analogy { term: "流れと通しの約束", like: "宅配便の追跡番号", same: "荷物（値）が部署から部署へ転送されても、最初から最後まで同じ番号で追える。", different: "追跡番号だけでなく、値の書き方や丸め方まで「ずれを許さない」と約束する（許容差）。" },
        ],
        Stage::Model => &[
            Analogy { term: "集約", like: "銀行の口座", same: "残高と入出金の記録は、一緒に扱わないと辻褄が合わなくなる。そのまとまりが集約。", different: "お金とは限らない。そのシステムが管理する物（注文・予約・環境など）が、まとまりの単位になる。" },
            Analogy { term: "不変条件", like: "「残高はマイナスにならない」という口座のルール", same: "いつ見ても成り立っていなければならないルール。", different: "「〜のときだけ〜できる」のように、条件付きのルールも多い。" },
            Analogy { term: "方針", like: "窓口の手順書", same: "どの順に、何をするかを決める。", different: "結果としていつも成り立つこと（不変条件）とは分けて書く。手順を変えても不変条件は守る。" },
        ],
        Stage::Feature => &[
            Analogy { term: "要求", like: "注文書の 1 行", same: "システムがしなければならないことを、1 つずつ書く。", different: "「〜とき、システムは〜しなければならない」の決まった形で書く。" },
            Analogy { term: "受入基準", like: "検品の合格条件", same: "前提・操作・結果が揃えば合格、と決めておく。", different: "確認するのは人ではなく自動のテスト。受入基準ごとに、その名前のテストが要る。" },
            Analogy { term: "共通の理由", like: "まとめての稟議（りんぎ）", same: "同じ理由のものを、1 つずつではなく、まとめて決裁する。", different: "まとめた中に別の判断（補足に書いた決定）が無いかは、別に確認する。" },
        ],
        Stage::Verify => &[
            Analogy { term: "受領証", like: "検品の記録票", same: "いつ、どのコミットで、どの受入基準が合格したかを残す。", different: "記録したコマンドが、別の所で作った結果を読み込むと、その分は誰がどこで検品したか分からない。" },
            Analogy { term: "受入基準", like: "検品の合格条件", same: "前提・操作・結果が揃えば合格。", different: "1 つでも不合格や未実行があれば、承認できない。" },
            Analogy { term: "AI レビュー", like: "社内の別の担当者による下読み", same: "書いた AI とは別の AI が、食い違いや抜けを指摘する。", different: "指摘を直さずに残すこともある。残すなら、その理由を人が受け入れるかを決める。" },
        ],
        Stage::Change | Stage::Principles => &[],
    }
}

/// 例えの囲み。変更要求では空。
pub fn analogies(stage: Stage) -> String {
    let card = |analogy: &Analogy| {
        format!(
            "<div class=\"an\"><div class=\"an-t\">{}</div><div class=\"an-a\">例えるなら：<b>{}</b></div><div class=\"an-l\">✓ 似ている所：{}</div><div class=\"an-u\">× 当てはまらない所：{}</div></div>",
            esc(analogy.term),
            esc(analogy.like),
            esc(analogy.same),
            esc(analogy.different)
        )
    };
    let cards: String = analogies_of(stage).iter().map(card).collect();
    if cards.is_empty() {
        return cards;
    }
    format!("<details class=\"ans\" open><summary>はじめての人へ：このページの主な用語を、例えで</summary><div class=\"an-g\">{cards}</div></details>")
}
