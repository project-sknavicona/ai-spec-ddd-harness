//! 方針 FoldEarlier（POL-0602-FOLD）：有効でない前の工程を、今の工程の確認にまとめるか。

use crate::specification::domain::bundle::Stage;

/// まとめてよいかの規則。
pub struct FoldEarlier {
    /// 確認の回数の目安。0 なら、まとめない
    pub rounds: i64,
}

impl FoldEarlier {
    /// まとめる工程を返す。invalid は、有効でない前の工程（工程の順）で、rounds_used は、工程を確認した回数。
    /// まとめられなければ、先に確認する工程を Err で返す。
    pub fn plan(&self, invalid: Vec<Stage>, rounds_used: &dyn Fn(Stage) -> i64) -> Result<Vec<Stage>, Stage> {
        match invalid.first() {
            Some(&first) if self.rounds == 0 || rounds_used(first) < self.rounds => Err(first),
            _ => Ok(invalid),
        }
    }
}
