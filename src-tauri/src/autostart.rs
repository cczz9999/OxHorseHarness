//! 开机自启：写 HKCU\Software\Microsoft\Windows\CurrentVersion\Run，不需要管理员权限。
//!
//! 这里会改动用户的真实注册表，所以不写单元测试。

use crate::i18n::tr_err;
use std::io;

use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "OxHorseHarness";

/// 让注册表与配置保持一致；返回最终是否处于自启状态
pub fn apply(enabled: bool) -> Result<bool, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(RUN_KEY)
        .map_err(|e| tr_err("error.autostartOpen", e))?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| tr_err("error.exePath", e))?;
        key.set_value(VALUE_NAME, &format!("\"{}\" --autostart", exe.display()))
            .map_err(|e| tr_err("error.autostartWrite", e))?;
        return Ok(true);
    }
    match key.delete_value(VALUE_NAME) {
        Ok(()) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(tr_err("error.autostartRemove", e)),
    }
}
