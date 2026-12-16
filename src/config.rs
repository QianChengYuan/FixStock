use crate::error::Result;
use std::path::PathBuf;

/// 应用配置文件（位于程序所在目录），保存数据目录与上次登录凭据。
/// 数据库位置不能在数据库内部配置，因此使用独立配置文件。
#[derive(Clone, Debug, Default)]
pub struct AppConfig {
    pub data_dir: Option<PathBuf>,
    pub last_user: Option<String>,
    /// DPAPI 加密后的密码（十六进制），仅在 Windows 下可用。
    pub password: Option<String>,
}

/// 软件安装目录（可执行文件所在目录）。
pub fn install_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    install_dir().join("fixstock.config")
}

impl AppConfig {
    pub fn load() -> Self {
        let Ok(text) = std::fs::read_to_string(config_path()) else {
            return Self::default();
        };
        let mut cfg = Self::default();
        for line in text.lines() {
            let line = line.trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            match key.trim() {
                "data_dir" => cfg.data_dir = Some(PathBuf::from(value)),
                "last_user" => cfg.last_user = Some(value.to_string()),
                "password" => cfg.password = Some(value.to_string()),
                _ => {}
            }
        }
        cfg
    }

    pub fn save(&self) -> Result<()> {
        let mut out = String::new();
        if let Some(dir) = &self.data_dir {
            out.push_str(&format!("data_dir={}\n", dir.display()));
        }
        if let Some(user) = &self.last_user {
            out.push_str(&format!("last_user={}\n", user));
        }
        if let Some(password) = &self.password {
            out.push_str(&format!("password={}\n", password));
        }
        let path = config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, out)?;
        Ok(())
    }

    /// 保存或清除上次登录凭据（保留已有的数据目录设置）。
    /// `remember` 为 false 时同时清除账号与密码。
    pub fn set_credentials(
        &mut self,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<()> {
        let next_user = username
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        let next_password = match (&next_user, password) {
            (Some(_), Some(p)) if !p.is_empty() => protect_secret(p),
            _ => None,
        };
        if self.last_user == next_user && self.password == next_password {
            return Ok(());
        }
        self.last_user = next_user;
        self.password = next_password;
        self.save()
    }

    /// 解密上次保存的密码；未保存或解密失败返回 None。
    pub fn saved_password(&self) -> Option<String> {
        self.password.as_deref().and_then(unprotect_secret)
    }
}

#[cfg(target_os = "windows")]
fn protect_secret(plain: &str) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};

    let bytes = plain.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut output,
        )
    };
    if ok == 0 {
        return None;
    }
    let encrypted = unsafe {
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(output.pbData as _);
        vec
    };
    Some(hex_encode(&encrypted))
}

#[cfg(target_os = "windows")]
fn unprotect_secret(encoded: &str) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

    let bytes = hex_decode(encoded)?;
    if bytes.is_empty() {
        return None;
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let mut description: *mut u16 = std::ptr::null_mut();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            &mut description,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut output,
        )
    };
    if ok == 0 {
        return None;
    }
    unsafe {
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let plain = String::from_utf8(slice.to_vec()).ok();
        LocalFree(output.pbData as _);
        if !description.is_null() {
            LocalFree(description as _);
        }
        plain
    }
}

#[cfg(not(target_os = "windows"))]
fn protect_secret(_plain: &str) -> Option<String> {
    None
}

#[cfg(not(target_os = "windows"))]
fn unprotect_secret(_encoded: &str) -> Option<String> {
    None
}

#[cfg(target_os = "windows")]
fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{:02x}", b);
    }
    s
}

#[cfg(target_os = "windows")]
fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn secret_roundtrip() {
        let encrypted = protect_secret("admin123!测试").expect("加密失败");
        assert_ne!(encrypted, "admin123!测试");
        assert_eq!(unprotect_secret(&encrypted).as_deref(), Some("admin123!测试"));
        assert_eq!(unprotect_secret("not-hex"), None);
        assert_eq!(unprotect_secret("00"), None);
    }
}
