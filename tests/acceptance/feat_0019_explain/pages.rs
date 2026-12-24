//! 例の案件の資料のページを作る。サーバーのパスごとに、同じ中身を返す関数を置く。

use regex::Regex;
use sdh::attestation::application::receipts::current_receipt;
use sdh::confirmation::application::project::ConfirmedProject;
use sdh::observation::application::observe::observe;
use sdh::observation::domain::fact::Fact;
use sdh::showcase::application::explain::{Collected, Confirmations, collect};
use sdh::showcase::application::explain_base::baseline;
use sdh::showcase::domain::materials::{
    Baseline, Materials, PastResolution, RecordedFile, ReviewRecord, Signoff, SignoffRecord, StageMaterial,
};
use sdh::showcase::presentation::explain::detail::compared_page;
use sdh::showcase::presentation::explain::frame::with_notice;
use sdh::showcase::presentation::explain::overview::overview_page;
use sdh::showcase::presentation::explain::sheet::checks::checks_page;
use sdh::showcase::presentation::explain::sheet::combined::combined_sheet;
use sdh::showcase::presentation::explain::sheet::sheet_page;
use sdh::specification::application::load::{LoadedSpec, load};
use sdh::specification::domain::bundle::{BundleName, Stage, bundle_names};
use sdh::specification::domain::content_digest::ContentDigest;
use sdh::verdict::domain::decision_point::DecisionPoint;

use crate::support::confirming::{Confirming, VERSION, bundle, collector};

/// 判定の結果と確認の記録を、confirmation から受け取って、資料の型に直す。
struct FromConfirmation;

impl Confirmations for FromConfirmation {
    fn signoffs(&self, loaded: &LoadedSpec) -> Vec<Signoff> {
        let project = ConfirmedProject::new(loaded);
        let signoff = |name: &BundleName| {
            let evaluated = project.evaluate(name);
            let record = evaluated.record.as_ref().map(|record| SignoffRecord {
                kind: record.signoff_kind(),
                by: record.by.clone(),
                at: record.at.clone(),
                files: record.files.iter().map(|file| RecordedFile { path: file.path.clone(), digest: ContentDigest::written(&file.blob) }).collect(),
            });
            Signoff { state: evaluated.to_state(name), record }
        };
        bundle_names(&loaded.spec).iter().map(signoff).collect()
    }

    fn is_delegated(&self, _: &LoadedSpec) -> bool {
        false
    }

    fn decision_points(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String> {
        collector().judged(loaded, None).decision_points(bundle)
    }

    fn resolutions(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Vec<PastResolution> {
        let records = ConfirmedProject::new(loaded).records.resolutions(bundle).unwrap();
        let past = |r: &sdh::confirmation::domain::resolution::Resolution| PastResolution {
            key: r.key.clone(),
            fixed: !r.is_accepted(),
            note: r.note.clone(),
            by: r.by.clone(),
            at: r.at.clone(),
        };
        records.entries.iter().map(past).collect()
    }

    fn review(&self, _: &LoadedSpec) -> Option<ReviewRecord> {
        None
    }

    fn facts(&self, loaded: &LoadedSpec) -> Vec<Fact> {
        observe(loaded, VERSION).facts
    }
}

/// 今の案件から集めた材料。
pub struct Viewed {
    loaded: LoadedSpec,
    collected: Collected,
}

impl Viewed {
    pub fn new(project: &Confirming) -> Viewed {
        let loaded = load(project.0.path()).unwrap_or_else(|_| panic!("spec/ がありません"));
        let collected = collect(&loaded, &current_receipt(project.0.path()), &FromConfirmation);
        assert!(collected.failures.is_empty(), "資料を作れない工程がある: {:?}", collected.failures);
        Viewed { loaded, collected }
    }

    pub fn given(&self) -> &Materials {
        &self.collected.materials
    }

    fn stage(&self, name: &str) -> &StageMaterial {
        self.given().stage(&bundle(name)).unwrap_or_else(|| panic!("{name} の材料が無い"))
    }

    fn base(&self, stage: &StageMaterial) -> Option<Baseline> {
        baseline(&self.loaded, self.given(), stage, None, &FromConfirmation).unwrap()
    }

    /// `/j/`：全部の工程の要判断事項の一覧。
    pub fn all_decisions(&self) -> String {
        let stages = self.given().stages.iter().filter(|stage| stage.name.stage() != Stage::Change);
        let page = |stage| (stage, with_notice(&sheet_page(self.given(), stage, self.base(stage).as_ref()).html, ""));
        combined_sheet(self.given(), &stages.map(page).collect::<Vec<_>>())
    }

    /// `/b/change:<ID>`：変更要求のページ。
    pub fn change(&self, id: &str) -> String {
        let stage = self.stage(&format!("change:{id}"));
        sheet_page(self.given(), stage, self.base(stage).as_ref()).html
    }

    /// `/s/<工程>`：工程の概要。
    pub fn overview(&self, name: &str) -> String {
        overview_page(self.given(), self.stage(name))
    }

    /// `/d/<工程>/*`：工程の全文。
    pub fn full_text(&self, name: &str) -> String {
        let stage = self.stage(name);
        compared_page(self.given(), stage, "*", self.base(stage).as_ref()).html
    }

    /// `/c/<工程>`：審査・承認の状態に関わらず、要判断事項を出すページ。
    pub fn checks(&self, name: &str) -> String {
        checks_page(self.given(), self.stage(name))
    }
}

/// HTML から、画面に出る文字だけを取り出す。
pub fn text(html: &str) -> String {
    let unseen = Regex::new(r"(?s)<style.*?</style>|<script.*?</script>|<title.*?</title>").unwrap();
    let shown = Regex::new(r"<[^>]*>").unwrap().replace_all(&unseen.replace_all(html, ""), "").replace('\u{a0}', " ");
    shown.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// 要判断事項の問いの文。出る順。
pub fn titles(html: &str) -> Vec<String> {
    Regex::new(r#"(?s)<div class="qq">(.*?)</div>"#).unwrap().captures_iter(html).map(|found| text(&found[1])).collect()
}

/// 要チェック項目のページ（`/c/<工程>`）の問いの文。出る順。
pub fn check_titles(html: &str) -> Vec<String> {
    let list = html.split_once("<ol class=\"checks\">").map_or("", |(_, list)| list);
    Regex::new(r#"<li>((?:[^<]|</?code>)*) <a class="go""#).unwrap().captures_iter(list).map(|found| text(&found[1])).collect()
}

/// 工程の一覧（`/j/`）のうち、1 つの工程の部分。
pub fn part_of<'a>(page: &'a str, name: &str) -> &'a str {
    let (_, rest) = page.split_once(&format!("\" id=\"{name}\"><div class=\"jsec-h\">")).unwrap_or_else(|| panic!("{name} の部分が無い"));
    rest.split("</section>").next().unwrap()
}

/// 確かめる文がページにあるか。表示もする。
pub fn has(page: &str, want: &str) -> bool {
    let found = page.contains(want);
    println!("実際: 「{want}」がある={found}");
    found
}
