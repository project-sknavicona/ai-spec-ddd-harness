//! git のマージの途中の、確認の記録と、工程の順の検査。
//! 本物の git でマージを始める。Bash の実行の間の変化は、テストが代わりに起こす。

use super::after_bash::around;
use super::project::*;
use crate::support::Workspace;
use crate::support::merging::*;
use crate::support::spec_project::{feature, real_ids};
use sdh::gate::application::gate_inputs::GateInputs;
use sdh::specification::application::load::load;

const FEATURE: &str = "spec/features/FEAT-0001.yaml";
const MODEL_APPROVAL: &str = "spec/approvals/model.yaml";
const MODEL_REVIEW: &str = "spec/reviews/model.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const MERGE_ADVICE: &str = "sdh merge-records で合わせて";

/// 機能仕様の承認が無く、検査範囲のコードと委任が 1 件ある案件。両側を変えたところまで進める。
fn diverging(ours: Change, theirs: Change) -> Workspace {
    let w = with_feature();
    w.write("src/a.go", "a\n").write("src/b.go", "1\n2\n3\n4\n5\n6\n7\n8\n9\n").write(FIELD_RECORD, "x: 前\n");
    write_delegations(&w, &[delegation("STORY-0001", 1)]);
    w.init_git("h@x");
    diverged(&w, ours, theirs);
    w
}

/// 両側を変えて、マージの途中にした案件。
fn merging(ours: Change, theirs: Change) -> Workspace {
    let w = diverging(ours, theirs);
    start_merge(&w);
    w
}

/// 委任を 1 件足す処理。
fn delegating(story: &'static str, day: u32) -> impl Fn(&Workspace) {
    move |w| write_delegations(w, &[delegation("STORY-0001", 1), delegation(story, day)])
}

/// 実行の間に sdh merge-records を動かす。
fn merge_records(w: &Workspace) {
    let output = w.sdh(&["merge-records"]);
    println!("実際: sdh merge-records 終了コード={}\n{}", output.code, output.stdout);
    assert_eq!(output.code, 0);
}

/// change の間に起きたことへの、差し戻しの理由。
fn reason(w: &Workspace, change: impl FnOnce()) -> String {
    blocked(&around(w, change)).expect("差し戻していない")
}

#[test]
fn ac_0017_58_merge_clean() {
    let theirs = |w: &Workspace| {
        delegating("STORY-0002", 2)(w);
        w.write(MODEL_APPROVAL, "x: 相手\n").write(".sdh/attest/a.json", "{}\n").write("src/a.go", "相手\n");
        w.write(FEATURE, real_ids(&feature("FEAT-0001", "")) + "# 相手\n");
    };
    let w = diverging(&nothing, &theirs);
    assert_silent(&around(&w, || start_merge(&w)));
    assert_eq!((w.git(&["ls-files", "-u"]), w.read("src/a.go")), (String::new(), "相手\n".into()));
}

#[test]
fn ac_0017_59_merge_conflicted() {
    let both = |story: &'static str, day| {
        move |w: &Workspace| {
            delegating(story, day)(w);
            w.write(FEATURE, real_ids(&feature("FEAT-0001", "")).replacen("title: ", &format!("title: {story}"), 1));
        }
    };
    let w = diverging(&both("STORY-0002", 2), &both("STORY-0003", 3));
    assert_silent(&around(&w, || start_merge(&w)));
    assert!(w.read(DELEGATIONS).contains("<<<<<<<") && w.read(FEATURE).contains("<<<<<<<"));
}

#[test]
fn ac_0017_60_merge_mixed() {
    let lines = |first: &str, last: &str| format!("first: {first}\n{}last: {last}\n", "# 同じ行\n".repeat(8));
    let w = with_feature();
    w.write(MODEL_APPROVAL, lines("前", "前")).init_git("h@x");
    let write = |text: String| move |w: &Workspace| assert!(w.write(MODEL_APPROVAL, &text).path().exists());
    diverged(&w, &write(lines("自分", "前")), &write(lines("前", "相手")));
    let reason = reason(&w, || start_merge(&w));
    assert_eq!(w.read(MODEL_APPROVAL), lines("自分", "相手"));
    assert!(reason.contains(MODEL_APPROVAL) && reason.contains("sdh merge-records") && !reason.contains("git checkout"));
    assert_silent(&around(&w, || merge_records(&w)));
}

