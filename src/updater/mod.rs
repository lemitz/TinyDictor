//! Двухуровневый автоапдейтер Диктора (без сторонних сетевых/крипто-крейтов):
//! 1. **Модели** (`en-ru-uk.tzf.gz`, `silero_vad.onnx.gz`, `tinypar.tpar.gz`) из `dkaraush/tinyasr/models/`
//!    с `ETag` (`304 Not Modified`), проверкой git blob SHA-1 и **пробной загрузкой** в `tinyasr::Models`
//!    до атомарной записи в каталог данных приложения.
//! 2. **Приложение (`dictor.exe`)** из GitHub Releases репозитория форка (`update_repo`)
//!    с проверкой `SHA256SUMS.txt` и безопасной заменой файла с откатом.

pub mod crypto;
pub mod http;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use serde::{Deserialize, Serialize};
use tinyasr::Models;

use crate::asr::assets::{self, ModelKind};
use crate::asr::engine::{AsrCpuProfile, AsrEngine};
use crate::storage::logger::{LogLevel, log_event};
use crate::storage::paths;

const UPSTREAM_MODELS_API: &str = "https://api.github.com/repos/dkaraush/tinyasr/contents/models";
const AUTO_CHECK_INTERVAL_S: u64 = 24 * 60 * 60;
const API_MAX_BYTES: usize = 2 * 1024 * 1024;
const MODEL_MAX_BYTES: usize = 80 * 1024 * 1024;
const EXE_MAX_BYTES: usize = 120 * 1024 * 1024;
const CHECKSUM_MAX_BYTES: usize = 256 * 1024;
const API_TIMEOUT_MS: u32 = 15_000;
const DOWNLOAD_TIMEOUT_MS: u32 = 180_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdaterState {
    pub last_check_unix_s: u64,
    pub models_etag: Option<String>,
    pub release_etag: Option<String>,
    pub release_repo: String,
    pub last_notified_version: Option<String>,
}

