//! 集約 Restart：工程を最初から確認し直すと、人が決めた記録（spec/restarts.yaml）。

use super::round::COUNTED_STAGES;
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::Stage;
use crate::specification::domain::record_place::RESTARTS_FILE;

const FORMAT: &str = "sdh/restarts@1";

/// 見直し 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Restart {
    /// 見直し始める工程
    pub from: String,
    pub reason: String,
    pub by: String,
    pub at: String,
}

/// 見直しの記録の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestartRecords {
    pub format: String,
    pub restarts: Vec<Restart>,
}

crate::yaml_fields!(Restart { from: "from", reason: "reason", by: "by", at: "at" });
crate::yaml_fields!(RestartRecords as "Restarts" { format: "format", restarts: "restarts" });

impl RestartRecords {
    /// 読んだ記録の形を調べる。
    pub fn checked(self) -> Result<RestartRecords, String> {
        if self.format == FORMAT { Ok(self) } else { Err(format!("{RESTARTS_FILE} の format が {FORMAT} ではありません")) }
    }

    pub fn add(&mut self, restart: Restart) {
        self.format = FORMAT.into();
        self.restarts.push(restart);
    }

    /// その工程に及ぶ見直しの回数：その工程か、それより前の工程から見直した回数。数えない工程では 0。
    pub fn epoch(&self, stage: Stage) -> i64 {
        let position = |stage: Stage| COUNTED_STAGES.iter().position(|s| *s == stage);
        let Some(at) = position(stage) else { return 0 };
        let reaches = |r: &&Restart| stage_written(&r.from).and_then(position).is_some_and(|from| from <= at);
        self.restarts.iter().filter(reaches).count() as i64
    }

    pub fn to_yaml(&self) -> YamlValue {
        let one = |r: &Restart| {
            YamlValue::map([
                ("from", r.from.as_str().into()),
                ("reason", r.reason.as_str().into()),
                ("by", r.by.as_str().into()),
                ("at", r.at.as_str().into()),
            ])
        };
        YamlValue::map([("format", self.format.as_str().into()), ("restarts", YamlValue::Seq(self.restarts.iter().map(one).collect()))])
    }
}

/// 記録に書いてある工程。`:` の後は見ない（0.9.19 と同じ）。
fn stage_written(from: &str) -> Option<Stage> {
    Stage::from_name(from.split(':').next().unwrap_or(from))
}

/// 見直し始める工程として指定された名前を読む。
pub fn restart_stage(name: &str) -> Result<Stage, String> {
    let stage = Stage::from_name(name).filter(|stage| COUNTED_STAGES.contains(stage));
    stage.ok_or_else(|| format!("見直し始める工程は {} のどれかです", stage_names()))
}

/// 見直し始められる工程の名前を、`・` で連結したもの。
pub fn stage_names() -> String {
    COUNTED_STAGES.map(Stage::name).join("・")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_counted_stages_can_restart() {
        assert_eq!(restart_stage("model"), Ok(Stage::Model));
        assert!(["change:CHG-0001", "change", "x", "model:x", ""].iter().all(|name| restart_stage(name).is_err()));
    }
}
