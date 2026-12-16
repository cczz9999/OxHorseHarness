//! 后端自己的文案：托盘菜单、提醒气泡、显示给用户的错误信息。
//!
//! 界面文字在前端的词典里（`src/i18n/`），后端这几处拿不到那边的 `t()`，
//! 所以单独维护一份。两份词典的键各管各的，但术语保持一致。
//!
//! 语言是全局的，就是设置里那一个：配置加载和修改时调用 `set_lang`，之后各处直接 `tr("key")`。

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    ZhCn,
    EnUs,
}

impl Lang {
    /// 设置和前端词典里的写法
    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::EnUs => "en-US",
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::EnUs,
        _ => Lang::ZhCn,
    }
}

/// 设置里的写法：`zh-CN`、`en-US`，或者 `system`（跟随 Windows 的显示语言）
pub fn resolve(setting: &str) -> Lang {
    match setting {
        "zh-CN" => Lang::ZhCn,
        "en-US" => Lang::EnUs,
        _ => system_lang(),
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    /// 当前用户的界面语言（LANGID）
    fn GetUserDefaultUILanguage() -> u16;
}

/// Windows 的显示语言：是汉语才用中文，其余一律英文
pub fn system_lang() -> Lang {
    #[cfg(windows)]
    // SAFETY: 没有参数、不碰指针，任何时候都能调
    let primary = unsafe { GetUserDefaultUILanguage() } & 0x3FF;
    #[cfg(not(windows))]
    let primary = 0x04u16;
    if primary == 0x04 {
        Lang::ZhCn
    } else {
        Lang::EnUs
    }
}

/// (键, 简体中文, English)。占位符写成 {name}
const MESSAGES: &[(&str, &str, &str)] = &[
    // ─────────────── 托盘菜单 ───────────────
    ("tray.panel", "主面板", "Dashboard"),
    ("tray.showFloat", "显示悬浮窗", "Show widget"),
    ("tray.form", "形态", "Form"),
    ("tray.floatCard", "悬浮卡片", "Card"),
    ("tray.floatMini", "迷你条", "Mini bar"),
    ("tray.flex", "Flex 全屏", "Flex fullscreen"),
    ("tray.privacy", "防窥", "Privacy"),
    ("tray.hideNone", "不隐藏", "Visible"),
    ("tray.hideEmoji", "Emoji 表情", "Emoji"),
    ("tray.hideBlur", "高斯模糊", "Blurred"),
    ("tray.clickThrough", "鼠标穿透", "Click through"),
    ("tray.alwaysOnTop", "窗口置顶", "Always on top"),
    ("tray.monitor", "摸鱼统计", "Slacking stats"),
    ("tray.pet", "桌宠", "Desk pet"),
    ("tray.manual", "搬砖 / 摸鱼", "Working / slacking"),
    ("tray.manualAuto", "自动判断", "Detect automatically"),
    ("tray.manualWork", "强制记为搬砖", "Count as working"),
    ("tray.manualFish", "强制记为摸鱼", "Count as slacking"),
    ("tray.settings", "设置…", "Settings…"),
    ("tray.quit", "退出牛马搭子", "Quit OxHorseHarness"),
    ("tray.showPet", "显示桌宠", "Show desk pet"),
    ("tray.petReset", "重置桌宠位置", "Reset pet position"),
    ("tray.petSettings", "桌宠设置…", "Pet settings…"),
    ("tray.actionFailed", "操作失败", "Action failed"),
    // ─────────────── 提醒气泡 ───────────────
    ("reminder.workStart.title", "上班啦", "Work started"),
    (
        "reminder.workStart.body",
        "新的一天，开始赚钱吧。",
        "A new day. Time to start earning.",
    ),
    (
        "reminder.beforeOff.title",
        "还有 {minutes} 分钟下班",
        "{minutes} min until you're off",
    ),
    (
        "reminder.beforeOff.body",
        "坚持一下，今天的钱快赚完了。",
        "Hang in there — today's pay is almost in.",
    ),
    ("reminder.overtime.title", "进入加班", "Overtime started"),
    (
        "reminder.overtime.body",
        "时薪正在被稀释，注意休息。",
        "Your hourly rate is thinning out. Take care of yourself.",
    ),
    ("reminder.offWork.title", "下班啦", "Off work"),
    (
        "reminder.offWork.body",
        "今日入账 {amount}",
        "Earned today: {amount}",
    ),
    (
        "reminder.milestone.title",
        "里程碑达成",
        "Milestone reached",
    ),
    (
        "reminder.milestone.body",
        "今日已赚 {amount}",
        "{amount} earned today",
    ),
    ("reminder.restDay.title", "今天是休息日", "Day off"),
    (
        "reminder.restDay.body",
        "好好休息，钱明天再赚。",
        "Rest up. There's always tomorrow.",
    ),
    ("reminder.payday.title", "发薪日快乐", "Happy payday"),
    (
        "reminder.payday.body",
        "本期的工资到账啦。",
        "This period's salary just landed.",
    ),
    (
        "reminder.clockOff.title",
        "本机时间不准",
        "Your clock is off",
    ),
    (
        "reminder.clockOff.body",
        "与网络时间相差 {seconds} 秒，已按网络时间计薪。",
        "It's {seconds} s off from network time. Pay is now computed from network time.",
    ),
    (
        "update.found.title",
        "发现新版本 {version}",
        "New version {version}",
    ),
    (
        "update.found.body",
        "下载安装完成后会自动重启",
        "The app restarts once the update is installed",
    ),
    (
        "setup.hotkeysFailed",
        "热键注册失败",
        "Hotkey registration failed",
    ),
    (
        "setup.autostartFailed",
        "开机自启设置失败",
        "Couldn't set up launch at startup",
    ),
    // ─────────────── 健康提醒 ───────────────
    ("health.sit.title", "该起来走两步了", "Time to stand up"),
    (
        "health.sit.body",
        "已经连续坐了 {minutes} 分钟，腰、脖子还有眼睛都会谢谢你。",
        "You've been sitting for {minutes} min. Your back, neck and eyes will thank you.",
    ),
    (
        "health.eye.title",
        "让眼睛歇 20 秒",
        "Give your eyes 20 seconds",
    ),
    (
        "health.eye.body",
        "看看 6 米以外的东西，这就是 20-20-20 法则。",
        "Look at something 20 feet away — the 20-20-20 rule.",
    ),
    ("health.water.title", "喝口水吧", "Have some water"),
    (
        "health.water.body",
        "坐了这么久，起来倒杯水，脑子会转得更快。",
        "You've been at it a while. Get up and refill — a hydrated brain thinks faster.",
    ),
    // ─────────────── 显示给用户的错误信息。{error} 是系统给出的技术细节 ───────────────
    (
        "error.autostartOpen",
        "打开开机自启项失败",
        "Couldn't open the startup entry",
    ),
    (
        "error.exePath",
        "取不到程序路径",
        "Couldn't locate the program",
    ),
    (
        "error.autostartWrite",
        "写入开机自启项失败",
        "Couldn't write the startup entry",
    ),
    (
        "error.autostartRemove",
        "移除开机自启项失败",
        "Couldn't remove the startup entry",
    ),
    ("error.keyDerive", "派生密钥失败", "Couldn't derive the key"),
    ("error.encrypt", "加密失败", "Encryption failed"),
    (
        "error.backupInvalid",
        "这不是有效的牛马搭子备份文件",
        "This is not a valid OxHorseHarness backup",
    ),
    (
        "error.backupPassword",
        "密码错误，或文件已损坏",
        "Wrong password, or the file is damaged",
    ),
    (
        "error.backupPasswordShort",
        "密码至少 {min} 位",
        "The password needs at least {min} characters",
    ),
    (
        "error.backupParse",
        "备份内容无法解析",
        "Couldn't read the backup",
    ),
    ("error.writeFile", "写入文件失败", "Couldn't write the file"),
    (
        "error.openExternal",
        "只允许打开网页链接或已存在的本地路径",
        "Only web links and existing local paths can be opened",
    ),
    ("error.openFailed", "打开失败", "Couldn't open it"),
    (
        "error.backgroundType",
        "不支持的文件类型，请选择图片或 mp4 / webm 视频",
        "Unsupported file type: pick an image or an mp4 / webm video",
    ),
    (
        "error.bgDirCreate",
        "创建背景目录失败",
        "Couldn't create the background folder",
    ),
    (
        "error.bgCopy",
        "复制背景文件失败",
        "Couldn't copy the background file",
    ),
    (
        "error.bgClean",
        "清理旧背景失败",
        "Couldn't remove the old background",
    ),
    (
        "error.bgReadDir",
        "读取背景目录失败",
        "Couldn't read the background folder",
    ),
    (
        "error.backupWrite",
        "写入备份文件失败",
        "Couldn't write the backup file",
    ),
    (
        "error.backupRead",
        "读取备份文件失败",
        "Couldn't read the backup file",
    ),
    (
        "error.noUpdateRepo",
        "还没有配置发布仓库",
        "No release repository is configured",
    ),
    (
        "error.openLogDir",
        "打开日志目录失败",
        "Couldn't open the log folder",
    ),
    (
        "error.noLogDir",
        "日志目录尚未初始化",
        "The log folder isn't ready yet",
    ),
    (
        "error.hotkeySyntax",
        "热键 {hotkey} 的写法无法识别",
        "Can't make sense of the hotkey {hotkey}",
    ),
    (
        "error.hotkeyTaken",
        "注册热键 {hotkey} 失败，可能已被其他软件占用（{error}）",
        "Couldn't register {hotkey}: another app may be using it ({error})",
    ),
    (
        "error.noNetwork",
        "没有可用的网络连接",
        "No network connection is available",
    ),
    (
        "error.releaseInfo",
        "读取发布信息失败",
        "Couldn't read the release info",
    ),
    (
        "error.holidayYear",
        "请选择有效的节假日年份",
        "Pick a valid holiday year",
    ),
    (
        "error.holidayFetch",
        "无法获取 {year} 年节假日数据：{error}",
        "Couldn't fetch the {year} holiday data: {error}",
    ),
    (
        "error.holidayLarge",
        "节假日数据超过大小限制",
        "The holiday data is larger than expected",
    ),
    (
        "error.holidayFormat",
        "节假日数据格式无效",
        "The holiday data is malformed",
    ),
    (
        "error.holidayIncomplete",
        "{year} 年节假日数据不完整",
        "The {year} holiday data is incomplete",
    ),
    (
        "error.holidayDate",
        "节假日数据包含无效日期",
        "The holiday data contains an invalid date",
    ),
    (
        "error.holidayDuplicate",
        "节假日数据包含重复日期",
        "The holiday data contains a duplicate date",
    ),
    (
        "error.noDigest",
        "这个版本没有提供安装包校验值",
        "This release ships no checksum for the package",
    ),
    (
        "error.sumsMissing",
        "校验文件里找不到对应的安装包",
        "The package is missing from SHA256SUMS",
    ),
    (
        "error.updateBusy",
        "正在更新，请稍候",
        "An update is already in progress",
    ),
    (
        "error.assetMissing",
        "这次发布里没有适合当前安装方式的安装包",
        "This release has no package for your install type",
    ),
    (
        "error.downloadDir",
        "创建下载目录失败",
        "Couldn't create the download folder",
    ),
    (
        "error.incomplete",
        "下载的安装包不完整",
        "The download is incomplete",
    ),
    (
        "error.digestMismatch",
        "安装包校验失败，已删除下载文件",
        "The package failed verification and was deleted",
    ),
    (
        "error.installerLaunch",
        "启动安装程序失败",
        "Couldn't start the installer",
    ),
    (
        "error.extractDir",
        "创建解压目录失败",
        "Couldn't create the extraction folder",
    ),
    (
        "error.unzip",
        "调用系统解压工具失败",
        "The built-in unzip tool failed",
    ),
    (
        "error.unzipFailed",
        "解压便携版安装包失败",
        "Couldn't extract the portable package",
    ),
    (
        "error.exeMissing",
        "安装包里没有找到程序",
        "The package doesn't contain the program",
    ),
    (
        "error.currentExe",
        "找不到当前程序",
        "Couldn't locate the running program",
    ),
    (
        "error.backupOld",
        "备份旧版本失败",
        "Couldn't back up the old version",
    ),
    (
        "error.writeNew",
        "写入新版本失败",
        "Couldn't write the new version",
    ),
    (
        "error.relaunch",
        "启动新版本失败",
        "Couldn't start the new version",
    ),
    (
        "error.floatCreate",
        "创建悬浮窗失败",
        "Couldn't create the widget window",
    ),
    (
        "error.panelCreate",
        "创建主面板失败",
        "Couldn't create the dashboard window",
    ),
    ("error.noFloat", "找不到悬浮窗", "The widget window is gone"),
    (
        "error.focusable",
        "设置悬浮窗焦点属性失败",
        "Couldn't set the widget's focus behavior",
    ),
    (
        "error.noPanel",
        "找不到主面板窗口",
        "The dashboard window is gone",
    ),
    (
        "error.windowCreate",
        "创建窗口 {label} 失败：{error}",
        "Couldn't create the window {label}: {error}",
    ),
    (
        "error.noMonitor",
        "取不到显示器信息",
        "Monitor information is unavailable",
    ),
    (
        "error.petCreate",
        "创建桌宠窗口失败",
        "Couldn't create the desk pet window",
    ),
    (
        "error.menuCreate",
        "创建菜单窗口失败",
        "Couldn't create the menu window",
    ),
    (
        "error.toastCreate",
        "创建气泡窗口失败",
        "Couldn't create the notification window",
    ),
    (
        "error.noScreen",
        "找不到显示金币雨的屏幕",
        "No screen found for the coin rain",
    ),
    ("error.noIcon", "缺少应用图标", "The app icon is missing"),
    (
        "error.trayCreate",
        "创建托盘图标失败",
        "Couldn't create the tray icon",
    ),
    (
        "error.dbOpen",
        "打开统计库失败",
        "Couldn't open the statistics database",
    ),
];

/// 取一条文案；没有登记的键返回 None
pub fn text(lang: Lang, key: &str) -> Option<&'static str> {
    MESSAGES
        .iter()
        .find(|entry| entry.0 == key)
        .map(|entry| match lang {
            Lang::ZhCn => entry.1,
            Lang::EnUs => entry.2,
        })
}

