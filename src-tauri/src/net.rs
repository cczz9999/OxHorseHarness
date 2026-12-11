//! 应用里仅有的两处联网：检查 GitHub Releases 更新、网络校时。
//! 都可以在设置里关闭；失败只记日志，绝不打扰用户，也不上报任何信息。

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 网络时间来源：只读取 HTTP 响应头里的 Date，不发送任何个人数据
const TIME_SERVERS: [&str; 3] = [
    "https://www.baidu.com",
    "https://www.qq.com",
    "https://www.microsoft.com",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseAsset {
    pub name: String,
    pub size: i64,
    /// GitHub 提供的 "sha256:..." 校验值
    pub digest: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub notes: String,
    pub published_at: String,
    pub assets: Vec<ReleaseAsset>,
    /// 是否比当前运行的版本新
    pub newer: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    /// 网络时间 − 本机时间（毫秒）
    pub offset_ms: i64,
    /// 是否已按该偏移修正计时
    pub applied: bool,
}

fn agent_with_timeout(proxy: Option<String>, timeout: Duration) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(timeout)
        .user_agent(concat!("OxHorseHarness/", env!("CARGO_PKG_VERSION")));
    if let Some(p) = proxy {
        if let Ok(proxy) = ureq::Proxy::new(p) {
            builder = builder.proxy(proxy);
        }
    }
    builder.build()
}

fn agent(proxy: Option<String>) -> ureq::Agent {
    agent_with_timeout(proxy, Duration::from_secs(20))
}

/// 读取 Windows 系统代理设置（跟随系统，国内网络环境下更可能连得上）
fn system_proxy() -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? == 0 {
        return None;
    }
    let server: String = key.get_value("ProxyServer").ok()?;
    let pick = server
        .split(';')
        .find(|p| p.starts_with("https="))
        .map(|p| &p[6..])
        .unwrap_or(if server.contains('=') {
            server
                .split(';')
                .find(|p| p.starts_with("http="))
                .map(|p| &p[5..])
                .unwrap_or("")
        } else {
            &server
        });
    if pick.is_empty() {
        return None;
    }
    Some(if pick.contains("://") {
        pick.to_string()
    } else {
        format!("http://{pick}")
    })
}

/// 依次尝试：系统代理 → 直连
fn proxy_candidates() -> Vec<Option<String>> {
    let mut tries = Vec::new();
    if let Some(p) = system_proxy() {
        tries.push(Some(p));
    }
    tries.push(None);
    tries
}

fn get(url: &str, accept: Option<&str>) -> Result<ureq::Response, String> {
    let mut last = String::from("没有可用的网络连接");
    for proxy in proxy_candidates() {
        let mut req = agent(proxy).get(url);
        if let Some(a) = accept {
            req = req.set("Accept", a);
        }
        match req.call() {
            Ok(resp) => return Ok(resp),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

/// 读取一个小文本接口（发布校验文件等）
pub fn fetch_text(url: &str) -> Result<String, String> {
    get(url, None)?
        .into_string()
        .map_err(|e| format!("读取发布信息失败: {e}"))
}

/// 下载到文件，边下边算 SHA-256，返回十六进制摘要。
/// 依次尝试系统代理和直连；失败时删除半成品，不留下坏文件。
pub fn download_to_file(
    url: &str,
    dest: &Path,
    mut on_progress: impl FnMut(u64),
) -> Result<String, String> {
    let mut last = String::from("没有可用的网络连接");
    for proxy in proxy_candidates() {
        let _ = std::fs::remove_file(dest);
        let file = match std::fs::File::create(dest) {
            Ok(file) => file,
            Err(e) => return Err(format!("创建下载文件失败: {e}")),
        };
        let download = (|| -> Result<String, String> {
            let resp = agent_with_timeout(proxy, Duration::from_secs(900))
                .get(url)
                .call()
                .map_err(|e| e.to_string())?;
            let mut reader = resp.into_reader();
            let mut writer = std::io::BufWriter::new(file);
            let mut hasher = Sha256::new();
            let mut total = 0u64;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| format!("下载中断: {e}"))?;
                if n == 0 {
                    break;
                }
                writer
                    .write_all(&buf[..n])
                    .map_err(|e| format!("写入下载文件失败: {e}"))?;
                hasher.update(&buf[..n]);
                total += n as u64;
                on_progress(total);
            }
            writer
                .flush()
                .map_err(|e| format!("写入下载文件失败: {e}"))?;
            Ok(format!("{:x}", hasher.finalize()))
        })();
        match download {
            Ok(hash) => return Ok(hash),
            Err(e) => last = e,
        }
    }
    let _ = std::fs::remove_file(dest);
    Err(last)
}

/// "v0.2.1" 是否比 "0.1.0" 新
/// 从文本里找出第一处 x.y.z 形式的版本号（"v0.2.1"、"tauri-cli-v2.13.0" 都能识别）
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let bytes = text.as_bytes();
    (0..bytes.len()).find_map(|start| {
        if !bytes[start].is_ascii_digit() {
            return None;
        }
        let mut index = start;
        let mut parts = [0u64; 3];
        for (slot, part) in parts.iter_mut().enumerate() {
            let digits_start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            *part = text.get(digits_start..index)?.parse().ok()?;
            if slot < 2 {
                if bytes.get(index) == Some(&b'.') {
                    index += 1;
                } else {
                    return None;
                }
            }
        }
        Some((parts[0], parts[1], parts[2]))
    })
}

