//! 本地统计库（SQLite）：每日收入落库 + 前台应用使用时长。只存本机，绝不上传。

use crate::i18n::tr_err;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

/// 一天的收入记录
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayRecord {
    /// YYYY-MM-DD
    pub date: String,
    pub earned: f64,
    pub work_seconds: i64,
    pub overtime_seconds: i64,
    /// full（满勤）| partial（未满）| rest（休息）| leave（请假）
    pub status: String,
    pub fish_seconds: i64,
    pub workapp_seconds: i64,
    pub neutral_seconds: i64,
    /// 应用是否"亲眼"看着这一天过完（跨零点时落库）。
    /// 未封口的记录会在下次启动或改配置时按当前配置重算，保证历史与配置一致。
    pub sealed: bool,
}

impl DayRecord {
    pub fn empty(date: &str) -> DayRecord {
        DayRecord {
            date: date.to_string(),
            earned: 0.0,
            work_seconds: 0,
            overtime_seconds: 0,
            status: "rest".into(),
            fish_seconds: 0,
            workapp_seconds: 0,
            neutral_seconds: 0,
            sealed: false,
        }
    }
}

/// 某天某个前台应用的使用时长
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppUsage {
    pub date: String,
    pub process: String,
    /// 正常计薪状态下的秒数
    pub seconds: i64,
    /// 加班状态下的秒数
    pub ot_seconds: i64,
    /// work | fish | neutral
    pub category: String,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub work: i64,
    pub fish: i64,
    pub neutral: i64,
    pub overtime: i64,
}

pub struct Db {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS daily (
  date TEXT PRIMARY KEY,
  earned REAL NOT NULL DEFAULT 0,
  work_seconds INTEGER NOT NULL DEFAULT 0,
  overtime_seconds INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'rest',
  fish_seconds INTEGER NOT NULL DEFAULT 0,
  workapp_seconds INTEGER NOT NULL DEFAULT 0,
  neutral_seconds INTEGER NOT NULL DEFAULT 0,
  sealed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS app_usage (
  date TEXT NOT NULL,
  process TEXT NOT NULL,
  seconds INTEGER NOT NULL DEFAULT 0,
  ot_seconds INTEGER NOT NULL DEFAULT 0,
  category TEXT NOT NULL DEFAULT 'neutral',
  PRIMARY KEY (date, process)
);
";

const DAILY_COLS: &str = "date, earned, work_seconds, overtime_seconds, status, fish_seconds, workapp_seconds, neutral_seconds, sealed";

fn row_to_daily(r: &rusqlite::Row<'_>) -> rusqlite::Result<DayRecord> {
    Ok(DayRecord {
        date: r.get(0)?,
        earned: r.get(1)?,
        work_seconds: r.get(2)?,
        overtime_seconds: r.get(3)?,
        status: r.get(4)?,
        fish_seconds: r.get(5)?,
        workapp_seconds: r.get(6)?,
        neutral_seconds: r.get(7)?,
        sealed: r.get::<_, i64>(8)? != 0,
    })
}

fn row_to_usage(r: &rusqlite::Row<'_>) -> rusqlite::Result<AppUsage> {
    Ok(AppUsage {
        date: r.get(0)?,
        process: r.get(1)?,
        seconds: r.get(2)?,
        ot_seconds: r.get(3)?,
        category: r.get(4)?,
    })
}

impl Db {
    pub fn open(path: &Path) -> Result<Db, String> {
        let conn = Connection::open(path).map_err(|e| tr_err("error.dbOpen", e))?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Db, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Db, String> {
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| e.to_string())?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|e| e.to_string())?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| format!("初始化统计库失败: {e}"))?;
        Ok(Db {
            conn: Mutex::new(conn),
        })
    }

