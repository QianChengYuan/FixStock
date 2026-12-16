//! GitHub Releases 在线升级：检查最新版本、下载校验并替换当前可执行文件。

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const GITHUB_OWNER: &str = "QianChengYuan";
pub const GITHUB_REPO: &str = "FixStock";
pub const EXE_ASSET_NAME: &str = "FixStock.exe";
pub const SHA_ASSET_NAME: &str = "FixStock.exe.sha256";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub exe_url: String,
    pub sha_url: Option<String>,
    pub html_url: String,
}

#[derive(Clone, Debug)]
pub enum CheckResult {
    UpToDate {
        current: String,
        latest: String,
    },
    Available(UpdateInfo),
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn parse_version(version: &str) -> Vec<u64> {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts: Vec<u64> = core
        .split('.')
        .map(|p| p.trim().parse::<u64>().unwrap_or(0))
        .collect();
    while parts.len() < 3 {
        parts.push(0);
    }
    parts
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

fn client(timeout_secs: u64) -> std::result::Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .connect_timeout(Duration::from_secs(15))
        .user_agent(format!("FixStock/{}", current_version()))
        .build()
        .map_err(|e| format!("初始化网络客户端失败: {e}"))
}

fn get_text(url: &str, timeout_secs: u64) -> std::result::Result<String, String> {
    let resp = client(timeout_secs)?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("请求 GitHub 失败: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("读取 GitHub 响应失败: {e}"))?;
    if !status.is_success() {
        return Err(format!("GitHub 返回错误 HTTP {}: {}", status.as_u16(), body.chars().take(200).collect::<String>()));
    }
    Ok(body)
}

fn get_bytes(url: &str, timeout_secs: u64) -> std::result::Result<Vec<u8>, String> {
    let resp = client(timeout_secs)?
        .get(url)
        .header("Accept", "application/octet-stream")
        .send()
        .map_err(|e| format!("下载文件失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("下载失败 HTTP {}", status.as_u16()));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("读取下载内容失败: {e}"))?;
    Ok(bytes.to_vec())
}

pub fn check_latest() -> std::result::Result<CheckResult, String> {
    let url = format!(
        "https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/releases/latest"
    );
    let body = get_text(&url, 15)?;
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("解析 GitHub 响应失败: {e}"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "GitHub 发布信息缺少 tag_name".to_string())?
        .to_string();
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let current = current_version().to_string();
    if !is_newer(&latest, &current) {
        return Ok(CheckResult::UpToDate { current, latest });
    }
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "GitHub 发布信息缺少附件".to_string())?;
    let mut exe_url: Option<String> = None;
    let mut sha_url: Option<String> = None;
    for asset in assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if name.eq_ignore_ascii_case(EXE_ASSET_NAME)
            || (exe_url.is_none() && name.to_ascii_lowercase().ends_with(".exe"))
        {
            exe_url = Some(url.clone());
        }
        if name.eq_ignore_ascii_case(SHA_ASSET_NAME)
            || name.to_ascii_lowercase().ends_with(".sha256")
        {
            sha_url = Some(url);
        }
    }
    let exe_url = exe_url.ok_or_else(|| "最新发布中未找到可执行文件附件".to_string())?;
    Ok(CheckResult::Available(UpdateInfo {
        version: latest,
        tag,
        notes,
        exe_url,
        sha_url,
        html_url,
    }))
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

fn parse_expected_sha(text: &str) -> std::result::Result<String, String> {
    let token = text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if token.len() != 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("校验文件格式无效".to_string());
    }
    Ok(token)
}

/// 下载更新并校验 SHA-256，返回可执行文件字节。
pub fn fetch_update_bytes(info: &UpdateInfo) -> std::result::Result<Vec<u8>, String> {
    let bytes = get_bytes(&info.exe_url, 180)?;
    if bytes.len() < 10_000 || &bytes[..2] != b"MZ" {
        return Err("下载的文件不是有效的 Windows 可执行文件".to_string());
    }
    if let Some(sha_url) = &info.sha_url {
        let text = get_text(sha_url, 20)?;
        let expected = parse_expected_sha(&text)?;
        let actual = hex_encode(&Sha256::digest(&bytes));
        if actual != expected {
            return Err(format!("更新包校验失败：期望 {expected}，实际 {actual}"));
        }
    } else {
        return Err("发布中缺少 .sha256 校验文件，已中止更新".to_string());
    }
    Ok(bytes)
}

/// 下载并写入目标目录的 `<exe_name>.new`，返回暂存文件路径。
pub fn stage_update(
    info: &UpdateInfo,
    target_dir: &Path,
    exe_name: &str,
) -> std::result::Result<PathBuf, String> {
    let bytes = fetch_update_bytes(info)?;
    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("无法写入目标目录 {}: {e}", target_dir.display()))?;
    let staged = target_dir.join(format!("{exe_name}.new"));
    let tmp = target_dir.join(format!("{exe_name}.new.tmp"));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("写入更新文件失败: {e}"))?;
    if staged.exists() {
        let _ = std::fs::remove_file(&staged);
    }
    std::fs::rename(&tmp, &staged).map_err(|e| format!("保存更新文件失败: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
    }
    Ok(staged)
}

/// 下载更新到当前可执行文件所在目录（文件名为 `<当前文件名>.new`）。
pub fn stage_update_for_current(info: &UpdateInfo) -> std::result::Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| format!("获取程序路径失败: {e}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "无法获取程序所在目录".to_string())?;
    let name = current
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "无法获取程序文件名".to_string())?;
    stage_update(info, dir, name)
}