#[test]
fn ac_0017_61_merge_chosen() {
    let w = merging(&delegating("STORY-0002", 2), &delegating("STORY-0003", 3));
    let choose = |side: &str| {
        w.git(&["checkout", side, "--", DELEGATIONS]);
    };
    let add = || {
        let mut added = [("STORY-0001", 1), ("STORY-0002", 2), ("STORY-0003", 3)].map(|(story, day)| delegation(story, day)).to_vec();
        added.push(delegation("STORY-0004", 4));
        write_delegations(&w, &added);
    };
    let changes: [&dyn Fn(); 3] = [&|| choose("--ours"), &|| choose("--theirs"), &add];
    for change in changes {
        let reason = reason(&w, change);
        assert!(reason.contains(DELEGATIONS) && reason.contains("sdh merge-records"));
    }
}

#[test]
fn ac_0017_62_merge_panel() {
    const PANEL: &str = "spec/panels/verify.yaml";
    let side = |result: &'static str, story: &'static str, day| {
        move |w: &Workspace| {
            delegating(story, day)(w);
            let panel = panel_text("verify", result, 1, "").replace("STORY-0001", story);
            w.write(PANEL, format!("{panel}delegation: \"{at}\"\nat: \"{at}\"\n", at = on(day)));
        }
    };
    let w = merging(&side("rejected", "STORY-0002", 2), &side("approved", "STORY-0003", 3));
    merge_records(&w);
    assert_eq!(delegated(&w).len(), 3);
    let reason = reason(&w, || {
        w.git(&["checkout", "--theirs", "--", PANEL]);
    });
    assert!(reason.contains(PANEL));
    // 委任も残っていて、合議の記録としては正しい。それでも、通らなかった回数が消えるので差し戻す
    let loaded = load(w.path()).unwrap_or_else(|_| panic!("spec/ がありません"));
    assert!(w.read(PANEL).contains("approved") && Confirmed::default().is_panel_record(&loaded, PANEL));
}

#[test]
fn ac_0017_63_merge_deleted() {
    let w = merging(&nothing, &|w| {
        w.write(MODEL_APPROVAL, "x: 相手\n");
    });
    let reason = reason(&w, || w.remove(MODEL_APPROVAL));
    assert!(reason.contains("spec/approvals/model.yaml は sdh コマンドだけが書く記録です。AI は消しません") && reason.contains("sdh merge-records"));
    assert_silent(&around(&w, || {}));
}

#[test]
fn ac_0017_64_merge_undecided() {
    let unreadable = |w: &Workspace| {
        w.write(DELEGATIONS, "delegations: [\n");
    };
    let w = diverging(&delegating("STORY-0002", 2), &unreadable);
    assert_silent(&around(&w, || start_merge(&w)));
    assert!(w.read(DELEGATIONS).contains("<<<<<<<"));
    assert_silent(&around(&w, || {
        w.git(&["checkout", "--ours", "--", DELEGATIONS]);
    }));
    let reason = reason(&w, || delegating("STORY-0009", 9)(&w));
    assert!([DELEGATIONS, "相手の側", "人に直してもらって"].iter().all(|text| reason.contains(text)));
    assert!(!reason.contains(MERGE_ADVICE) && !reason.contains("git checkout"));
}

#[test]
fn ac_0017_65_merge_write() {
    let w = merging(&delegating("STORY-0002", 2), &delegating("STORY-0003", 3));
    for name in ["Write", "Edit", "MultiEdit"] {
        let tool = Tool { name, ..write_to(DELEGATIONS) };
        assert!(denied(&tool.before(&w, &Confirmed::default())).is_some());
    }
}

