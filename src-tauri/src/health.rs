//! 健康提醒：久坐、护眼、喝水。
//!
//! 按"人在电脑前连续待了多久"计时，只在计薪的时段（上班、午休、加班）才算：
//! - 键盘鼠标停住不到一分钟：人还在（看视频、开会），先不计时，也不清零；
//! - 离开超过 `REST_SECS`：当作休息过了，重新计时。
//!
//! 计时的推进是纯函数，提醒怎么弹由 ticker 负责。

use serde::Serialize;

use crate::i18n::{tr, trf};
use crate::settings::Health;

/// 离开这么久就算休息过了（和摸鱼统计"人不在"的口径一致）
pub const REST_SECS: i64 = 300;
/// 键鼠静止不到这么久，人还算在电脑前
const STILL_HERE_SECS: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthKind {
    Sit,
    Eye,
    Water,
}

/// 三种提醒各自的计时（秒）
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HealthState {
    pub sit: i64,
    pub eye: i64,
    pub water: i64,
}

/// 这次实际生效的间隔（秒）：关着的是 None
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthPlan {
    pub sit: Option<i64>,
    pub eye: Option<i64>,
    pub water: Option<i64>,
}

impl From<&Health> for HealthPlan {
    fn from(health: &Health) -> Self {
        let seconds = |item: &crate::settings::HealthReminder| {
            item.enabled.then_some((item.minutes.max(1) as i64) * 60)
        };
        Self {
            sit: seconds(&health.sit),
            eye: seconds(&health.eye),
            water: seconds(&health.water),
        }
    }
}

/// 推进一步，返回这次到点的提醒（最多三条，按久坐、护眼、喝水的顺序）。
///
/// - `at_desk`：此刻在工位（计薪中）；
/// - `idle`：键鼠已经静止的秒数；
/// - `dt`：这一步有多长（秒）。
pub fn advance(
    state: &mut HealthState,
    plan: &HealthPlan,
    at_desk: bool,
    idle: i64,
    dt: i64,
) -> Vec<HealthKind> {
    if !at_desk || idle >= REST_SECS {
        // 下班了，或者人走开了：休息过了，重新计时
        *state = HealthState::default();
        return Vec::new();
    }
    if idle >= STILL_HERE_SECS {
        // 手没动：人在，但先不计时
        return Vec::new();
    }
    let dt = dt.max(0);
    state.sit += dt;
    state.eye += dt;
    state.water += dt;

    let mut due = Vec::new();
    let mut check = |kind: HealthKind, clock: &mut i64, every: Option<i64>| {
        if let Some(every) = every.filter(|every| *every > 0) {
            if *clock >= every {
                *clock = 0;
                due.push(kind);
            }
        }
    };
    check(HealthKind::Sit, &mut state.sit, plan.sit);
    check(HealthKind::Eye, &mut state.eye, plan.eye);
    check(HealthKind::Water, &mut state.water, plan.water);
    due
}

/// 这条提醒间隔了多少分钟：写进文案里用
pub fn minutes_of(kind: HealthKind, plan: &HealthPlan) -> u32 {
    let seconds = match kind {
        HealthKind::Sit => plan.sit,
        HealthKind::Eye => plan.eye,
        HealthKind::Water => plan.water,
    };
    seconds.unwrap_or(0).div_euclid(60).max(1) as u32
}

/// 提醒的标题和正文
pub fn message(kind: HealthKind, minutes: u32) -> (String, String) {
    let key = match kind {
        HealthKind::Sit => "health.sit",
        HealthKind::Eye => "health.eye",
        HealthKind::Water => "health.water",
    };
    (
        tr(&format!("{key}.title")),
        trf(&format!("{key}.body"), &[("minutes", &minutes.to_string())]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(sit: Option<i64>, eye: Option<i64>, water: Option<i64>) -> HealthPlan {
        HealthPlan { sit, eye, water }
    }

    #[test]
    fn fires_when_the_clock_reaches_the_interval_then_starts_over() {
        let mut state = HealthState::default();
        // 久坐每 10 分钟、护眼关着、喝水每 20 分钟
        let config = plan(Some(600), None, Some(1200));
        for _ in 0..599 {
            assert!(advance(&mut state, &config, true, 0, 1).is_empty());
        }
        // 第 600 秒：久坐到点
        assert_eq!(
            advance(&mut state, &config, true, 0, 1),
            vec![HealthKind::Sit]
        );
        assert_eq!(
            state,
            HealthState {
                sit: 0,
                eye: 600,
                water: 600
            }
        );
        // 再过 600 秒：久坐和喝水同时到点
        for _ in 0..599 {
            assert!(advance(&mut state, &config, true, 0, 1).is_empty());
        }
        assert_eq!(
            advance(&mut state, &config, true, 0, 1),
            vec![HealthKind::Sit, HealthKind::Water]
        );
    }

    #[test]
    fn paused_hands_pause_the_clock_without_resetting() {
        let mut state = HealthState::default();
        let config = plan(Some(600), None, None);
        advance(&mut state, &config, true, 0, 100);
        let before = state;
        // 手没动（看视频、开会）：不计时也不清零
        assert!(advance(&mut state, &config, true, STILL_HERE_SECS, 30).is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn leaving_or_going_off_work_resets_everything() {
        let mut state = HealthState::default();
        let config = plan(Some(600), Some(1200), Some(2700));
        advance(&mut state, &config, true, 0, 100);
        assert!(advance(&mut state, &config, true, REST_SECS, 1).is_empty());
        assert_eq!(state, HealthState::default());

        advance(&mut state, &config, true, 0, 100);
        assert!(advance(&mut state, &config, false, 0, 1).is_empty());
        assert_eq!(state, HealthState::default());
    }

    #[test]
    fn disabled_reminders_never_fire() {
        let mut state = HealthState::default();
        let config = plan(None, None, None);
        for _ in 0..5000 {
            assert!(advance(&mut state, &config, true, 0, 1).is_empty());
        }
    }

    #[test]
    fn settings_become_a_plan_in_seconds() {
        let health = Health::default();
        assert_eq!(HealthPlan::from(&health), plan(None, None, None));

        let mut health = Health::default();
        health.sit.enabled = true;
        health.eye.enabled = true;
        health.eye.minutes = 0; // 非法值按 1 分钟算
        assert_eq!(HealthPlan::from(&health), plan(Some(3600), Some(60), None));
        assert_eq!(minutes_of(HealthKind::Sit, &HealthPlan::from(&health)), 60);
        assert_eq!(minutes_of(HealthKind::Eye, &HealthPlan::from(&health)), 1);
        // 关着的提醒问间隔时按 1 分钟回，不会除零
        assert_eq!(minutes_of(HealthKind::Water, &HealthPlan::from(&health)), 1);
    }
}
