//! 確認のコマンドの入出力と、どのコマンドにもある引数の読み方。

use std::fmt::Display;
use std::io::{BufRead, Write};
use std::path::Path;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE};
use crate::confirmation::application::refusal::{Refusal, RefusalKind};
use crate::foundation::domain::date::is_date;
use crate::foundation::infrastructure::git;
use crate::specification::application::load::{LoadedSpec, load};
use crate::specification::domain::bundle::BundleName;

/// 仕様の無いフォルダーを指定したときの文。
pub(super) const NO_SPEC: &str = "spec/ がありません。--root でリポジトリの根を指定してください";

/// 入出力と、人の端末かの確認。
pub struct Console<'a> {
    pub stdin: &'a mut dyn BufRead,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
    /// 人の端末から実行されているか。違えば、その旨の文を返す
    pub check_human: &'a dyn Fn() -> Result<(), String>,
}

/// コマンドの途中で終わるときの終了コード。文は、もう表示してある。
pub(super) struct Stopped(pub i32);

pub(super) type Outcome = Result<(), Stopped>;

pub(super) fn exit_code(outcome: Outcome) -> i32 {
    outcome.map_or_else(|Stopped(code)| code, |()| EXIT_OK)
}

impl Console<'_> {
    /// 標準出力に、改行を付けずに書く。
    pub(super) fn write(&mut self, text: impl Display) {
        let _ = write!(self.stdout, "{text}");
        let _ = self.stdout.flush();
    }

    /// 標準出力に 1 行書く。
    pub(super) fn say(&mut self, line: impl Display) {
        let _ = writeln!(self.stdout, "{line}");
    }

    /// 標準エラーに理由を書き、使い方の誤りとして終わる。
    pub(super) fn unusable(&mut self, reason: impl Display) -> Stopped {
        let _ = writeln!(self.stderr, "{reason}");
        Stopped(EXIT_USAGE)
    }

    /// 確認を受け付けない理由を、種類に合う所へ書いて終わる。
    pub(super) fn refuse(&mut self, refusal: Refusal) -> Stopped {
        let (out, code) = match refusal.kind {
            RefusalKind::Unusable => (&mut *self.stderr, EXIT_USAGE),
            RefusalKind::NotAllowed => (&mut *self.stderr, EXIT_FAIL),
            RefusalKind::NotReady => (&mut *self.stdout, EXIT_FAIL),
        };
        let _ = writeln!(out, "{}", refusal.text);
        Stopped(code)
    }

    /// 人の端末でなければ終わる。
    pub(super) fn require_human(&mut self) -> Outcome {
        (self.check_human)().map_err(|reason| self.unusable(reason))
    }

    /// `[y/N]` の質問をする。y か yes 以外は、いいえとみなす。
    fn ask(&mut self, question: impl Display) -> bool {
        self.write(format_args!("{question} [y/N] "));
        let mut answer = String::new();
        let _ = self.stdin.read_line(&mut answer);
        matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
    }

    /// 質問に「はい」と答えなければ、cancelled を書いて終わる。
    pub(super) fn ask_or_stop(&mut self, question: impl Display, cancelled: &str) -> Outcome {
        if self.ask(question) {
            return Ok(());
        }
        self.say(cancelled);
        Err(Stopped(EXIT_FAIL))
    }

    /// 理由を 1 行読む。空なら聞き直す。入力が終わったら None。
    pub(super) fn read_reason(&mut self) -> Option<String> {
        loop {
            self.write("    理由：");
            let mut line = String::new();
            if !self.stdin.read_line(&mut line).is_ok_and(|size| size > 0) {
                return None;
            }
            if !line.trim().is_empty() {
                return Some(line.trim().to_string());
            }
            self.say("    理由は省略できません。そのままでよいとした理由を書いてください");
        }
    }

    pub(super) fn load(&mut self, root: &str) -> Result<LoadedSpec, Stopped> {
        load(Path::new(root)).map_err(|_| self.unusable(NO_SPEC))
    }

    pub(super) fn bundle(&mut self, name: &str) -> Result<BundleName, Stopped> {
        BundleName::parse(name).map_err(|reason| self.unusable(reason))
    }

    /// `--today` の値。渡されていなければ None。
    pub(super) fn today<'t>(&mut self, given: &'t str) -> Result<Option<&'t str>, Stopped> {
        if given.is_empty() {
            Ok(None)
        } else if is_date(given) {
            Ok(Some(given))
        } else {
            Err(self.unusable(format_args!("--today は YYYY-MM-DD の日付です: {given}")))
        }
    }

    /// 記録に残す人のメールアドレス。role は、分からないときの文に入れる「見直す人」など。
    pub(super) fn who(&mut self, root: &str, role: &str) -> Result<String, Stopped> {
        let who = git::user_email(Path::new(root));
        if who.is_empty() { Err(self.unusable(format_args!("{role}が分かりません。git config user.email を設定してください"))) } else { Ok(who) }
    }
}

/// 引数から、確認を飛ばすフラグ（`-y`・`--yes` など）を除く。フラグは、工程成果物の後ろに書いてもよい。
pub(super) fn take_yes(args: &[String]) -> (bool, Vec<String>) {
    let rest: Vec<String> = args.iter().filter(|a| !matches!(a.as_str(), "-y" | "--y" | "-yes" | "--yes")).cloned().collect();
    (rest.len() < args.len(), rest)
}