impl UpdaterState {
    pub fn load_default() -> Self {
        let Ok(path) = paths::updater_state_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_default(&self) {
        if let Ok(path) = paths::updater_state_path()
            && let Ok(bytes) = serde_json::to_vec_pretty(self)
        {
            let _ = paths::atomic_write(&path, &bytes);
        }
    }

    pub fn should_auto_check(&self, now_s: u64) -> bool {
        now_s.saturating_sub(self.last_check_unix_s) >= AUTO_CHECK_INTERVAL_S
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub exe_url: Option<String>,
    pub sha256sums_url: Option<String>,
}

#[derive(Clone, Debug)]
pub struct IncompatibleModel {
    pub file_name: String,
    pub reason: String,
}

pub struct UpdateCheckReport {
    pub updated_models: Vec<String>,
    pub incompatible_models: Vec<IncompatibleModel>,
    pub reloaded_models: Option<Arc<Models>>,
    pub app_release: Option<AppReleaseInfo>,
    pub errors: Vec<String>,
    pub skipped_cooldown: bool,
}

impl UpdateCheckReport {
    pub fn summary_line(&self) -> String {
        let mut parts = Vec::new();
        if !self.updated_models.is_empty() {
            parts.push(format!(
                "Обновлены модели: {}",
                self.updated_models.join(", ")
            ));
        }
        if let Some(rel) = &self.app_release {
            parts.push(format!("Доступен Диктор v{}", rel.version));
        }
        if !self.incompatible_models.is_empty() {
            let names: Vec<&str> = self
                .incompatible_models
                .iter()
                .map(|m| m.file_name.as_str())
                .collect();
            parts.push(format!(
                "Модели {} требуют новой версии движка",
                names.join(", ")
            ));
        }
        if parts.is_empty() {
            if let Some(err) = self.errors.first() {
                format!("Ошибка проверки обновлений: {err}")
            } else {
                format!(
                    "Всё актуально (Диктор v{}, tinyasr v{})",
                    env!("CARGO_PKG_VERSION"),
                    tinyasr::version()
                )
            }
        } else {
            parts.join(" · ")
        }
    }
}

#[derive(Deserialize)]
struct GithubContentEntry {
    name: String,
    sha: String,
    size: u64,
    download_url: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

#[derive(Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
}

/// Запускает фоновую проверку обновлений моделей и (если задан `update_repo`) релизов приложения.
pub fn spawn_update_check(
    manual: bool,
    update_repo: String,
    cpu_profile: AsrCpuProfile,
    on_done: impl FnOnce(UpdateCheckReport) + Send + 'static,
) {
    let _ = thread::Builder::new()
        .name("dictor-updater".to_string())
        .spawn(move || {
            let report = run_update_check(manual, &update_repo, cpu_profile);
            on_done(report);
        });
}

pub fn run_update_check(
    manual: bool,
    update_repo: &str,
    cpu_profile: AsrCpuProfile,
) -> UpdateCheckReport {
    let mut state = UpdaterState::load_default();
    let now_s = paths::unix_time_s();
    if !manual && !state.should_auto_check(now_s) {
        return UpdateCheckReport {
            updated_models: Vec::new(),
            incompatible_models: Vec::new(),
            reloaded_models: None,
            app_release: None,
            errors: Vec::new(),
            skipped_cooldown: true,
        };
    }

    let mut report = UpdateCheckReport {
        updated_models: Vec::new(),
        incompatible_models: Vec::new(),
        reloaded_models: None,
        app_release: None,
        errors: Vec::new(),
        skipped_cooldown: false,
    };

    match check_and_update_models(&mut state, manual, cpu_profile) {
        Ok(sync) => {
            report.updated_models = sync.updated;
            report.incompatible_models = sync.incompatible;
            report.reloaded_models = sync.reloaded;
        }
        Err(err) => {
            log_event(LogLevel::Warn, "updater", format!("models check: {err}"));
            report.errors.push(err);
        }
    }

    let clean_repo = sanitize_repo_slug(update_repo);
    if !clean_repo.is_empty() {
        if state.release_repo != clean_repo {
            state.release_repo = clean_repo.clone();
            state.release_etag = None;
        }
        match check_latest_release(&clean_repo, &mut state, manual) {
            Ok(rel) => report.app_release = rel,
            Err(err) => {
                log_event(LogLevel::Warn, "updater", format!("release check: {err}"));
                report.errors.push(err);
            }
        }
    }

    state.last_check_unix_s = now_s;
    state.save_default();
    report
}

struct ModelSyncResult {
    updated: Vec<String>,
    incompatible: Vec<IncompatibleModel>,
    reloaded: Option<Arc<Models>>,
}

fn check_and_update_models(
    state: &mut UpdaterState,
    ignore_etag: bool,
    cpu_profile: AsrCpuProfile,
) -> Result<ModelSyncResult, String> {
    let etag = if ignore_etag {
        None
    } else {
        state.models_etag.as_deref()
    };
    let resp = http::https_get(
        UPSTREAM_MODELS_API,
        etag,
        Some("application/vnd.github+json"),
        API_MAX_BYTES,
        API_TIMEOUT_MS,
    )?;

    if resp.status == 304 {
        return Ok(ModelSyncResult {
            updated: Vec::new(),
            incompatible: Vec::new(),
            reloaded: None,
        });
    }
    if resp.status != 200 {
        return Err(format!("GitHub API моделей вернул HTTP {}", resp.status));
    }
    let entries: Vec<GithubContentEntry> = serde_json::from_slice(&resp.body)
        .map_err(|e| format!("Не удалось разобрать список моделей: {e}"))?;

    let mut cur_asr = assets::active_gz_bytes(ModelKind::Asr).0.into_owned();
    let mut cur_vad = assets::active_gz_bytes(ModelKind::Vad).0.into_owned();
    let mut cur_para = assets::active_gz_bytes(ModelKind::Para).0.into_owned();

    let mut updated = Vec::new();
    let mut incompatible = Vec::new();
    let mut latest_loaded: Option<Arc<Models>> = None;

    for kind in ModelKind::ALL {
        let name = kind.file_name();
        let Some(entry) = entries.iter().find(|e| e.name == name) else {
            continue;
        };
        if entry.size == 0 || entry.size as usize > MODEL_MAX_BYTES {
            continue;
        }
        let current_bytes = match kind {
            ModelKind::Asr => &cur_asr,
            ModelKind::Vad => &cur_vad,
            ModelKind::Para => &cur_para,
        };
        let local_sha = crypto::git_blob_sha1(current_bytes);
        if crypto::hex_eq_ct(&local_sha, &entry.sha) {
            continue;
        }
        let Some(download_url) = entry.download_url.as_deref() else {
            continue;
        };
        http::validate_github_url(download_url)?;
        log_event(LogLevel::Info, "updater", format!("Downloading model {name}"));
        let dl = http::https_get(download_url, None, None, MODEL_MAX_BYTES, DOWNLOAD_TIMEOUT_MS)?;
        if dl.status != 200 {
            return Err(format!("Не удалось скачать {name}: HTTP {}", dl.status));
        }
        let actual_sha = crypto::git_blob_sha1(&dl.body);
        if !crypto::hex_eq_ct(&actual_sha, &entry.sha) {
            return Err(format!("Не совпал SHA-1 для {name}"));
        }

        // Пробная загрузка ДО записи на диск: если формат модели новее текущего движка,
        // оставляем рабочую версию нетронутой.
        let (test_asr, test_vad, test_para) = match kind {
            ModelKind::Asr => (dl.body.as_slice(), cur_vad.as_slice(), cur_para.as_slice()),
            ModelKind::Vad => (cur_asr.as_slice(), dl.body.as_slice(), cur_para.as_slice()),
            ModelKind::Para => (cur_asr.as_slice(), cur_vad.as_slice(), dl.body.as_slice()),
        };
        match AsrEngine::build_models_from_gz(test_asr, test_vad, test_para, cpu_profile.threads) {
            Ok(models) => {
                let target = assets::override_path(kind)
                    .map_err(|e| format!("Не удалось определить путь для {name}: {e}"))?;
                paths::atomic_write(&target, &dl.body)
                    .map_err(|e| format!("Не удалось сохранить {name}: {e}"))?;
                match kind {
                    ModelKind::Asr => cur_asr = dl.body,
                    ModelKind::Vad => cur_vad = dl.body,
                    ModelKind::Para => cur_para = dl.body,
                }
                latest_loaded = Some(models);
                updated.push(name.to_string());
                log_event(LogLevel::Info, "updater", format!("Updated model {name}"));
            }
            Err(reason) => {
                log_event(
                    LogLevel::Warn,
                    "updater",
                    format!("Rejected incompatible model {name}: {reason}"),
                );
                incompatible.push(IncompatibleModel {
                    file_name: name.to_string(),
                    reason,
                });
            }
        }
    }

    if incompatible.is_empty() {
        state.models_etag = resp.etag;
    }

    Ok(ModelSyncResult {
        updated,
        incompatible,
        reloaded: latest_loaded,
    })
}

fn check_latest_release(
    repo: &str,
    state: &mut UpdaterState,
    ignore_etag: bool,
) -> Result<Option<AppReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let etag = if ignore_etag {
        None
    } else {
        state.release_etag.as_deref()
    };
    let resp = http::https_get(
        &url,
        etag,
        Some("application/vnd.github+json"),
        API_MAX_BYTES,
        API_TIMEOUT_MS,
    )?;

    if resp.status == 304 || resp.status == 404 {
        return Ok(None);
    }
    if resp.status != 200 {
        return Err(format!("GitHub Releases вернул HTTP {}", resp.status));
    }
    state.release_etag = resp.etag;

    let release: GithubRelease = serde_json::from_slice(&resp.body)
        .map_err(|e| format!("Не удалось разобрать JSON релиза: {e}"))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }

