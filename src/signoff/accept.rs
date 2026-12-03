//! 警告の受容（spec/acceptances.yaml）。

use std::path::Path;

use super::{FileBlob, blob_id};
use crate::util::join;
use crate::yaml::{Out, emit};

/// 警告の受容の記録の置き場所。
pub const ACCEPTANCES_PATH: &str = "spec/acceptances.yaml";

const ACCEPTANCES_FORMAT: &str = "sdh/acceptances@1";

/// spec/acceptances.yaml。sdh コマンドだけが書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Acceptances {
    pub format: String,
    pub acceptances: Vec<Acceptance>,
}

/// 1 つの警告の受容。警告は、法則・位置・メッセージの組で見分ける。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Acceptance {
    pub law: String,
    pub trace: String,
    pub message: String,
    pub reason: String,
    /// どの工程の部分集合で確かめるか
    pub bundle: String,
    pub by: String,
    pub at: String,
}

crate::yaml_struct!(Acceptances { format: String = "format", acceptances: Vec<Acceptance> = "acceptances" });
crate::yaml_struct!(Acceptance {
    law: String = "law",
    trace: String = "trace",
    message: String = "message",
    reason: String = "reason",
    bundle: String = "bundle",
    by: String = "by",
    at: String = "at",
});

impl Acceptance {
    pub fn to_yaml(&self) -> Out {
        let s = |k: &str, v: &str| (k.to_string(), Out::Str(v.to_string()));
        Out::Map(vec![
            s("law", &self.law),
            s("trace", &self.trace),
            s("message", &self.message),
            s("reason", &self.reason),
            s("bundle", &self.bundle),
            s("by", &self.by),
            s("at", &self.at),
        ])
    }
}

impl Acceptances {
    pub fn to_yaml(&self) -> Out {
        Out::Map(vec![
            ("format".into(), Out::Str(self.format.clone())),
            ("acceptances".into(), Out::Seq(self.acceptances.iter().map(Acceptance::to_yaml).collect())),
        ])
    }
}

/// 警告を見分ける鍵。
pub fn key(law: &str, trace: &str, message: &str) -> String {
    format!("{law}\0{trace}\0{message}")
}

/// 受容の記録を読む。無ければ空。
pub fn load_acceptances(root: &Path) -> Result<Acceptances, String> {
    let b = match std::fs::read(join(root, ACCEPTANCES_PATH)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Acceptances { format: ACCEPTANCES_FORMAT.into(), acceptances: vec![] });
        }
        Err(e) => return Err(e.to_string()),
    };
    crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{ACCEPTANCES_PATH} を読めません: {e}"))
}

/// 受容の記録を書く（並べ替えてから書く）。
pub fn save_acceptances(root: &Path, a: &mut Acceptances) -> Result<(), String> {
    a.format = ACCEPTANCES_FORMAT.into();
    a.acceptances.sort_by(|x, y| x.bundle.cmp(&y.bundle).then_with(|| key(&x.law, &x.trace, &x.message).cmp(&key(&y.law, &y.trace, &y.message))));
    let abs = join(root, ACCEPTANCES_PATH);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, emit(&a.to_yaml())).map_err(|e| e.to_string())
}

/// 部分集合に属する受容だけから計算した ID を、仮のファイルとして返す。
/// acceptances.yaml 全体のブロブ ID を使うと、別の部分集合の受容を足しただけで、すべての承認が失効してしまうため。
pub(super) fn acceptance_blob(a: &Acceptances, bundle: &str) -> Option<FileBlob> {
    let mine: Vec<Out> = a.acceptances.iter().filter(|x| x.bundle == bundle).map(Acceptance::to_yaml).collect();
    if mine.is_empty() {
        return None;
    }
    let b = emit(&Out::Seq(mine));
    Some(FileBlob { path: format!("{ACCEPTANCES_PATH}#{bundle}"), blob: blob_id(b.as_bytes()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acceptances_yaml_like_go() {
        let mut a = Acceptances {
            format: String::new(),
            acceptances: vec![
                Acceptance { law: "B".into(), trace: "x:1".into(), message: "m：x".into(), reason: "r".into(), bundle: "model".into(), by: "a@b".into(), at: "2026-11-22T15:51:48Z".into() },
                Acceptance { law: "A".into(), trace: "y".into(), message: "m".into(), reason: "r".into(), bundle: "field".into(), by: "a@b".into(), at: "t".into() },
            ],
        };
        let dir = std::env::temp_dir().join(format!("sdh-acc-{}", std::process::id()));
        save_acceptances(&dir, &mut a).unwrap();
        let s = std::fs::read_to_string(join(&dir, ACCEPTANCES_PATH)).unwrap();
        assert_eq!(
            s,
            "format: sdh/acceptances@1\nacceptances:\n    - law: A\n      trace: \"y\"\n      message: m\n      reason: r\n      bundle: field\n      by: a@b\n      at: t\n    - law: B\n      trace: x:1\n      message: m：x\n      reason: r\n      bundle: model\n      by: a@b\n      at: \"2026-11-22T15:51:48Z\"\n"
        );
        let back = load_acceptances(&dir).unwrap();
        assert_eq!(back, a);
        let fb = acceptance_blob(&a, "field").unwrap();
        assert_eq!(fb.path, "spec/acceptances.yaml#field");
        assert_eq!(fb.blob, blob_id(b"- law: A\n  trace: \"y\"\n  message: m\n  reason: r\n  bundle: field\n  by: a@b\n  at: t\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