#[test]
fn ac_0017_66_merge_conflict_stage() {
    let both = |side: &'static str| {
        move |w: &Workspace| {
            w.write("src/a.go", format!("{side}\n")).write(FEATURE, real_ids(&feature("FEAT-0001", "")) + "# " + side + "\n");
        }
    };
    let w = merging(&both("自分"), &both("相手"));
    let edit = |path| denied(&Tool { name: "Edit", ..write_to(path) }.before(&w, &Confirmed::default()));
    assert_eq!((edit("src/a.go"), edit(FEATURE)), (None, None));
    let refused = edit("src/b.go").expect("拒否していない");
    // マージの途中でないときと同じ理由
    let plain = diverging(&nothing, &nothing);
    assert_eq!(Some(refused), denied(&Tool { name: "Edit", ..write_to("src/b.go") }.before(&plain, &Confirmed::default())));
    assert_silent(&around(&w, || {
        w.write("src/a.go", "両方\n").git(&["add", "src/a.go"]);
    }));
    assert_eq!(edit("src/a.go"), None);
}

/// 両側が src/b.go の離れた行を変えた案件。相手の側は、委任も足す。
fn with_auto_merged() -> Workspace {
    let replace = |from: &'static str, to: &'static str| {
        move |w: &Workspace| {
            w.write("src/b.go", w.read("src/b.go").replace(from, to));
        }
    };
    merging(&replace("1\n", "自分\n"), &|w| {
        replace("9\n", "相手\n")(w);
        delegating("STORY-0002", 2)(w);
    })
}

#[test]
fn ac_0017_67_merge_changed() {
    let w = with_auto_merged();
    let merged = w.read("src/b.go");
    assert!(merged.starts_with("自分\n") && merged.ends_with("相手\n"));
    assert!(
        reason(&w, || {
            w.write("src/b.go", merged + "足した\n");
        })
        .contains("src/b.go")
    );
}

#[test]
fn ac_0017_68_merge_other() {
    let theirs = |w: &Workspace| {
        w.write("src/b.go", "相手\n");
        delegating("STORY-0002", 2)(w);
    };
    let rewrite = |w: &Workspace| {
        for path in ["src/b.go", DELEGATIONS] {
            w.write(path, w.read(path));
        }
    };
    let without_auto_merge = merging(&nothing, &theirs);
    without_auto_merge.git(&["update-ref", "-d", "AUTO_MERGE"]);
    let two_heads = merging(&nothing, &theirs);
    add_second_head(&two_heads);
    for (w, blocks_records) in [(&without_auto_merge, false), (&two_heads, true)] {
        let reason = reason(w, || rewrite(w));
        assert!(reason.contains("src/b.go"));
        assert_eq!(reason.contains(DELEGATIONS), blocks_records);
    }
    // どちらもそろっていれば、対象にしない
    let usual = merging(&nothing, &theirs);
    assert_silent(&around(&usual, || rewrite(&usual)));
}

#[test]
fn ac_0017_69_merge_receipt() {
    let [a, b, c] = [".sdh/attest/a.json", ".sdh/attest/b.json", ".sdh/attest/c.json"];
    for (removed, is_blocked) in [(a, false), (b, true), (c, true)] {
        let w = with_feature();
        w.write(a, "{}\n").write(b, "{}\n").write(c, "{}\n").init_git("h@x");
        diverged(
            &w,
            &|w| {
                w.write(b, "{ }\n");
            },
            &|w| [a, b].iter().for_each(|path| w.remove(path)),
        );
        start_merge(&w);
        // 消えたものを戻してから、実行の間に消す
        w.write(a, "{}\n").write(b, "{ }\n");
        let output = around(&w, || w.remove(removed));
        match blocked(&output) {
            Some(reason) => assert!(is_blocked && reason.contains(removed)),
            None => assert!(!is_blocked),
        }
    }
}

