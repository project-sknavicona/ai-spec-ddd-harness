//! API の入口。HTTP のサーバーは、受けた要求をこの入口に渡して応答を返す。
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::api::router;
use crate::domain::date::CalendarDate;
use crate::infra::store::Store;

pub struct Handler {
    store: Store,
    today: Box<dyn Fn() -> CalendarDate + Send + Sync>,
}

fn system_today() -> CalendarDate {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    CalendarDate::from_unix_seconds_jst(secs)
}

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。「今日」は日本時間。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        Ok(Handler { store: Store::open(db_path)?, today: Box::new(system_today) })
    }

    /// 「今日」を日付（"YYYY-MM-DD"）に固定した API の入口（テスト用）。
    pub fn with_fixed_today(db_path: &Path, today: &str) -> Result<Handler, String> {
        let fixed = CalendarDate::parse(today).ok_or_else(|| "今日の日付が正しくありません".to_string())?;
        Ok(Handler { store: Store::open(db_path)?, today: Box::new(move || fixed) })
    }

    /// 「今」を UNIX 秒に固定した API の入口（テスト用）。「今日」は、その時刻の日本時間の暦日。
    pub fn with_fixed_time(db_path: &Path, unix_seconds: i64) -> Result<Handler, String> {
        let fixed = CalendarDate::from_unix_seconds_jst(unix_seconds);
        Ok(Handler { store: Store::open(db_path)?, today: Box::new(move || fixed) })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。本文が無いときは空の文字列。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        router::handle(&self.store, (self.today)(), method, path, body)
    }
}
