//! 現在の時刻（この端末の時間帯）。判定には使わない。判定の「今日」は、引数で受け取る（POL-0501-PURE）。

use chrono::{DateTime, FixedOffset, SecondsFormat};

/// 現在の時刻。
#[cfg(windows)]
pub fn now() -> DateTime<FixedOffset> {
    chrono::Local::now().fixed_offset()
}

/// 現在の時刻。
/// chrono::Local は macOS で CoreFoundation を必要とし、Mac 以外で macOS 向けにビルドできなくなるので、時差は OS の関数から求める。
#[cfg(not(windows))]
pub fn now() -> DateTime<FixedOffset> {
    local(chrono::Utc::now())
}

/// この端末の時間帯に直した時刻。
#[cfg(windows)]
fn local(utc: DateTime<chrono::Utc>) -> DateTime<FixedOffset> {
    utc.with_timezone(&chrono::Local).fixed_offset()
}

/// この端末の時間帯に直した時刻。
#[cfg(not(windows))]
fn local(utc: DateTime<chrono::Utc>) -> DateTime<FixedOffset> {
    let offset = FixedOffset::east_opt(utc_offset_seconds(utc.timestamp())).unwrap_or(FixedOffset::east_opt(0).expect("0 は範囲の中"));
    utc.with_timezone(&offset)
}

/// 時刻 t（ファイルの更新時刻など）を、[`now_rfc3339`] と同じ形で返す。
pub fn rfc3339_of(t: std::time::SystemTime) -> String {
    local(t.into()).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// その時刻の UTC との時差（秒）。環境変数 TZ と OS の設定から求める。分からなければ 0。
#[cfg(not(windows))]
fn utc_offset_seconds(timestamp: i64) -> i32 {
    unsafe extern "C" {
        fn tzset();
    }
    let t = timestamp as libc::time_t;
    // SAFETY: tm は整数とポインターだけの構造体で、0 で埋めた値は有効。tzset は引数を取らず、localtime_r には有効な場所を渡す
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        tzset();
        if libc::localtime_r(&t, &mut tm).is_null() { 0 } else { tm.tm_gmtoff as i32 }
    }
}

/// 現在の時刻を `2026-11-22T15:51:48+09:00` の形で返す（UTC なら最後が `Z`）。記録の日時に使う。
pub fn now_rfc3339() -> String {
    now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 現在の時刻を、ナノ秒まで返す。秒より細かい部分の、後ろの 0 は書かない。
pub fn now_rfc3339_nanos() -> String {
    trim_fraction(&now().to_rfc3339_opts(SecondsFormat::Nanos, true))
}

/// 秒より細かい部分の、後ろの 0 を除く。すべて 0 なら `.` も除く。
fn trim_fraction(t: &str) -> String {
    let Some((seconds, rest)) = t.split_once('.') else { return t.into() };
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (fraction, zone) = rest.split_at(end);
    match fraction.trim_end_matches('0') {
        "" => format!("{seconds}{zone}"),
        f => format!("{seconds}.{f}{zone}"),
    }
}

/// 今日の日付（`YYYY-MM-DD`）。
pub fn today() -> String {
    now().format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::domain::date::{is_date, parse_rfc3339};

    #[test]
    fn fraction_without_trailing_zeros() {
        assert_eq!(trim_fraction("2026-01-02T03:04:05.120000000+09:00"), "2026-01-02T03:04:05.12+09:00");
        assert_eq!(trim_fraction("2026-01-02T03:04:05.000000000Z"), "2026-01-02T03:04:05Z");
    }

    #[test]
    fn now_can_be_read_back() {
        let real = chrono::Utc::now().timestamp();
        for t in [now_rfc3339(), now_rfc3339_nanos()] {
            assert!((parse_rfc3339(&t).unwrap().timestamp() - real).abs() < 60, "{t}");
        }
        assert!(is_date(&today()));
    }
}
