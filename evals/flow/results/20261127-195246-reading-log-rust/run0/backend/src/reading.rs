//! 読んだ記録（Book の中身）：読み始めた日（必須）・読み終えた日（省略できる）（INV-0003〜0005）。

use crate::date::Date;

#[derive(Debug, PartialEq)]
pub struct Reading {
    pub started: Date,
    pub finished: Option<Date>,
}

fn check_order(started: &Date, finished: &Date) -> Result<(), String> {
    if finished < started {
        Err("読み終えた日は、読み始めた日と同じか、それより後の日付にしてください".to_string())
    } else {
        Ok(())
    }
}

/// 読んだ記録を加えるときの入力の検査。
pub fn validate_reading(started: Option<&str>, finished: Option<&str>) -> Result<Reading, String> {
    let started = Date::parse(started.unwrap_or(""), "読み始めた日")?;
    let finished = match finished {
        None => None,
        Some(f) => {
            let f = Date::parse(f, "読み終えた日")?;
            check_order(&started, &f)?;
            Some(f)
        }
    };
    Ok(Reading { started, finished })
}

/// 読み終えた日を入れるときの入力の検査。`started` は保存済みの読み始めた日。
pub fn validate_finish(started: &str, finished: Option<&str>) -> Result<Date, String> {
    let started = Date::parse(started, "読み始めた日")?;
    let finished = Date::parse(finished.unwrap_or(""), "読み終えた日")?;
    check_order(&started, &finished)?;
    Ok(finished)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn started_is_required_and_finished_may_not_precede_it() {
        assert!(validate_reading(None, None).is_err());
        assert!(validate_reading(Some("2026-02-30"), None).is_err());
        assert!(validate_reading(Some("2026-03-05"), Some("2026-03-04")).is_err());
        assert!(validate_reading(Some("2026-03-05"), Some("2026-03-05")).is_ok());
        assert_eq!(validate_reading(Some("2026-03-05"), None).unwrap().finished, None);
    }

    #[test]
    fn finish_date_is_checked_against_start() {
        assert!(validate_finish("2026-03-01", Some("2026-03-10")).is_ok());
        assert!(validate_finish("2026-03-01", Some("2026-02-28")).is_err());
        assert!(validate_finish("2026-03-01", None).is_err());
    }
}