/// 按当前语言取一条文案。找不到键时原样返回键名，界面上一眼就能看出是哪里漏了
pub fn tr(key: &str) -> String {
    text(lang(), key).unwrap_or(key).to_string()
}

/// 错误信息：`{error}` 处填上系统给出的技术细节
pub fn tr_err(key: &str, error: impl std::fmt::Display) -> String {
    trf(key, &[("error", &error.to_string())])
}

/// 按当前语言取一条文案，并填上占位符：`trf("key", &[("minutes", "30")])`
pub fn trf(key: &str, args: &[(&str, &str)]) -> String {
    args.iter().fold(tr(key), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 文案里出现的占位符名字
    fn placeholders(text: &str) -> Vec<String> {
        let mut names: Vec<String> = text
            .split('{')
            .skip(1)
            .filter_map(|part| part.split('}').next())
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn keys_are_unique_and_translations_are_complete() {
        let mut keys: Vec<&str> = MESSAGES.iter().map(|entry| entry.0).collect();
        keys.sort_unstable();
        let count = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), count, "词典里有重复的键");
        for (key, zh, en) in MESSAGES {
            assert!(!zh.is_empty() && !en.is_empty(), "{key} 缺翻译");
            assert_eq!(
                placeholders(zh),
                placeholders(en),
                "{key} 两种语言的占位符不一致"
            );
        }
    }

    #[test]
    fn switching_language_changes_the_text_and_fills_placeholders() {
        set_lang(Lang::ZhCn);
        assert_eq!(tr("tray.panel"), "主面板");
        set_lang(Lang::EnUs);
        assert_eq!(tr("tray.panel"), "Dashboard");
        // 漏登记的键原样返回
        assert_eq!(tr("no.such.key"), "no.such.key");
        assert_eq!(tr("reminder.offWork.title"), "Off work");
        assert_eq!(
            trf("reminder.offWork.body", &[("amount", "¥434.78")]),
            "Earned today: ¥434.78"
        );
        set_lang(Lang::ZhCn);
        assert_eq!(
            trf("reminder.beforeOff.title", &[("minutes", "5")]),
            "还有 5 分钟下班"
        );
    }

    #[test]
    fn language_setting_resolves() {
        assert_eq!(resolve("zh-CN"), Lang::ZhCn);
        assert_eq!(resolve("en-US"), Lang::EnUs);
        // 不认识的写法跟随系统
        assert_eq!(resolve("system"), system_lang());
        assert_eq!(resolve(""), system_lang());
        // 每门语言都能报出设置里的写法：前端各窗口启动时靠它对齐语言
        for setting in ["zh-CN", "en-US"] {
            assert_eq!(resolve(setting).code(), setting);
        }
    }
}
