//! 应用内更新：挑选与当前安装形态匹配的发布资产，下载、校验后静默安装。
//!
//! - 安装版（NSIS）：启动安装包 `/S /R /UPDATE`，静默完成并自动重启
//! - 便携版：解压 zip 后原子替换 exe，新进程等旧进程退出再启动
//!
//! 所有下载都要求 SHA-256 与发布资产一致，校验失败不会执行安装。

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::i18n::{tr, tr_err};
use crate::net::{self, ReleaseAsset, ReleaseInfo};
use crate::state::{read, state};

pub const EVENT: &str = "update-progress";

/// 下载目录放在系统临时目录，安装完成后随系统清理
const DOWNLOAD_DIR: &str = "oxhorse-updates";
/// 小于这个体积的"安装包"基本可以断定是错误页或半截文件
const MIN_PACKAGE_BYTES: u64 = 512 * 1024;

/// 同一时间只允许一个更新流程
static INSTALLING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub stage: String,
    pub percent: f64,
    pub version: String,
}

fn emit(app: &AppHandle, stage: &str, percent: f64, version: &str) {
    let _ = app.emit(
        EVENT,
        UpdateProgress {
            stage: stage.to_string(),
            percent,
            version: version.to_string(),
        },
    );
}

/// 按安装形态挑选资产：安装版要 setup.exe，便携版要 portable.zip
pub fn pick_asset(release: &ReleaseInfo, portable: bool) -> Option<&ReleaseAsset> {
    let suffix = if portable {
        "-portable.zip"
    } else {
        "-setup.exe"
    };
    release
        .assets
        .iter()
        .find(|asset| asset.name.to_ascii_lowercase().ends_with(suffix))
}

/// 从 `SHA256SUMS.txt` 里找出某个文件对应的摘要
pub fn parse_sums(text: &str, file_name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (hash.len() == 64 && name.eq_ignore_ascii_case(file_name))
            .then(|| hash.to_ascii_lowercase())
    })
}

/// 优先用 GitHub API 自带的 digest；老版本没有时回退到 SHA256SUMS.txt
fn expected_digest(release: &ReleaseInfo, asset: &ReleaseAsset) -> Result<String, String> {
    if let Some(digest) = asset.digest.as_deref() {
        let hex = digest
            .trim()
            .trim_start_matches("sha256:")
            .to_ascii_lowercase();
        if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(hex);
        }
    }
    let sums = release
        .assets
        .iter()
        .find(|item| item.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .ok_or_else(|| tr("error.noDigest"))?;
    let text = net::fetch_text(&sums.url)?;
    parse_sums(&text, &asset.name).ok_or_else(|| tr("error.sumsMissing"))
}

fn safe_file_name(name: &str) -> String {
    name.chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect()
}

/// 检查、下载、校验并启动安装，返回是否即将重启。
pub fn install(app: &AppHandle) -> Result<bool, String> {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return Err(tr("error.updateBusy"));
    }
    let result = install_inner(app);
    if !matches!(result, Ok(true)) {
        INSTALLING.store(false, Ordering::SeqCst);
    }
    result
}

fn install_inner(app: &AppHandle) -> Result<bool, String> {
    let (repo, portable) = {
        let st = state(app);
        let repo = read(&st.cfg).settings.system.update_repo.clone();
        (repo, st.portable)
    };
    if repo.is_empty() {
        return Err(tr("error.noUpdateRepo"));
    }

    emit(app, "checking", 0.0, "");
    let release = net::latest_release(&repo)?;
    if !release.newer {
        emit(app, "up_to_date", 100.0, &release.tag);
        return Ok(false);
    }

    let asset = pick_asset(&release, portable).ok_or_else(|| tr("error.assetMissing"))?;
    let expected = expected_digest(&release, asset)?;

    let dir = std::env::temp_dir().join(DOWNLOAD_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| tr_err("error.downloadDir", e))?;
    let package = dir.join(safe_file_name(&asset.name));

    emit(app, "downloading", 0.0, &release.tag);
    let expected_size = asset.size.max(0) as u64;
    let mut last_emit = Instant::now();
    let hash = net::download_to_file(&asset.url, &package, |done| {
        // 前端不需要每个 64 KB 都刷新，150 ms 一次足够
        if last_emit.elapsed() < Duration::from_millis(150) {
            return;
        }
        last_emit = Instant::now();
        let percent = if expected_size > 0 {
            (done as f64 / expected_size as f64 * 100.0).min(99.9)
        } else {
            0.0
        };
        emit(app, "downloading", percent, &release.tag);
    })?;

    if package.metadata().map(|m| m.len()).unwrap_or(0) < MIN_PACKAGE_BYTES {
        let _ = std::fs::remove_file(&package);
        return Err(tr("error.incomplete"));
    }
    if hash != expected {
        let _ = std::fs::remove_file(&package);
        return Err(tr("error.digestMismatch"));
    }

    emit(app, "verifying", 100.0, &release.tag);
    emit(app, "installing", 100.0, &release.tag);

    if portable {
        let extract_dir = dir.join("extracted");
        let _ = std::fs::remove_dir_all(&extract_dir);
        let new_exe = extract_portable(&package, &extract_dir)?;
        relaunch_from(&new_exe)?;
    } else {
        // 静默安装器可能先关闭旧进程，启动安装器前先写入实时数据。
        crate::ticker::flush_on_exit(app);
        Command::new(&package)
            .args(["/S", "/R", "/UPDATE"])
            .spawn()
            .map_err(|e| tr_err("error.installerLaunch", e))?;
    }

    // 给安装器/新进程一点时间接手，然后正常退出（退出时会落盘数据库）
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        handle.exit(0);
    });
    Ok(true)
}