/// `tag` 表示的版本是否比 `current` 新。只比较 x.y.z 三段，认不出版本号的文本视为"不比当前新"
pub fn is_newer(tag: &str, current: &str) -> bool {
    match (parse_version(tag), parse_version(current)) {
        (Some(tag), Some(current)) => tag > current,
        _ => false,
    }
}

/// 查询 GitHub 上最新的一次发布（`owner/repo`）
pub fn latest_release(repo: &str) -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = get(&url, Some("application/vnd.github+json"))?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("解析发布信息失败: {e}"))?;
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let assets = v["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|x| ReleaseAsset {
                    name: x["name"].as_str().unwrap_or("").to_string(),
                    size: x["size"].as_i64().unwrap_or(0),
                    digest: x["digest"].as_str().map(str::to_string),
                    url: x["browser_download_url"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let tag = text("tag_name");
    Ok(ReleaseInfo {
        newer: is_newer(&tag, APP_VERSION),
        tag,
        name: text("name"),
        url: text("html_url"),
        notes: text("body"),
        published_at: text("published_at"),
        assets,
    })
}

/// 网络时间相对本机时间的偏移（毫秒）
pub fn network_offset_ms() -> Result<i64, String> {
    let mut last = String::new();
    for url in TIME_SERVERS {
        let received = Utc::now();
        let resp = match agent(None).head(url).call() {
            Ok(resp) => resp,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        match resp
            .header("Date")
            .and_then(|d| DateTime::parse_from_rfc2822(d).ok())
        {
            Some(server) => return Ok((server.with_timezone(&Utc) - received).num_milliseconds()),
            None => last = format!("{url} 没有返回 Date 头"),
        }
    }
    Err(last)
}

/// 偏差小于 2 秒视为一致，不值得修正
pub const OFFSET_APPLY_THRESHOLD_MS: i64 = 2_000;
/// 偏差超过 1 分钟时提醒用户本机时间不准
pub const OFFSET_WARN_THRESHOLD_MS: i64 = 60_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        // 只比较三段：多出来的第四段不影响结果
        assert!(!is_newer("v0.1.0.1", "0.1.0"));
        assert!(!is_newer("garbage", "0.1.0"));
        assert!(!is_newer("v1", "0.1.0"));
        // 标签里带有别的前缀也能认出版本号
        assert!(is_newer("tauri-cli-v2.13.0", "0.1.0"));
        assert!(is_newer("release-0.1.1", "v0.1.0"));
        assert!(!is_newer("nightly-2026", "0.1.0"));
    }

    #[test]
    fn proxy_string_parsing_shape() {
        // 只验证不 panic：不同机器上的系统代理设置各不相同
        let _ = system_proxy();
    }
}
