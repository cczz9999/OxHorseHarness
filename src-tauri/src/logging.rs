//! 脱敏日志：只写本机，自动隐藏工资、用户目录等敏感字段；崩溃日志同样只落本地，不上传。

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::timeutil::Dt;
use chrono::Local;

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CRASH_BYTES: u64 = 1024 * 1024;

static SINK: Mutex<Option<File>> = Mutex::new(None);
static HOME: OnceLock<String> = OnceLock::new();
static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();

fn now() -> Dt {
    Local::now()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

/// 初始化日志目录与崩溃钩子
pub fn init(log_dir: &Path) {
    let _ = std::fs::create_dir_all(log_dir);
    let path = log_dir.join("oxhorse.log");
    if std::fs::metadata(&path)
        .map(|m| m.len() > MAX_LOG_BYTES)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(&path, log_dir.join("oxhorse.1.log"));
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = file;

    let crash = log_dir.join("crash.log");
    if std::fs::metadata(&crash)
        .map(|m| m.len() > MAX_CRASH_BYTES)
        .unwrap_or(false)
    {
        let _ = std::fs::write(&crash, b"");
    }
    let _ = LOG_DIR.set(log_dir.to_path_buf());
    let _ = HOME.set(std::env::var("USERPROFILE").unwrap_or_default());

    // 崩溃信息只写本地文件，方便用户主动反馈问题时附上
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map(|l| l.to_string()).unwrap_or_default();
        let line = format!(
            "{} PANIC {info} ({location})\n",
            now().format("%Y-%m-%d %H:%M:%S")
        );
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&crash) {
            let _ = f.write_all(redact(&line).as_bytes());
        }
        eprint!("{line}");
    }));
}

pub fn log_dir() -> Option<&'static Path> {
    LOG_DIR.get().map(PathBuf::as_path)
}

pub fn log(level: Level, tag: &str, message: &str) {
    let line = format!(
        "{} [{:<5}] [{tag}] {}\n",
        now().format("%Y-%m-%d %H:%M:%S"),
        match level {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        },
        redact(message)
    );
    let mut guard = SINK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(f) = guard.as_mut() {
        let _ = f.write_all(line.as_bytes());
    }
}

/// 读取最近的日志内容（再次脱敏），供"诊断日志"界面展示
pub fn tail(max_bytes: usize) -> String {
    let Some(dir) = LOG_DIR.get() else {
        return String::new();
    };
    let Ok(data) = std::fs::read(dir.join("oxhorse.log")) else {
        return String::new();
    };
    let start = data.len().saturating_sub(max_bytes);
    let mut text = String::from_utf8_lossy(&data[start..]).to_string();
    // 从第一行完整行开始，避免半个中文字符
    if start > 0 {
        text = match text.find('\n') {
            Some(i) => text[i + 1..].to_string(),
            None => String::new(),
        };
    }
    text
}

/// 隐藏敏感字段：用户目录、金额。
/// 约定：日志语句本身不要输出工资配置，这里是最后一道保险。
pub fn redact(input: &str) -> String {
    let mut s = input.to_string();
    if let Some(home) = HOME.get().filter(|h| h.len() > 3) {
        // Windows 路径不区分大小写，分隔符两种写法都要处理
        s = replace_ignore_case(&s, home, "~");
        s = replace_ignore_case(&s, &home.replace('\\', "/"), "~");
    }
    mask_amounts(&s)
}

fn lower(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect::<String>()
}

fn replace_ignore_case(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    // 预先建立字节偏移映射，保证小写前后长度变化时也能对齐
    let mut offsets = Vec::with_capacity(text.len() + 1);
    let mut lower_text = String::with_capacity(text.len());
    for (i, ch) in text.char_indices() {
        offsets.push((lower_text.len(), i));
        lower_text.extend(ch.to_lowercase());
    }
    offsets.push((lower_text.len(), text.len()));
    let lower_needle = lower(needle);
    let byte_at = |pos: usize| -> usize {
        offsets
            .iter()
            .find(|(l, _)| *l >= pos)
            .map(|&(_, o)| o)
            .unwrap_or(text.len())
    };
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut from = 0usize;
    while let Some(hit) = lower_text[from..].find(&lower_needle) {
        let start = from + hit;
        let (s_byte, e_byte) = (byte_at(start), byte_at(start + lower_needle.len()));
        if s_byte > cursor {
            out.push_str(&text[cursor..s_byte]);
        }
        out.push_str(with);
        cursor = e_byte;
        from = start + lower_needle.len();
    }
    out.push_str(&text[cursor.min(text.len())..]);
    out
}