    pub fn upsert_daily(&self, r: &DayRecord) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO daily (date, earned, work_seconds, overtime_seconds, status, fish_seconds, workapp_seconds, neutral_seconds, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(date) DO UPDATE SET earned=excluded.earned, work_seconds=excluded.work_seconds,
               overtime_seconds=excluded.overtime_seconds, status=excluded.status, fish_seconds=excluded.fish_seconds,
               workapp_seconds=excluded.workapp_seconds, neutral_seconds=excluded.neutral_seconds, sealed=excluded.sealed",
            params![
                r.date,
                r.earned,
                r.work_seconds,
                r.overtime_seconds,
                r.status,
                r.fish_seconds,
                r.workapp_seconds,
                r.neutral_seconds,
                r.sealed as i64
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }

    pub fn get_daily(&self, date: &str) -> Result<Option<DayRecord>, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            &format!("SELECT {DAILY_COLS} FROM daily WHERE date = ?1"),
            params![date],
            row_to_daily,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    /// 取 [from, to] 闭区间的每日记录，按日期升序
    pub fn daily_range(&self, from: &str, to: &str) -> Result<Vec<DayRecord>, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn
            .prepare(&format!(
                "SELECT {DAILY_COLS} FROM daily WHERE date >= ?1 AND date <= ?2 ORDER BY date"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![from, to], row_to_daily)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// 以绝对值写入某天的应用时长（同一进程覆盖）
    pub fn upsert_usage(&self, rows: &[AppUsage]) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for u in rows {
            tx.execute(
                "INSERT INTO app_usage (date, process, seconds, ot_seconds, category) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(date, process) DO UPDATE SET seconds=excluded.seconds, ot_seconds=excluded.ot_seconds, category=excluded.category",
                params![u.date, u.process, u.seconds, u.ot_seconds, u.category],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn usage(&self, date: &str) -> Result<Vec<AppUsage>, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn
            .prepare(
                "SELECT date, process, seconds, ot_seconds, category FROM app_usage WHERE date = ?1 ORDER BY seconds + ot_seconds DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![date], row_to_usage)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// [from, to] 内按进程聚合的使用时长，按时长降序
    pub fn usage_range(&self, from: &str, to: &str) -> Result<Vec<AppUsage>, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn
            .prepare(
                "SELECT ?1, process, SUM(seconds), SUM(ot_seconds), MAX(category) FROM app_usage
                 WHERE date >= ?2 AND date <= ?3 GROUP BY process ORDER BY SUM(seconds) + SUM(ot_seconds) DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![from, from, to], row_to_usage)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// 按分类汇总某天的秒数（运行时用的是内存里的实时累计，这里仅供测试核对）
    #[cfg(test)]
    pub fn usage_totals(&self, date: &str) -> Result<UsageTotals, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut totals = UsageTotals::default();
        let mut stmt = conn
            .prepare("SELECT seconds, ot_seconds, category FROM app_usage WHERE date = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![date], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (secs, ot, cat) = row.map_err(|e| e.to_string())?;
            totals.overtime += ot;
            match cat.as_str() {
                "work" => totals.work += secs,
                "fish" => totals.fish += secs,
                _ => totals.neutral += secs,
            }
        }
        Ok(totals)
    }

    /// 导出全部数据（用于加密备份）
    pub fn export_all(&self) -> Result<(Vec<DayRecord>, Vec<AppUsage>), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn
            .prepare(&format!("SELECT {DAILY_COLS} FROM daily ORDER BY date"))
            .map_err(|e| e.to_string())?;
        let daily = stmt
            .query_map([], row_to_daily)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT date, process, seconds, ot_seconds, category FROM app_usage ORDER BY date, process")
            .map_err(|e| e.to_string())?;
        let usage = stmt
            .query_map([], row_to_usage)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok((daily, usage))
    }

    /// 用备份整体替换库内数据
    pub fn replace_all(&self, daily: &[DayRecord], usage: &[AppUsage]) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch("DELETE FROM daily; DELETE FROM app_usage;")
            .map_err(|e| e.to_string())?;
        for r in daily {
            tx.execute(
                "INSERT INTO daily (date, earned, work_seconds, overtime_seconds, status, fish_seconds, workapp_seconds, neutral_seconds, sealed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![r.date, r.earned, r.work_seconds, r.overtime_seconds, r.status, r.fish_seconds, r.workapp_seconds, r.neutral_seconds, r.sealed as i64],
            )
            .map_err(|e| e.to_string())?;
        }
        for u in usage {
            tx.execute(
                "INSERT OR REPLACE INTO app_usage (date, process, seconds, ot_seconds, category) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![u.date, u.process, u.seconds, u.ot_seconds, u.category],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(date: &str, earned: f64) -> DayRecord {
        DayRecord {
            earned,
            ..DayRecord::empty(date)
        }
    }

    #[test]
    fn daily_upsert_and_range() {
        let db = Db::open_in_memory().unwrap();
        db.upsert_daily(&rec("2026-12-08", 100.0)).unwrap();
        db.upsert_daily(&rec("2026-12-09", 200.0)).unwrap();
        db.upsert_daily(&rec("2026-12-09", 250.0)).unwrap();
        let all = db.daily_range("2026-12-01", "2026-12-31").unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].earned, 250.0);
        assert!(db.get_daily("2026-12-10").unwrap().is_none());
    }

    #[test]
    fn usage_upsert_and_totals() {
        let db = Db::open_in_memory().unwrap();
        let u = |p: &str, s: i64, o: i64, c: &str| AppUsage {
            date: "2026-12-09".into(),
            process: p.into(),
            seconds: s,
            ot_seconds: o,
            category: c.into(),
        };
        db.upsert_usage(&[u("code", 100, 0, "work"), u("chrome", 50, 10, "fish")])
            .unwrap();
        db.upsert_usage(&[u("chrome", 70, 10, "fish"), u("idle", 5, 0, "neutral")])
            .unwrap();
        let t = db.usage_totals("2026-12-09").unwrap();
        assert_eq!((t.work, t.fish, t.neutral, t.overtime), (100, 70, 5, 10));
        let list = db.usage("2026-12-09").unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].process, "code");
        assert_eq!(list[1].seconds, 70);
    }

    #[test]
    fn export_then_replace_roundtrips() {
        let db = Db::open_in_memory().unwrap();
        db.upsert_daily(&rec("2026-12-08", 1.0)).unwrap();
        db.upsert_usage(&[AppUsage {
            date: "2026-12-08".into(),
            process: "code".into(),
            seconds: 9,
            ot_seconds: 0,
            category: "work".into(),
        }])
        .unwrap();
        let (daily, usage) = db.export_all().unwrap();
        let other = Db::open_in_memory().unwrap();
        other.replace_all(&daily, &usage).unwrap();
        assert_eq!(other.export_all().unwrap(), (daily, usage));
    }
}
