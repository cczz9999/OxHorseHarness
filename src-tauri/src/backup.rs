//! 加密备份：密码经 Argon2id 派生密钥，用 AES-256-GCM 加密全量配置与历史。
//! 密码只存在于内存，不落盘。

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use chrono::Local;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::db::{AppUsage, DayRecord};
use crate::i18n::{tr, tr_err, trf};
use crate::settings::Settings;

const MAGIC: &[u8] = b"OXHORSE-BACKUP-1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
/// 密码最短长度
pub const MIN_PASSWORD: usize = 4;

/// 备份文件的明文结构
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub version: u32,
    pub exported_at: String,
    pub settings: Settings,
    pub daily: Vec<DayRecord>,
    pub app_usage: Vec<AppUsage>,
}

fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; KEY_LEN], String> {
    let params = Params::new(64 * 1024, 3, 1, Some(KEY_LEN)).map_err(|e| e.to_string())?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; KEY_LEN];
    argon
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| tr_err("error.keyDerive", e))?;
    Ok(key)
}

pub fn encrypt(plain: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);

    let key = derive_key(password, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: MAGIC,
            },
        )
        .map_err(|_| tr("error.encrypt"))?;

    let mut out = Vec::with_capacity(MAGIC.len() + SALT_LEN + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt(data: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let header = MAGIC.len() + SALT_LEN + NONCE_LEN;
    if data.len() < header + 16 || &data[..MAGIC.len()] != MAGIC {
        return Err(tr("error.backupInvalid"));
    }
    let salt = &data[MAGIC.len()..MAGIC.len() + SALT_LEN];
    let nonce = &data[MAGIC.len() + SALT_LEN..header];
    let ciphertext = &data[header..];

    let key = derive_key(password, salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad: MAGIC,
            },
        )
        .map_err(|_| tr("error.backupPassword"))
}

pub fn export(
    settings: &Settings,
    daily: Vec<DayRecord>,
    usage: Vec<AppUsage>,
    password: &str,
) -> Result<Vec<u8>, String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(trf(
            "error.backupPasswordShort",
            &[("min", &MIN_PASSWORD.to_string())],
        ));
    }
    let backup = Backup {
        version: 1,
        exported_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        settings: settings.clone(),
        daily,
        app_usage: usage,
    };
    let plain = serde_json::to_vec(&backup).map_err(|e| e.to_string())?;
    encrypt(&plain, password)
}

pub fn import(data: &[u8], password: &str) -> Result<Backup, String> {
    let plain = decrypt(data, password)?;
    serde_json::from_slice::<Backup>(&plain).map_err(|e| tr_err("error.backupParse", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrong_password() {
        let data = encrypt(b"secret salary 12345", "hunter2").unwrap();
        assert!(data.starts_with(MAGIC));
        assert_eq!(decrypt(&data, "hunter2").unwrap(), b"secret salary 12345");
        assert!(decrypt(&data, "hunter3").is_err());
        assert!(decrypt(b"not a backup at all............", "hunter2").is_err());
        // 同一密码每次加密结果都不同（随机盐与 nonce）
        assert_ne!(
            encrypt(b"x", "hunter2").unwrap(),
            encrypt(b"x", "hunter2").unwrap()
        );
    }

    #[test]
    fn backup_roundtrip() {
        let settings = Settings::default().normalized();
        let daily = vec![DayRecord::empty("2026-12-09")];
        let usage = vec![AppUsage {
            date: "2026-12-09".into(),
            process: "code".into(),
            seconds: 10,
            ot_seconds: 0,
            category: "work".into(),
        }];
        let file = export(&settings, daily, usage, "abcd").unwrap();
        let back = import(&file, "abcd").unwrap();
        assert_eq!(back.version, 1);
        assert_eq!(back.daily.len(), 1);
        assert_eq!(back.app_usage.len(), 1);
        assert_eq!(back.settings.payday.day, settings.payday.day);
        assert!(export(&settings, vec![], vec![], "ab").is_err());
    }
}