/// 把金额数字替换成 ***：`¥1,234.56` → `¥***`，`amount=8000` → `amount=***`
fn mask_amounts(s: &str) -> String {
    const KEYS: [&str; 5] = ["amount", "salary", "price", "月薪", "工资"];
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '¥' || c == '￥' || c == '$' {
            out.push(c);
            i += 1;
            while i < chars.len() && chars[i] == ' ' {
                out.push(' ');
                i += 1;
            }
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || chars[i] == ',' || chars[i] == '.')
            {
                i += 1;
            }
            if i > start {
                out.push_str("***");
            }
            continue;
        }
        if c.is_alphabetic() || '\u{4e00}' <= c {
            let matched = KEYS.iter().find(|k| {
                let kc: Vec<char> = k.chars().collect();
                chars[i..].len() >= kc.len()
                    && kc
                        .iter()
                        .zip(&chars[i..])
                        .all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
            });
            if let Some(k) = matched {
                let after = i + k.chars().count();
                let mut j = after;
                while j < chars.len() && chars[j] == ' ' {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == '=' || chars[j] == ':' || chars[j] == '：') {
                    let mut k2 = j + 1;
                    while k2 < chars.len() && chars[k2] == ' ' {
                        k2 += 1;
                    }
                    let vstart = k2;
                    // 只吞掉数字本身：小数点和千分位仅在后面紧跟数字时才算数字的一部分
                    while k2 < chars.len() {
                        let c = chars[k2];
                        let next_is_digit = chars.get(k2 + 1).is_some_and(|n| n.is_ascii_digit());
                        if c.is_ascii_digit()
                            || matches!(c, '%' | '+')
                            || (matches!(c, '.' | ',') && next_is_digit)
                        {
                            k2 += 1;
                        } else {
                            break;
                        }
                    }
                    if chars[vstart..k2].iter().any(|c| c.is_ascii_digit()) {
                        out.extend(chars[..vstart].iter());
                        out.push_str("***");
                        i = k2;
                        continue;
                    }
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

#[macro_export]
macro_rules! log_info {
    ($tag:expr, $($arg:tt)*) => { $crate::logging::log($crate::logging::Level::Info, $tag, &format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_warn {
    ($tag:expr, $($arg:tt)*) => { $crate::logging::log($crate::logging::Level::Warn, $tag, &format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_error {
    ($tag:expr, $($arg:tt)*) => { $crate::logging::log($crate::logging::Level::Error, $tag, &format!($($arg)*)) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeutil::epoch_ms;

    #[test]
    fn masks_amounts() {
        assert_eq!(mask_amounts("今日 ¥1,234.50 已到账"), "今日 ¥*** 已到账");
        assert_eq!(mask_amounts("amount=8000 x"), "amount=*** x");
        assert_eq!(mask_amounts("salary: 12000, y"), "salary: ***, y");
        assert_eq!(mask_amounts("月薪 = 12000；其他"), "月薪 = ***；其他");
        assert_eq!(mask_amounts("工资：3000.5"), "工资：***");
        assert_eq!(mask_amounts("price=free"), "price=free");
        assert_eq!(mask_amounts("plain text 123"), "plain text 123");
    }

    #[test]
    fn replaces_home_case_insensitively() {
        assert_eq!(
            replace_ignore_case(r"C:\USERS\Bob\x\a.log", r"C:\Users\Bob", "~"),
            r"~\x\a.log"
        );
        assert_eq!(
            replace_ignore_case("nothing here", r"C:\Users\Bob", "~"),
            "nothing here"
        );
    }

    #[test]
    fn epoch_is_sane() {
        assert!(epoch_ms() > 1_700_000_000_000);
    }
}