    let current = env!("CARGO_PKG_VERSION");
    if !is_newer_version(current, &release.tag_name) {
        return Ok(None);
    }

    let exe_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("dictor.exe"))
        .map(|a| a.browser_download_url.clone())
        .filter(|u| http::validate_github_url(u).is_ok());

    let sha256sums_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone())
        .filter(|u| http::validate_github_url(u).is_ok());

    let clean_ver = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    Ok(Some(AppReleaseInfo {
        version: clean_ver,
        tag_name: release.tag_name,
        html_url: release.html_url,
        exe_url,
        sha256sums_url,
    }))
}

/// Скачивает новый `dictor.exe` и `SHA256SUMS.txt`, проверяет SHA-256 и PE-заголовок `MZ`.
pub fn download_and_stage_windows_update(release: &AppReleaseInfo) -> Result<PathBuf, String> {
    let exe_url = release
        .exe_url
        .as_deref()
        .ok_or("В релизе отсутствует файл dictor.exe")?;
    let sums_url = release
        .sha256sums_url
        .as_deref()
        .ok_or("В релизе отсутствует SHA256SUMS.txt — обновление без проверки подписи отменено")?;

    let sums_resp = http::https_get(sums_url, None, None, CHECKSUM_MAX_BYTES, API_TIMEOUT_MS)?;
    if sums_resp.status != 200 {
        return Err(format!(
            "Не удалось скачать SHA256SUMS.txt: HTTP {}",
            sums_resp.status
        ));
    }
    let sums_text = String::from_utf8_lossy(&sums_resp.body);
    let expected_sha256 = parse_sha256sums(&sums_text, "dictor.exe")
        .ok_or("В SHA256SUMS.txt не найдена запись для dictor.exe")?;

    let exe_resp = http::https_get(exe_url, None, None, EXE_MAX_BYTES, DOWNLOAD_TIMEOUT_MS)?;
    if exe_resp.status != 200 {
        return Err(format!(
            "Не удалось скачать dictor.exe: HTTP {}",
            exe_resp.status
        ));
    }
    if exe_resp.body.len() < 1024 * 1024 || !exe_resp.body.starts_with(b"MZ") {
        return Err("Скачанный файл не является корректным Windows PE-бинариком".to_string());
    }
    let actual_sha256 = crypto::sha256_hex(&exe_resp.body);
    if !crypto::hex_eq_ct(&actual_sha256, &expected_sha256) {
        return Err("Контрольная сумма SHA-256 нового dictor.exe не совпала!".to_string());
    }

    let updates_dir = paths::updates_dir().map_err(|e| format!("Каталог обновлений: {e}"))?;
    fs::create_dir_all(&updates_dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    let safe_ver: String = release
        .version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let staged = updates_dir.join(format!("dictor-{safe_ver}.exe"));
    paths::atomic_write(&staged, &exe_resp.body)
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?;
    Ok(staged)
}

/// Запускает скрытый `.cmd`-скрипт, который дождётся завершения текущего процесса,
/// безопасно подменит `dictor.exe` (с откатом при ошибке) и запустит новую версию.
#[cfg(target_os = "windows")]
pub fn launch_windows_self_replace(staged_exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Не удалось определить путь exe: {e}"))?;
    let backup_exe = current_exe.with_extension("exe.old");
    let pid = std::process::id();

    let updates_dir = paths::updates_dir().map_err(|e| format!("Каталог обновлений: {e}"))?;
    let script_path = updates_dir.join("apply-update.cmd");

    let cur_s = current_exe.to_string_lossy().replace('%', "%%");
    let bak_s = backup_exe.to_string_lossy().replace('%', "%%");
    let new_s = staged_exe.to_string_lossy().replace('%', "%%");

    let script = format!(
        "@echo off\r\n\
chcp 65001 >nul\r\n\
set \"PID={pid}\"\r\n\
set \"CUR={cur_s}\"\r\n\
set \"BAK={bak_s}\"\r\n\
set \"NEW={new_s}\"\r\n\
for /L %%i in (1,1,60) do (\r\n\
  tasklist /FI \"PID eq %PID%\" 2>nul | find \"%PID%\" >nul\r\n\
  if errorlevel 1 goto replace\r\n\
  ping -n 1 -w 500 127.0.0.1 >nul\r\n\
)\r\n\
:replace\r\n\
if exist \"%BAK%\" del /F /Q \"%BAK%\" >nul 2>&1\r\n\
move /Y \"%CUR%\" \"%BAK%\" >nul 2>&1\r\n\
if errorlevel 1 goto rollback\r\n\
move /Y \"%NEW%\" \"%CUR%\" >nul 2>&1\r\n\
if errorlevel 1 goto rollback\r\n\
start \"\" \"%CUR%\"\r\n\
del /F /Q \"%~f0\" >nul 2>&1\r\n\
exit /b 0\r\n\
:rollback\r\n\
if exist \"%BAK%\" if not exist \"%CUR%\" move /Y \"%BAK%\" \"%CUR%\" >nul 2>&1\r\n\
start \"\" \"%CUR%\"\r\n\
del /F /Q \"%~f0\" >nul 2>&1\r\n\
exit /b 1\r\n"
    );

    paths::atomic_write(&script_path, script.as_bytes())
        .map_err(|e| format!("Не удалось записать скрипт обновления: {e}"))?;

    Command::new("cmd.exe")
        .args(["/C", &script_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Не удалось запустить установщик обновления: {e}"))?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn launch_windows_self_replace(_staged_exe: &Path) -> Result<(), String> {
    Err("Автозамена бинарного файла поддерживается только на Windows".to_string())
}

/// Удаляет оставшийся после прошлого обновления `dictor.exe.old`, если он есть.
pub fn cleanup_old_binary() {
    #[cfg(target_os = "windows")]
    if let Ok(cur) = std::env::current_exe() {
        let old = cur.with_extension("exe.old");
        if old.is_file() {
            let _ = fs::remove_file(old);
        }
    }
}

/// Проверяет и нормализует строку вида `owner/repo`. Некорректное значение превращает в `""`.
pub fn sanitize_repo_slug(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_end_matches(".git")
        .trim_matches('/');
    let Some((owner, repo)) = trimmed.split_once('/') else {
        return String::new();
    };
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return String::new();
    }
    let valid_part = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && s != "."
            && s != ".."
    };
    if valid_part(owner) && valid_part(repo) {
        format!("{owner}/{repo}")
    } else {
        String::new()
    }
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts
        .next()
        .map(|p| p.parse::<u64>())
        .transpose()
        .ok()?
        .unwrap_or(0);
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn parse_sha256sums(content: &str, target_file: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && (name.eq_ignore_ascii_case(target_file)
                || name
                    .rsplit(['/', '\\'])
                    .next()
                    .is_some_and(|base| base.eq_ignore_ascii_case(target_file)))
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works_with_v_prefix_and_build_meta() {
        assert!(is_newer_version("0.3.0", "v0.3.1"));
        assert!(is_newer_version("0.3.0", "0.4.0+tinyasr.5ee3fa3"));
        assert!(is_newer_version("0.3.9", "v0.3.10"));
        assert!(!is_newer_version("0.3.0", "v0.3.0"));
        assert!(!is_newer_version("0.3.2", "v0.3.1"));
        assert!(!is_newer_version("0.3.0", "invalid"));
    }

    #[test]
    fn parses_sha256sums_lines() {
        let sums = "\
# comment
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  Dictor-macos-arm64.dmg
ABCDEF0123456789abcdef0123456789ABCDEF0123456789abcdef0123456789 *dictor.exe
";
        assert_eq!(
            parse_sha256sums(sums, "dictor.exe").as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
        assert_eq!(parse_sha256sums(sums, "missing.exe"), None);
    }

    #[test]
    fn sanitizes_github_repo_slugs() {
        assert_eq!(
            sanitize_repo_slug("https://github.com/lemitz/dictor-tinyasr.git"),
            "lemitz/dictor-tinyasr"
        );
        assert_eq!(sanitize_repo_slug(" lemitz/dictor "), "lemitz/dictor");
        assert_eq!(sanitize_repo_slug("bad/repo/extra"), "");
        assert_eq!(sanitize_repo_slug("../evil"), "");
        assert_eq!(sanitize_repo_slug(""), "");
    }

    #[test]
    fn cooldown_waits_24_hours() {
        let st = UpdaterState {
            last_check_unix_s: 1_000,
            ..Default::default()
        };
        assert!(!st.should_auto_check(1_000 + 3_600));
        assert!(st.should_auto_check(1_000 + AUTO_CHECK_INTERVAL_S));
    }
}