/// 相手だけが足した受領証と環境の記録も、消せば差し戻す。自分の側が消したものは、手順で消すので対象にしない。
#[test]
fn records_added_by_theirs_are_not_deleted_silently() {
    let [receipt, environment, removed] = [".sdh/attest/new.json", ".sdh/env/linux.json", ".sdh/env/old.json"];
    let w = with_feature();
    w.write(removed, "{}\n").init_git("h@x");
    diverged(&w, &|w| w.remove(removed), &|w| {
        w.write(receipt, "{}\n").write(environment, "{}\n").write(removed, "{ }\n");
    });
    start_merge(&w);
    let reason = reason(&w, || [receipt, environment, removed].iter().for_each(|path| w.remove(path)));
    assert!(reason.contains(receipt) && reason.contains(environment) && !reason.contains(removed));
}

/// 組の内容を決められなくても、相手が削除した AI レビューを git が消しただけなら差し戻さない。
#[test]
fn a_review_deleted_by_theirs_is_allowed_even_if_undecided() {
    const PANEL: &str = "spec/panels/model.yaml";
    let w = with_feature();
    w.write(MODEL_REVIEW, "x: 前\n").init_git("h@x");
    let ours = |w: &Workspace| {
        w.write(PANEL, "votes: [\n");
    };
    let theirs = |w: &Workspace| {
        w.write(PANEL, "result: approved\n").remove(MODEL_REVIEW);
    };
    diverged(&w, &ours, &theirs);
    assert_silent(&around(&w, || start_merge(&w)));
    assert!(!w.join(MODEL_REVIEW).exists());
}

/// 組の内容を決められず、相手が削除していない AI レビューを消したら、人に直してもらうよう案内する。
#[test]
fn deleting_an_undecided_review_asks_a_person() {
    const PANEL: &str = "spec/panels/model.yaml";
    let w = with_feature();
    w.write(MODEL_REVIEW, "x: 前\n").init_git("h@x");
    let panel = |text: &'static str| {
        move |w: &Workspace| {
            w.write(PANEL, text);
        }
    };
    diverged(&w, &panel("votes: [\n"), &panel("result: approved\n"));
    start_merge(&w);
    let reason = reason(&w, || w.remove(MODEL_REVIEW));
    assert!(reason.contains(MODEL_REVIEW) && reason.contains("人に直してもらって") && !reason.contains(MERGE_ADVICE));
}

#[test]
fn ac_0017_70_merge_review() {
    let theirs = |w: &Workspace| {
        w.write(MODEL_APPROVAL, "x: 相手\n");
    };
    let ours = |w: &Workspace| {
        w.write(MODEL_APPROVAL, "x: 自分\n").write(MODEL_REVIEW, "x: 自分\n");
    };
    let w = merging(&ours, &theirs);
    assert!(w.join(MODEL_REVIEW).exists());
    assert_silent(&around(&w, || merge_records(&w)));
    assert!(!w.join(MODEL_REVIEW).exists());
}

#[test]
fn ac_0017_71_merge_review_deleted() {
    const REVIEW: &str = "spec/reviews/field.yaml";
    let w = with_feature();
    w.write(REVIEW, "x: 前\n").init_git("h@x");
    diverged(&w, &nothing, &nothing);
    start_merge(&w);
    let reason = reason(&w, || w.remove(REVIEW));
    assert!(reason.contains(REVIEW) && reason.contains(MERGE_ADVICE));
    merge_records(&w);
    assert_eq!(w.read(REVIEW), "x: 前\n");
}

#[test]
fn ac_0017_72_merge_untouched() {
    let w = merging(&nothing, &nothing);
    let written = |path: &str| {
        reason(&w, || {
            w.write(path, "x: 手で書いた\n");
        })
    };
    let changed = written(FIELD_RECORD);
    assert!(changed.contains(FIELD_RECORD) && changed.contains(MERGE_ADVICE));
    merge_records(&w);
    let added = written(MODEL_APPROVAL);
    assert!(added.contains(MODEL_APPROVAL) && added.contains("書き換えを元に戻し") && !added.contains(MERGE_ADVICE));
}