fn swap_executable(current: &Path, staged: &Path) -> std::result::Result<PathBuf, String> {
    let old = PathBuf::from(format!("{}.old", current.display()));
    if old.exists() {
        let _ = std::fs::remove_file(&old);
    }
    std::fs::rename(current, &old)
        .map_err(|e| format!("无法替换当前程序（请检查写入权限）: {e}"))?;
    if let Err(e) = std::fs::rename(staged, current) {
        let _ = std::fs::rename(&old, current);
        return Err(format!("写入新版本失败: {e}"));
    }
    Ok(old)
}

/// 用暂存的新版本替换当前可执行文件，并启动新进程；调用方随后应退出当前进程。
pub fn apply_update_and_restart(staged: &Path) -> std::result::Result<(), String> {
    let current = std::env::current_exe().map_err(|e| format!("获取程序路径失败: {e}"))?;
    let old = swap_executable(&current, staged)?;
    let arg = format!("--cleanup-old={}", old.display());
    let spawned = std::process::Command::new(&current)
        .arg(arg)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Err(e) = spawned {
        let _ = std::fs::rename(&current, staged);
        let _ = std::fs::rename(&old, &current);
        return Err(format!("启动新版本失败: {e}"));
    }
    Ok(())
}

/// 启动时清理旧版本备份（`<exe>.old` 与 `--cleanup-old=` 指定文件）。
pub fn cleanup_old_executables() {
    for arg in std::env::args().skip(1) {
        if let Some(path) = arg.strip_prefix("--cleanup-old=") {
            let _ = std::fs::remove_file(path);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
            let old = exe.with_file_name(format!("{name}.old"));
            let _ = std::fs::remove_file(old);
        }
    }
}

/// 便于命令行测试：检查、下载并暂存更新，返回暂存文件路径。
pub fn run_download_for_test(
    target_dir: &Path,
) -> std::result::Result<(String, PathBuf), String> {
    match check_latest()? {
        CheckResult::UpToDate { .. } => Err("当前已是最新版本".to_string()),
        CheckResult::Available(info) => {
            let staged = stage_update(&info, target_dir, "FixStock.exe")?;
            Ok((info.version, staged))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("v1.2.0", "1.1.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
        assert_eq!(parse_version("v1.2.3-beta+meta"), vec![1, 2, 3]);
    }

    #[test]
    fn sha_parse() {
        let hash = "a".repeat(64);
        assert_eq!(parse_expected_sha(&format!("{hash}  FixStock.exe\n")).unwrap(), hash);
        assert!(parse_expected_sha("abc").is_err());
    }

    #[test]
    fn swap_executable_replaces_and_backs_up() {
        let dir = std::env::temp_dir().join(format!("fixstock_swap_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let current = dir.join("FixStock.exe");
        let staged = dir.join("FixStock.exe.new");
        std::fs::write(&current, b"old-version").unwrap();
        std::fs::write(&staged, b"new-version").unwrap();
        let old = swap_executable(&current, &staged).unwrap();
        assert_eq!(std::fs::read(&current).unwrap(), b"new-version");
        assert_eq!(std::fs::read(&old).unwrap(), b"old-version");
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
