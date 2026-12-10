//! 摸鱼统计：采样前台窗口的进程名，按"当时在干什么"把时间记到不同账上。
//!
//! 隐私约定：只记录进程名与时长，不截屏、不读取窗口内容、不上传；默认关闭。

use std::sync::Arc;
use std::time::Instant;

use crate::db::AppUsage;
use crate::engine::{IncomeSplit, Snapshot, ST_LUNCH, ST_OVERTIME, ST_WORKING};
use crate::platform;
use crate::settings::ManualMode;
use crate::state::{lock, read, App, UsageAcc};

/// 用户离开超过这么久就不再计时
pub const IDLE_SKIP_SECS: u64 = 300;

/// 名单里的写法很随意："Chrome.exe"、"chrome " 都算 chrome
fn normalize(entry: &str) -> String {
    let e = entry.trim().to_lowercase();
    e.strip_suffix(".exe").unwrap_or(&e).to_string()
}

fn category(work: &[String], fish: &[String], name: &str, manual: ManualMode) -> &'static str {
    match manual {
        ManualMode::Work => return "work",
        ManualMode::Fish => return "fish",
        ManualMode::Auto => {}
    }
    if work.iter().any(|e| normalize(e) == name) {
        "work"
    } else if fish.iter().any(|e| normalize(e) == name) {
        "fish"
    } else {
        "neutral"
    }
}

/// 每个tick采样一次。只有在"正在赚钱"的状态下才计时：
/// 正常计薪时按应用归类，加班时的所有时间都算进加班收入。
pub fn sample(st: &Arc<App>, snap: &Snapshot) {
    let earning = snap.state == ST_WORKING || (snap.state == ST_LUNCH && snap.lunch_paid);
    let overtime = snap.state == ST_OVERTIME;
    if !(earning || overtime) {
        lock(&st.inner).last_sample = None;
        return;
    }

    let classified = {
        let cfg = read(&st.cfg);
        let m = &cfg.settings.monitor;
        if !m.enabled || platform::idle_seconds() >= IDLE_SKIP_SECS {
            None
        } else {
            platform::foreground_process()
                .filter(|(pid, name)| *pid != std::process::id() && !name.is_empty())
                .map(|(_, name)| {
                    let cat = category(&m.work_apps, &m.fish_apps, &name, m.manual);
                    (name, cat)
                })
        }
    };

    let Some((name, cat)) = classified else {
        lock(&st.inner).last_sample = None;
        return;
    };

    let now = Instant::now();
    let mut inner = lock(&st.inner);
    // 计时权重：正常是每秒一次；tick 偶尔迟到时按真实间隔补齐，最多补 5 秒
    let weight = inner
        .last_sample
        .replace(now)
        .map(|t| (now - t).as_secs() as i64)
        .filter(|w| (1..=5).contains(w))
        .unwrap_or(1);
    let acc = inner.usage.entry(name).or_insert_with(|| UsageAcc {
        normal: 0,
        overtime: 0,
        category: cat.to_string(),
    });
    acc.category = cat.to_string();
    if overtime {
        acc.overtime += weight;
    } else {
        acc.normal += weight;
    }
}

/// 某一天到目前为止的实时使用记录（还没落库的部分也在里面），按时长降序。
/// 内存里只保留当天的累计，所以只对"今天"有意义。
pub fn live_usage(st: &Arc<App>, date: &str) -> Vec<AppUsage> {
    let inner = lock(&st.inner);
    let mut rows: Vec<AppUsage> = inner
        .usage
        .iter()
        .map(|(name, acc)| AppUsage {
            date: date.to_string(),
            process: name.clone(),
            seconds: acc.normal,
            ot_seconds: acc.overtime,
            category: acc.category.clone(),
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.seconds + row.ot_seconds));
    rows
}

/// 今日收入按来源拆分：搬砖 / 摸鱼 / 中性应用 / 加班
pub fn income_split(st: &Arc<App>, snap: &Snapshot) -> IncomeSplit {
    let ot_multiplier = {
        let cfg = read(&st.cfg);
        let ot = &cfg.settings.schedule.overtime;
        if ot.enabled {
            ot.multiplier
        } else {
            1.0
        }
    };
    let ot_rate = snap.per_second * ot_multiplier;
    let inner = lock(&st.inner);
    let mut split = IncomeSplit::default();
    for acc in inner.usage.values() {
        let amount = acc.normal as f64 * snap.per_second;
        match acc.category.as_str() {
            "work" => split.work += amount,
            "fish" => split.fish += amount,
            _ => split.neutral += amount,
        }
        split.overtime += acc.overtime as f64 * ot_rate;
    }
    split
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_normalized() {
        assert_eq!(normalize("Chrome.exe"), "chrome");
        assert_eq!(normalize("  VSCode "), "vscode");
    }

    #[test]
    fn categories_follow_lists_or_manual_override() {
        let work = vec!["Code.exe".to_string()];
        let fish = vec!["chrome".to_string()];
        assert_eq!(category(&work, &fish, "code", ManualMode::Auto), "work");
        assert_eq!(category(&work, &fish, "chrome", ManualMode::Auto), "fish");
        assert_eq!(
            category(&work, &fish, "wechat", ManualMode::Auto),
            "neutral"
        );
        assert_eq!(category(&work, &fish, "wechat", ManualMode::Work), "work");
        assert_eq!(category(&work, &fish, "code", ManualMode::Fish), "fish");
    }
}
