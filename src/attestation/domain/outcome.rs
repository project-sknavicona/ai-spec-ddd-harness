//! テスト 1 件の結果と、受入基準ごとのテストの結果。

/// テスト 1 件の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    Pass,
    Fail,
    Skip,
    /// 受領証に書いてある、ほかの値。sdh は書かないが、そのまま示せるように残す
    Other(String),
}

impl TestOutcome {
    pub fn name(&self) -> &str {
        match self {
            TestOutcome::Pass => "pass",
            TestOutcome::Fail => "fail",
            TestOutcome::Skip => "skip",
            TestOutcome::Other(name) => name,
        }
    }

    pub fn from_name(name: &str) -> TestOutcome {
        match name {
            "pass" => TestOutcome::Pass,
            "fail" => TestOutcome::Fail,
            "skip" => TestOutcome::Skip,
            other => TestOutcome::Other(other.to_string()),
        }
    }

    /// 同じ名前のテストの結果が 2 つあるときに残すもの。fail・skip・pass の順に優先する（INV-0402-WORST）。
    pub fn worse(self, other: TestOutcome) -> TestOutcome {
        if other.priority() > self.priority() { other } else { self }
    }

    fn priority(&self) -> u8 {
        match self {
            TestOutcome::Fail => 2,
            TestOutcome::Skip => 1,
            TestOutcome::Pass | TestOutcome::Other(_) => 0,
        }
    }
}

/// 受入基準に結び付いたテストの結果。判定の合否とは別のもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptanceResult {
    Pass,
    Fail,
    /// 1 つも実行していない（スキップだけのときも）
    NotRun,
    /// 受領証に書いてある、ほかの値。sdh は書かないが、そのまま示せるように残す
    Other(String),
}

impl AcceptanceResult {
    /// 結び付いたテストの結果から決める。1 件でも fail なら fail、fail が無く pass があれば pass、ほかは not_run。
    pub fn of<'a>(outcomes: impl IntoIterator<Item = &'a TestOutcome>) -> AcceptanceResult {
        let mut result = AcceptanceResult::NotRun;
        for outcome in outcomes {
            match outcome {
                TestOutcome::Fail => return AcceptanceResult::Fail,
                TestOutcome::Pass => result = AcceptanceResult::Pass,
                TestOutcome::Skip | TestOutcome::Other(_) => {}
            }
        }
        result
    }

    pub fn name(&self) -> &str {
        match self {
            AcceptanceResult::Pass => "pass",
            AcceptanceResult::Fail => "fail",
            AcceptanceResult::NotRun => "not_run",
            AcceptanceResult::Other(name) => name,
        }
    }

    pub fn from_name(name: &str) -> AcceptanceResult {
        match name {
            "pass" => AcceptanceResult::Pass,
            "fail" => AcceptanceResult::Fail,
            "not_run" => AcceptanceResult::NotRun,
            other => AcceptanceResult::Other(other.to_string()),
        }
    }
}