/// 用系统自带的 tar.exe（Win10 1803+）解压 zip，零额外依赖
fn extract_portable(package: &Path, target: &Path) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    std::fs::create_dir_all(target).map_err(|e| tr_err("error.extractDir", e))?;
    let tar = std::env::var("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("tar.exe"))
        .unwrap_or_else(|_| PathBuf::from("tar"));
    let status = Command::new(tar)
        .arg("-xf")
        .arg(package)
        .arg("-C")
        .arg(target)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| tr_err("error.unzip", e))?;
    if !status.success() {
        return Err(tr("error.unzipFailed"));
    }
    find_program(target).ok_or_else(|| tr("error.exeMissing"))
}

fn find_program(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("OxHorseHarness.exe"))
            {
                return Some(path);
            }
        }
    }
    None
}

/// 便携版原子替换：旧 exe 改名 → 写入新 exe → 带参数启动新进程
fn relaunch_from(new_exe: &Path) -> Result<(), String> {
    let current = std::env::current_exe().map_err(|e| tr_err("error.currentExe", e))?;
    let old = current.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&current, &old).map_err(|e| tr_err("error.backupOld", e))?;

    if let Err(e) = std::fs::copy(new_exe, &current) {
        let _ = std::fs::rename(&old, &current);
        return Err(tr_err("error.writeNew", e));
    }

    let pid = std::process::id().to_string();
    let old_path = old.to_string_lossy().into_owned();
    let spawned = Command::new(&current)
        .args([
            "--wait-pid",
            pid.as_str(),
            "--cleanup-old-exe",
            old_path.as_str(),
        ])
        .spawn();

    if let Err(e) = spawned {
        let _ = std::fs::remove_file(&current);
        let _ = std::fs::rename(&old, &current);
        return Err(tr_err("error.relaunch", e));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::ReleaseAsset;

    fn release(assets: Vec<ReleaseAsset>) -> ReleaseInfo {
        ReleaseInfo {
            newer: true,
            tag: "v0.2.0".into(),
            name: String::new(),
            url: String::new(),
            notes: String::new(),
            published_at: String::new(),
            assets,
        }
    }

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.into(),
            size: 2 * 1024 * 1024,
            digest: None,
            url: String::new(),
        }
    }

    #[test]
    fn picks_asset_for_each_install_kind() {
        let info = release(vec![
            asset("OxHorseHarness_0.2.0_x64-setup.exe"),
            asset("OxHorseHarness-0.2.0-win-x64-portable.zip"),
        ]);
        assert_eq!(
            pick_asset(&info, false).map(|a| a.name.as_str()),
            Some("OxHorseHarness_0.2.0_x64-setup.exe")
        );
        assert_eq!(
            pick_asset(&info, true).map(|a| a.name.as_str()),
            Some("OxHorseHarness-0.2.0-win-x64-portable.zip")
        );
    }

    #[test]
    fn parses_sha256sums_case_insensitively() {
        let text = "\
deadbeef  other.exe
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  OxHorseHarness_0.2.0_x64-setup.exe
";
        assert_eq!(
            parse_sums(text, "oxhorseharness_0.2.0_x64-setup.exe").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(parse_sums(text, "missing.exe"), None);
    }

    #[test]
    fn ignores_invalid_digest_shapes() {
        let info = release(vec![asset("OxHorseHarness_0.2.0_x64-setup.exe")]);
        let asset = &info.assets[0];
        assert!(expected_digest(&info, asset).is_err());
    }
}
