//! FEAT-0010-RECEIPT の受入テスト。

use sdh::specification::domain::record_place::keeps_receipt;

/// 変わっても受領証を引き継げるかを、すべてのパスについて確かめる。
fn expect_carried(paths: &[&str], want: bool) {
    for path in paths {
        println!("実際: {path}={}", keeps_receipt(path));
        assert_eq!(keeps_receipt(path), want, "{path}");
    }
}

#[test]
fn ac_0010_34_files_that_keep_a_receipt() {
    expect_carried(
        &[
            ".sdh/attest/a.json",
            "spec/approvals/a.yaml",
            "spec/examinations/a.yaml",
            "spec/reviews/a.yaml",
            "spec/resolutions/a.yaml",
            ".sdh/explain/readings.yaml",
            "spec/acceptances.yaml",
            "spec/restarts.yaml",
            "spec/delegations.yaml",
            "spec/panels/a.yaml",
            "demo/product.yaml",
            "demo/full.html",
            "demo/story-STORY-0001.html",
            "demo/change-CHG-0001.yaml",
            "demo/.gitignore",
            "demo/assets/a.PNG",
            "demo/assets/b.jpg",
            "demo/assets/c.jpeg",
            "demo/assets/d.gif",
            "demo/assets/e.webp",
            "demo/assets/f.svg",
            "demo/audio/x/1.mp3",
        ],
        true,
    );
}

#[test]
fn ac_0010_35_files_that_do_not_keep_a_receipt() {
    expect_carried(
        &[
            "demo/scenes/main.go",
            "demo/assets/gen.go",
            "demo/assets/data.yaml",
            "demo/index.html",
            "demo/story-x/main.yaml",
            "spec/panels.go",
            "spec/features/FEAT-0001.yaml",
            "src/a.go",
        ],
        false,
    );
}
