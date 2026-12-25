//! sdh attest：テストのコマンドを実行し、受領証を残す。

use std::io::Write;
use std::path::Path;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP};
use crate::attestation::application::attest::{self, AttestNotice, AttestRequest, Attested};
use crate::attestation::domain::outcome::AcceptanceResult;
use crate::attestation::domain::receipt::Receipt;
use crate::foundation::domain::args::CommandOptions;
use crate::observation::application::observe::observe;
use crate::observation::domain::fact::Fact;
use crate::specification::application::load::{LoadedSpec, load};

const USAGE: &str = "使い方: sdh attest [--root <パス>] [--junit <XML の場所>]... -- <テストのコマンド>
  例：sdh attest -- go test -json ./...
  例：sdh attest -- cargo test
  例：sdh attest --junit 'target/surefire-reports/*.xml' -- mvn -q test
  例：sdh attest --junit report.xml -- pytest --junitxml=report.xml
  例：sdh attest --coverage cover.out --lint vet.json -- sh -c 'go vet -json ./... 2> vet.json; go test -json -coverprofile=cover.out ./...'";

const JUNIT_HELP: &str = "テストのコマンドが書く JUnit の XML の場所（リポジトリの根からの相対。* を使える。何度でも書ける）";
const COVERAGE_HELP: &str =
    "カバレッジのファイル（Go の coverprofile・LCOV・Cobertura・JaCoCo の XML。テストのコマンドの後に読む。何度でも書ける）";
const LINT_HELP: &str = "静的解析の結果のファイル（SARIF・go vet -json・cargo clippy --message-format=json・ESLint の JSON。テストのコマンドの後に読む。何度でも書ける）";

/// [注意] の行に書く、コミットしていないファイルの数の上限。
const SHOWN_FILES: usize = 5;

/// tool_version は、実行している sdh のバージョン。
pub fn attest(args: &[String], tool_version: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    attest_observed(args, tool_version, &|loaded| observe(loaded, tool_version).facts, stdout, stderr)
}

/// [`attest()`] と同じ。案件を観測する関数を渡して、観測事実を決められるようにしたもの。
pub fn attest_observed(
    args: &[String],
    tool_version: &str,
    observe: &dyn Fn(&LoadedSpec) -> Vec<Fact>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let options = CommandOptions::new("attest")
        .stop_at_first_positional()
        .text("root", ".", ROOT_HELP)
        .repeated("junit", JUNIT_HELP)
        .repeated("coverage", COVERAGE_HELP)
        .repeated("lint", LINT_HELP);
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    if given.positional().is_empty() {
        let _ = writeln!(stderr, "{USAGE}");
        return EXIT_USAGE;
    }
    let loaded = match load(Path::new(given.text("root"))) {
        Ok(loaded) => loaded,
        Err(e) => {
            let _ = writeln!(stderr, "{e}。--root でリポジトリの根を指定してください");
            return EXIT_USAGE;
        }
    };
    let request = AttestRequest {
        command: given.positional().to_vec(),
        junit: given.values("junit").to_vec(),
        coverage: given.values("coverage").to_vec(),
        lint: given.values("lint").to_vec(),
    };
    let attested = attest::attest(&loaded, &observe(&loaded), &request, tool_version, &mut |notice| {
        let _ = stderr.write_all(&notice_text(notice, &request));
    });
    match attested {
        Ok(attested) => {
            let _ = write!(stdout, "{}", summary(&attested));
            let failed = attested.receipt.exit_code != 0 || attested.receipt.count(&AcceptanceResult::Fail) > 0;
            if failed { EXIT_FAIL } else { EXIT_OK }
        }
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            EXIT_USAGE
        }
    }
}

/// 標準エラーに書く内容。
fn notice_text(notice: AttestNotice, request: &AttestRequest) -> Vec<u8> {
    let line = match notice {
        AttestNotice::CommandStderr(bytes) => return bytes,
        AttestNotice::NoJunitFile => format!(
            "テストの実行の後に書かれた JUnit の XML が、{} にありません。テストのコマンドが XML を書くか、場所が合っているかを確認してください",
            request.junit.join("・")
        ),
        AttestNotice::NoTestResult => "テストごとの結果を読めませんでした（go test -json・cargo test の出力ではない）。それ以外のテストは、--junit で JUnit の XML の場所を渡してください。受入基準ごとの合否は not_run になります".into(),
        AttestNotice::UnreadableCoverage { file, reason } => format!("カバレッジ {file} を読めません：{reason}"),
        AttestNotice::UnreadableLint { file, reason } => format!("静的解析の結果 {file} を読めません：{reason}"),
    };
    (line + "\n").into_bytes()
}

/// 標準出力に書く要約。
fn summary(attested: &Attested) -> String {
    let receipt = &attested.receipt;
    let total = receipt.results.len();
    let [pass, fail, not_run] = [AcceptanceResult::Pass, AcceptanceResult::Fail, AcceptanceResult::NotRun].map(|result| receipt.count(&result));
    let with_evidence = receipt.results.keys().filter(|id| receipt.has_evidence(id)).count();
    let mut lines = vec![];
    if receipt.dirty {
        lines.push(dirty_warning(&attested.uncommitted));
    }
    lines.push(format!("受領証：{}（受入基準 {total} 件：pass {pass}、fail {fail}、not_run {not_run}）", attested.path));
    lines.push(format!("  合格の根拠（テストが出力した、確認した値）：受入基準 {total} 件のうち {with_evidence} 件"));
    lines.push(coverage_line(receipt));
    lines.push(lint_line(receipt));
    let unpassed = receipt.results.iter().filter(|(_, result)| **result != AcceptanceResult::Pass);
    lines.extend(unpassed.map(|(id, result)| format!("  {id}：{}", result.name())));
    lines.join("\n") + "\n"
}

fn dirty_warning(uncommitted: &[String]) -> String {
    let shown = uncommitted.iter().take(SHOWN_FILES).map(String::as_str).collect::<Vec<_>>().join("、");
    let rest = match uncommitted.len().saturating_sub(SHOWN_FILES) {
        0 => String::new(),
        more => format!(" ほか {more} 件"),
    };
    format!(
        "[注意] コミットしていない変更があるので、この受領証は承認と照合には使えません。コミットしてから、sdh attest をやり直してください：{shown}{rest}"
    )
}

fn coverage_line(receipt: &Receipt) -> String {
    match &receipt.coverage {
        Some(coverage) => {
            let total = coverage.total();
            format!("  カバレッジ：{:.1}%（{} / {} {}。{}）", total.percent(), total.hit, total.total, coverage.unit, coverage.format)
        }
        None => "  カバレッジ：記録していません（--coverage でカバレッジのファイルを渡す）".into(),
    }
}

fn lint_line(receipt: &Receipt) -> String {
    match &receipt.lint {
        Some(lint) => format!("  静的解析：{}。指摘 {} 件", lint.tools.join("・"), lint.findings.len()),
        None => "  静的解析：記録していません（--lint で静的解析の結果のファイルを渡す）".into(),
    }
}
