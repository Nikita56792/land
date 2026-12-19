use crate::acnh_builder::wup_pack;
use crate::catalog::MirrorConfig;
use crate::mirrors::{
    build_release_url, default_mirrors, demote_mirror, resolve_mirror_order_cancellable,
    LAUNCHER_USER_AGENT,
};
use flate2::read::GzDecoder;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_KIT_MANIFEST_FILE: &str = "acnh-builder-kit-manifest.json";
pub const KIT_INFO_FILE: &str = "kit_info.json";
pub const RUNTIME_MANIFEST_FILE: &str = "runtime_manifest.json";
const ACTIVE_RUNTIME_POINTER_FILE: &str = "current.json";

const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HTTP_MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
const HTTP_READ_TIMEOUT: Duration = Duration::from_secs(12);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(120);
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(50);
const SPEED_WINDOW: Duration = Duration::from_millis(2500);
const DOWNLOAD_RETRIES_PER_MIRROR: usize = 2;

const WINDOWS_FALLBACK_WORKSPACE: &str = r"C:\ParhelioBuild\acnh-builder";
const WINDOWS_MAX_WORKSPACE_PATH_LEN: usize = 64;
const PYTHON_PREFLIGHT_TIMEOUT: Duration = Duration::from_secs(10);
const PYTHON_PREFLIGHT_SNIPPET: &str =
    "import sys, unicorn, lz4.block, zstandard, etcpak, numpy, PIL.Image; assert sys.version_info >= (3, 10), f'Python {sys.version_info[:2]} < 3.10'";

#[cfg(target_os = "windows")]
const REQUIRED_KIT_NATIVE_TOOLS: [&str; 4] = [
    "bin/maxwell_cli.exe",
    "bin/texdecode_cli.exe",
    "bin/bars_ima_baker.exe",
    "bin/glslcompiler.exe",
];

#[cfg(not(target_os = "windows"))]
const REQUIRED_KIT_NATIVE_TOOLS: [&str; 4] = [
    "bin/maxwell_cli",
    "bin/texdecode_cli",
    "bin/bars_ima_baker",
    "bin/glslcompiler",
];

#[cfg(target_os = "windows")]
const REQUIRED_KIT_FFMPEG_TOOLS: [&str; 2] = ["bin/ffmpeg.exe", "bin/ffprobe.exe"];

#[cfg(not(target_os = "windows"))]
const REQUIRED_KIT_FFMPEG_TOOLS: [&str; 2] = ["bin/ffmpeg", "bin/ffprobe"];

fn default_schema_version() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KitIncludes {
    #[serde(default)]
    pub python: bool,
    #[serde(default)]
    pub devkitpro: bool,
    #[serde(default)]
    pub ffmpeg: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KitArtifact {
    #[serde(alias = "fileName", alias = "filename", alias = "file")]
    pub file_name: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default, alias = "sizeBytes", alias = "size")]
    pub size_bytes: u64,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default = "default_true")]
    pub available: bool,
    #[serde(default)]
    pub includes: KitIncludes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KitManifest {
    #[serde(default = "default_schema_version", alias = "schemaVersion")]
    pub schema_version: u32,
    #[serde(alias = "kitVersion")]
    pub kit_version: String,
    #[serde(alias = "runtimeVersion")]
    pub runtime_version: String,
    #[serde(alias = "runtimePack", alias = "runtime")]
    pub runtime_pack: KitArtifact,
    #[serde(default, alias = "platforms")]
    pub kits: HashMap<String, KitArtifact>,
    #[serde(default, alias = "updatedAt", alias = "createdAt", alias = "created_at")]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedKit {
    pub kit_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub python_bin: PathBuf,
    pub pipeline_script: PathBuf,
    pub kit_version: String,
    pub runtime_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "RawCachedKitInfo")]
pub(crate) struct CachedKitInfo {
    pub kit_version: String,
    #[allow(dead_code)]
    pub platform: String,
    pub sha256: String,
    #[allow(dead_code)]
    pub file_name: String,
    pub pipeline_script: Option<String>,
    pub includes: KitIncludes,
}

#[derive(Deserialize)]
struct RawCachedKitInfo {
    #[serde(default)]
    kit_version: Option<String>,
    #[serde(default, rename = "kitVersion")]
    kit_version_camel: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    platform: String,
    #[serde(default, alias = "archiveSha256", alias = "archive_sha256")]
    sha256: String,
    #[serde(default, alias = "fileName")]
    file_name: String,
    #[serde(default, alias = "pipelineScript")]
    pipeline_script: Option<String>,
    #[serde(default)]
    includes: KitIncludes,
}

impl TryFrom<RawCachedKitInfo> for CachedKitInfo {
    type Error = String;

    fn try_from(raw: RawCachedKitInfo) -> Result<Self, Self::Error> {
        let kit_version = raw
            .kit_version
            .or(raw.kit_version_camel)
            .or(raw.version)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "missing kit_version / kitVersion".to_string())?;
        Ok(Self {
            kit_version,
            platform: raw.platform,
            sha256: raw.sha256,
            file_name: raw.file_name,
            pipeline_script: raw.pipeline_script,
            includes: raw.includes,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CachedRuntimeInfo {
    #[serde(alias = "runtimeVersion", alias = "version")]
    pub runtime_version: String,
    #[serde(default, alias = "archiveSha256", alias = "archive_sha256")]
    pub sha256: String,
    #[allow(dead_code)]
    #[serde(default, alias = "fileName")]
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveRuntimePointer {
    runtime_version: String,
    runtime_dir: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArchiveFormat {
    Zip,
    TarGz,
    TarZst,
    Tar,
}

struct TempPathGuard {
    path: PathBuf,
    is_dir: bool,
    armed: bool,
}

impl TempPathGuard {
    fn file(path: PathBuf) -> Self {
        Self {
            path,
            is_dir: false,
            armed: true,
        }
    }

    fn dir(path: PathBuf) -> Self {
        Self {
            path,
            is_dir: true,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempPathGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        wup_pack::clear_readonly_tree(&self.path);
        if self.is_dir {
            let _ = wup_pack::retry_transient_io(None, || {
                wup_pack::clear_readonly_tree(&self.path);
                fs::remove_dir_all(&self.path)
            });
        } else {
            let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&self.path));
        }
    }
}

/// Returns the canonical platform key used in `acnh-builder-kit-manifest.json`.
pub fn current_platform_key() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "macos-arm64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "macos-x64"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x64"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x64"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-arm64"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "windows-arm64"
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
    )))]
    {
        "unsupported"
    }
}

/// Checks whether a filesystem path is pure printable ASCII without commas or control bytes,
/// preventing GCC/Python/devkitPPC (`ld -Wl,-T,...`) path encoding and argument splitting failures.
pub fn is_ascii_safe_path(path: &Path) -> bool {
    let Some(s) = path.to_str() else {
        return false;
    };
    !s.is_empty()
        && s.is_ascii()
        && !s.contains(',')
        && !s.bytes().any(|b| b.is_ascii_control())
}

#[cfg(unix)]
fn current_unix_uid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: POSIX `geteuid()` is thread-safe and has no preconditions.
    unsafe { geteuid() }
}

fn unix_fallback_workspace_for_uid(uid: u32) -> PathBuf {
    PathBuf::from(format!("/var/tmp/parhelio-acnh-builder-{uid}"))
}

fn windows_fallback_workspace(
    public_env: Option<&str>,
    system_drive_env: Option<&str>,
) -> PathBuf {
    if let Some(public) = public_env.map(str::trim).filter(|s| !s.is_empty()) {
        let base = public.trim_end_matches(['\\', '/']);
        let candidate = PathBuf::from(format!(r"{base}\ParhelioBuild\acnh-builder"));
        if is_ascii_safe_path(&candidate)
            && candidate
                .to_str()
                .is_some_and(|s| s.len() <= WINDOWS_MAX_WORKSPACE_PATH_LEN)
        {
            return candidate;
        }
    }
    if let Some(drive) = system_drive_env.map(str::trim).filter(|s| !s.is_empty()) {
        let base = drive.trim_end_matches(['\\', '/']);
        let candidate = PathBuf::from(format!(r"{base}\ParhelioBuild\acnh-builder"));
        if is_ascii_safe_path(&candidate)
            && candidate
                .to_str()
                .is_some_and(|s| s.len() <= WINDOWS_MAX_WORKSPACE_PATH_LEN)
        {
            return candidate;
        }
    }
    PathBuf::from(WINDOWS_FALLBACK_WORKSPACE)
}

pub(crate) fn select_ascii_workspace_root_with_env(
    candidate: Option<PathBuf>,
    is_windows: bool,
    public_env: Option<&str>,
    system_drive_env: Option<&str>,
    unix_uid: u32,
) -> PathBuf {
    if let Some(path) = candidate {
        let len_ok = !is_windows
            || path
                .to_str()
                .is_some_and(|s| s.len() <= WINDOWS_MAX_WORKSPACE_PATH_LEN);
        if is_ascii_safe_path(&path) && len_ok {
            return path;
        }
    }
    if is_windows {
        windows_fallback_workspace(public_env, system_drive_env)
    } else {
        unix_fallback_workspace_for_uid(unix_uid)
    }
}

pub(crate) fn select_ascii_workspace_root(candidate: Option<PathBuf>, is_windows: bool) -> PathBuf {
    let public = if is_windows {
        std::env::var("PUBLIC").ok()
    } else {
        None
    };
    let sys_drive = if is_windows {
        std::env::var("SystemDrive").ok()
    } else {
        None
    };
    #[cfg(unix)]
    let uid = current_unix_uid();
    #[cfg(not(unix))]
    let uid = 0u32;

    select_ascii_workspace_root_with_env(
        candidate,
        is_windows,
        public.as_deref(),
        sys_drive.as_deref(),
        uid,
    )
}

/// Creates the workspace directory safely, enforcing `0700` permissions and owner checks
/// on Unix fallback paths under `/var/tmp/parhelio-acnh-builder-<uid>`.
pub(crate) fn ensure_workspace_dir(workspace_root: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

        if let Ok(meta) = fs::symlink_metadata(workspace_root) {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Отказ использования символической ссылки в качестве рабочей папки: {}",
                    workspace_root.display()
                ));
            }
            if !meta.is_dir() {
                return Err(format!(
                    "Рабочий путь существует, но не является каталогом: {}",
                    workspace_root.display()
                ));
            }
        } else {
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true).mode(0o700);
            builder.create(workspace_root).map_err(|e| {
                format!(
                    "Не удалось создать рабочую папку '{}': {e}",
                    workspace_root.display()
                )
            })?;
        }

        if workspace_root
            .to_str()
            .is_some_and(|s| s.starts_with("/var/tmp/parhelio-acnh-builder-"))
        {
            let meta = fs::symlink_metadata(workspace_root).map_err(|e| {
                format!(
                    "Не удалось проверить права рабочей папки '{}': {e}",
                    workspace_root.display()
                )
            })?;
            let my_uid = current_unix_uid();
            if meta.uid() != my_uid {
                return Err(format!(
                    "Рабочая папка '{}' принадлежит другому пользователю (uid={}, ожидается {my_uid})",
                    workspace_root.display(),
                    meta.uid()
                ));
            }
            fs::set_permissions(workspace_root, fs::Permissions::from_mode(0o700)).map_err(|e| {
                format!(
                    "Не удалось установить права 0700 для рабочей папки '{}': {e}",
                    workspace_root.display()
                )
            })?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(workspace_root).map_err(|e| {
            format!(
                "Не удалось создать рабочую папку '{}': {e}",
                workspace_root.display()
            )
        })
    }
}

/// Returns an ASCII-safe persistent workspace directory for the ACNH clean-room builder.
/// - Unix: `~/.parhelio/acnh-builder` (or `/var/tmp/parhelio-acnh-builder-<uid>` if `$HOME` is non-ASCII or contains `,`)
/// - Windows: `%LOCALAPPDATA%\Parhelio\acnh-builder` if pure ASCII without `,` and <= 64 chars,
///   else `%PUBLIC%\ParhelioBuild\acnh-builder` or `%SystemDrive%\ParhelioBuild\acnh-builder`
pub fn default_workspace_root() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let candidate = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
            .map(|d| d.join("Parhelio").join("acnh-builder"));
        select_ascii_workspace_root(candidate, true)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let candidate = dirs::home_dir().map(|h| h.join(".parhelio").join("acnh-builder"));
        select_ascii_workspace_root(candidate, false)
    }
}

fn build_http_client(read_timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .no_gzip()
        .connect_timeout(HTTP_CONNECT_TIMEOUT)
        .read_timeout(read_timeout)
        .tcp_keepalive(Duration::from_secs(30))
        .user_agent(LAUNCHER_USER_AGENT)
        .build()
        .map_err(|e| format!("Не удалось инициализировать HTTP-клиент: {e}"))
}

async fn wait_cancelled(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(CANCEL_POLL_INTERVAL).await;
    }
}

async fn sleep_cancellable(duration: Duration, cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }
    tokio::select! {
        biased;
        _ = wait_cancelled(cancel) => Err("Сборка отменена пользователем (cancelled)".to_string()),
        _ = tokio::time::sleep(duration) => Ok(()),
    }
}

fn should_demote_status(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::NOT_FOUND
        || status == reqwest::StatusCode::GONE
        || status.is_server_error()
}

fn is_timeout_error(err: &reqwest::Error) -> bool {
    if err.is_timeout() {
        return true;
    }
    let mut source = std::error::Error::source(err);
    while let Some(s) = source {
        if let Some(io_err) = s.downcast_ref::<io::Error>() {
            if io_err.kind() == io::ErrorKind::TimedOut {
                return true;
            }
        }
        source = s.source();
    }
    false
}

async fn ordered_mirrors(cancel: &AtomicBool) -> Vec<MirrorConfig> {
    let mirrors = resolve_mirror_order_cancellable(cancel).await;
    if mirrors.is_empty() {
        default_mirrors()
    } else {
        mirrors
    }
}

fn is_stale_staging_or_old_entry(name: &str) -> bool {
    name.starts_with(".staging-") || (name.starts_with('.') && name.contains(".old-"))
}

fn sweep_stale_dirs_in(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !is_stale_staging_or_old_entry(&name_str) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&path));
        } else if meta.is_dir() {
            wup_pack::clear_readonly_tree(&path);
            let _ = wup_pack::retry_transient_io(None, || {
                wup_pack::clear_readonly_tree(&path);
                fs::remove_dir_all(&path)
            });
        } else {
            wup_pack::clear_readonly_tree(&path);
            let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&path));
        }
    }
}

/// Best-effort cleanup of stale `.kit.old-*`, `.staging-*`, `runtime/.staging-*`,
/// and `runtime/.*.old-*` directories left behind by earlier AV-locked or interrupted runs.
pub(crate) fn sweep_stale_workspace_staging_dirs(workspace_root: &Path) {
    sweep_stale_dirs_in(workspace_root);
    let runtime_root = workspace_root.join("runtime");
    if runtime_root.is_dir() {
        sweep_stale_dirs_in(&runtime_root);
    }
}

/// Probes Parhelio mirrors via `resolve_mirror_order()` and fetches
/// `<mirror>/releases/<manifest_file>` over HTTPS.
pub async fn fetch_kit_manifest(manifest_file: &str) -> Result<(KitManifest, String), String> {
    let never_cancel = AtomicBool::new(false);
    fetch_kit_manifest_cancellable(manifest_file, &never_cancel).await
}

/// Cancellable variant of `fetch_kit_manifest()` that polls `cancel` promptly during
/// mirror probing, HTTP connect/headers, and body streaming, and demotes failing mirrors.
pub async fn fetch_kit_manifest_cancellable(
    manifest_file: &str,
    cancel: &AtomicBool,
) -> Result<(KitManifest, String), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    let clean_manifest = manifest_file.trim();
    if clean_manifest.is_empty() || clean_manifest.contains("..") || clean_manifest.contains('\\') {
        return Err(format!("Некорректное имя файла манифеста: {manifest_file}"));
    }

    let mirrors = ordered_mirrors(cancel).await;
    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }
    if mirrors.is_empty() {
        return Err("Список зеркал Parhelio пуст — невозможно загрузить манифест комплекта.".into());
    }

    let client = build_http_client(HTTP_READ_TIMEOUT)?;
    let mut last_error = String::from("Нет доступных зеркал");
    let cache_bust_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string();

    for mirror in &mirrors {
        if cancel.load(Ordering::Relaxed) {
            return Err("Сборка отменена пользователем (cancelled)".to_string());
        }

        let url = build_release_url(&mirror.base_url, clean_manifest);
        let send_fut = client
            .get(&url)
            .query(&[("_", &cache_bust_ms)])
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .timeout(HTTP_MANIFEST_TIMEOUT)
            .send();
        let send_res = tokio::select! {
            biased;
            _ = wait_cancelled(cancel) => {
                return Err("Сборка отменена пользователем (cancelled)".to_string());
            }
            res = send_fut => res,
        };
        let resp = match send_res {
            Ok(r) => r,
            Err(e) => {
                if is_timeout_error(&e) {
                    demote_mirror(&mirror.id).await;
                }
                last_error = format!("{} ({url}): {e}", mirror.id);
                continue;
            }
        };

        if !resp.status().is_success() {
            if should_demote_status(resp.status()) {
                demote_mirror(&mirror.id).await;
            }
            last_error = format!("{} ({url}): HTTP {}", mirror.id, resp.status());
            continue;
        }

        if resp
            .content_length()
            .is_some_and(|len| len > MAX_MANIFEST_BYTES as u64)
        {
            last_error = format!("{} ({url}): манифест превышает 512 KiB", mirror.id);
            continue;
        }

        let mut body = Vec::new();
        let mut stream = resp.bytes_stream();
        let mut read_failed = false;
        loop {
            let next_chunk = tokio::select! {
                biased;
                _ = wait_cancelled(cancel) => {
                    return Err("Сборка отменена пользователем (cancelled)".to_string());
                }
                item = stream.next() => item,
            };
            let Some(chunk_res) = next_chunk else {
                break;
            };
            match chunk_res {
                Ok(chunk) => {
                    if body.len().saturating_add(chunk.len()) > MAX_MANIFEST_BYTES {
                        last_error = format!("{} ({url}): манифест превышает 512 KiB", mirror.id);
                        read_failed = true;
                        break;
                    }
                    body.extend_from_slice(&chunk);
                }
                Err(e) => {
                    if is_timeout_error(&e) {
                        demote_mirror(&mirror.id).await;
                    }
                    last_error = format!("{} ({url}): ошибка чтения ответа: {e}", mirror.id);
                    read_failed = true;
                    break;
                }
            }
        }
        if read_failed {
            continue;
        }

        match serde_json::from_slice::<KitManifest>(&body) {
            Ok(manifest) => {
                if manifest.kit_version.trim().is_empty()
                    || manifest.runtime_version.trim().is_empty()
                {
                    last_error = format!(
                        "{} ({url}): в манифесте отсутствуют kit_version/runtime_version",
                        mirror.id
                    );
                    continue;
                }
                return Ok((manifest, mirror.base_url.clone()));
            }
            Err(e) => {
                last_error = format!("{} ({url}): некорректный JSON манифеста: {e}", mirror.id);
            }
        }
    }

    Err(format!(
        "Не удалось загрузить манифест компонентов сборки '{clean_manifest}' с зеркал Parhelio (возможно, нет подключения к интернету): {last_error}"
    ))
}

/// Ensures the clean-room build kit and lightweight Wii U runtime pack are ready on disk.
///
/// Resolution priority:
/// 1. Explicit `local_kit_dir` override (dev/testing/offline bundle).
/// 2. Sibling `<exe_dir>/acnh-kit/` (or macOS bundle `Resources/acnh-kit/`).
/// 3. Remote Parhelio manifest (`acnh-builder-kit-manifest.json`), caching kit and runtime
///    independently so runtime-only updates download only ~4 MB (with offline cache fallback).
pub async fn ensure_clean_room_kit<F>(
    workspace_root: &Path,
    local_kit_dir: Option<&Path>,
    manifest_file: Option<&str>,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<ResolvedKit, String>
where
    F: FnMut(u64, u64, u64, &str),
{
    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    // 1. Explicit local kit override
    if let Some(dir) = local_kit_dir {
        if !dir.as_os_str().is_empty() {
            on_progress(0, 0, 0, "Проверка локальных компонентов сборки...");
            let resolved = resolve_local_kit_dir(dir, Some(workspace_root))?;
            verify_python_runtime_async(&resolved.python_bin).await?;
            return Ok(resolved);
        }
    }

    // 2. Sibling pre-packaged offline bundle `<exe_dir>/acnh-kit/`
    if let Some(bundled) = bundled_kit_dir() {
        if let Ok(resolved) = resolve_local_kit_dir(&bundled, Some(workspace_root)) {
            if verify_python_runtime_async(&resolved.python_bin).await.is_ok() {
                on_progress(
                    1,
                    1,
                    0,
                    "Используются локальные компоненты сборки.",
                );
                return Ok(resolved);
            }
        }
    }

    ensure_workspace_dir(workspace_root)?;

    // Best-effort cleanup of stale .kit.old-* / .staging-* / runtime/.staging-* / runtime/.*.old-*
    // directories left behind by earlier Windows AV-locked or interrupted runs.
    let ws_for_sweep = workspace_root.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        sweep_stale_workspace_staging_dirs(&ws_for_sweep);
    })
    .await;

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    let manifest_name = manifest_file
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_KIT_MANIFEST_FILE);

    on_progress(0, 0, 0, "Получение манифеста компонентов сборки...");

    let (manifest, _mirror_used) =
        match fetch_kit_manifest_cancellable(manifest_name, &cancel).await {
            Ok(res) => res,
            Err(net_err) => {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Сборка отменена пользователем (cancelled)".to_string());
                }
                // Graceful offline fallback if both kit & runtime are already cached locally
                // and pass native tool, ffmpeg (when included), and Python preflight checks.
                let ws_clone = workspace_root.to_path_buf();
                let cached_res = tokio::task::spawn_blocking(move || {
                    let cached = resolve_cached_workspace_kit(&ws_clone)?;
                    verify_python_runtime(&cached.python_bin)?;
                    Ok::<_, String>(cached)
                })
                .await
                .ok()
                .and_then(Result::ok);
                if let Some(cached) = cached_res {
                    on_progress(
                        1,
                        1,
                        0,
                        "Офлайн-режим: используются кэшированные компоненты сборки.",
                    );
                    return Ok(cached);
                }
                return Err(net_err);
            }
        };

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    let platform_key = current_platform_key();
    let kit_artifact = select_platform_kit_artifact(&manifest, platform_key)?;
    if !manifest.runtime_pack.available {
        return Err("Пакет Wii U Runtime помечен как недоступный в манифесте.".to_string());
    }
    normalize_required_sha256(
        &manifest.runtime_pack.sha256,
        &manifest.runtime_pack.file_name,
    )?;

    let mirrors = ordered_mirrors(&cancel).await;
    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }
    let kit_dir = workspace_root.join("kit");
    let runtime_root = workspace_root.join("runtime");
    let safe_rt_ver = sanitize_version_component(&manifest.runtime_version)?;
    let runtime_dir = runtime_root.join(&safe_rt_ver);
    let downloads_dir = workspace_root.join("downloads");
    fs::create_dir_all(&downloads_dir)
        .map_err(|e| format!("Не удалось создать папку загрузок: {e}"))?;

    // Determine what needs to be downloaded. If a cached workspace kit fails the real
    // Python preflight probe (or is missing native tools / ffmpeg / bundled python), invalidate
    // the cache and re-download fresh from CDN.
    let mut kit_cached = is_kit_cache_valid(&kit_dir, &manifest.kit_version, kit_artifact);
    if kit_cached {
        let kit_dir_probe = kit_dir.clone();
        let probe_ok = tokio::task::spawn_blocking(move || {
            locate_python_bin(&kit_dir_probe)
                .and_then(|py| verify_python_runtime(&py))
                .is_ok()
        })
        .await
        .unwrap_or(false);
        if !probe_ok {
            kit_cached = false;
        }
    }
    let runtime_cached =
        is_runtime_cache_valid(&runtime_dir, &manifest.runtime_version, &manifest.runtime_pack);

    if !kit_cached {
        let kit_ver_for_meta = manifest.kit_version.clone();
        let platform_for_meta = platform_key.to_string();
        let art_for_meta = kit_artifact.clone();
        ensure_artifact_installed(
            workspace_root,
            &downloads_dir,
            &kit_dir,
            &mirrors,
            kit_artifact,
            "kit",
            &format!("компонентов сборки v{}", manifest.kit_version),
            Arc::clone(&cancel),
            &mut on_progress,
            move |staging_dir| {
                write_kit_metadata(
                    staging_dir,
                    &kit_ver_for_meta,
                    &platform_for_meta,
                    &art_for_meta,
                )
            },
        )
        .await?;
    } else {
        on_progress(
            1,
            1,
            0,
            &format!(
                "Компоненты сборки v{} уже в кэше.",
                manifest.kit_version
            ),
        );
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    if !runtime_cached {
        fs::create_dir_all(&runtime_root)
            .map_err(|e| format!("Не удалось создать папку runtime: {e}"))?;

        // Re-read mirror order in case a mirror was demoted while downloading the kit.
        let runtime_mirrors = ordered_mirrors(&cancel).await;
        if cancel.load(Ordering::Relaxed) {
            return Err("Сборка отменена пользователем (cancelled)".to_string());
        }

        let runtime_label = format_runtime_ui_label(&manifest.runtime_version);
        let rt_ver_for_meta = manifest.runtime_version.clone();
        let rt_art_for_meta = manifest.runtime_pack.clone();
        ensure_artifact_installed(
            &runtime_root,
            &downloads_dir,
            &runtime_dir,
            &runtime_mirrors,
            &manifest.runtime_pack,
            "runtime",
            &runtime_label,
            Arc::clone(&cancel),
            &mut on_progress,
            move |staging_dir| {
                write_runtime_metadata(staging_dir, &rt_ver_for_meta, &rt_art_for_meta)
            },
        )
        .await?;
    } else {
        on_progress(
            1,
            1,
            0,
            &format!(
                "{} уже в кэше.",
                format_runtime_ui_label(&manifest.runtime_version)
            ),
        );
    }

    // Record active runtime pointer so cache inspection and offline fallback find it immediately
    let _ = write_active_runtime_pointer(&runtime_root, &manifest.runtime_version, &runtime_dir);

    let pipeline_script = locate_pipeline_script(&kit_dir)?;
    verify_kit_native_tools(&kit_dir)?;
    let installed_kit_info = read_cached_kit_info(&kit_dir);
    if kit_artifact.includes.ffmpeg
        || installed_kit_info.as_ref().is_some_and(|i| i.includes.ffmpeg)
    {
        verify_kit_ffmpeg_tools(&kit_dir)?;
    }
    if kit_artifact.includes.python && locate_bundled_python_bin(&kit_dir).is_none() {
        return Err(format!(
            "Комплект v{} должен содержать встроенный Python, но бинарный файл Python не найден в '{}'. Очистите кэш и повторите сборку (проверьте карантин антивируса).",
            manifest.kit_version,
            kit_dir.display()
        ));
    }
    let python_bin = locate_python_bin(&kit_dir)?;

    // Run real Python preflight probe BEFORE Step 2 Switch extraction so broken/incomplete
    // environments fail in <1s with an actionable message instead of wasting minutes.
    verify_python_runtime_async(&python_bin).await?;

    Ok(ResolvedKit {
        kit_dir,
        runtime_dir,
        python_bin,
        pipeline_script,
        kit_version: manifest.kit_version,
        runtime_version: manifest.runtime_version,
    })
}

#[allow(clippy::too_many_arguments)]
async fn ensure_artifact_installed<F, M>(
    staging_parent: &Path,
    downloads_dir: &Path,
    final_dir: &Path,
    mirrors: &[MirrorConfig],
    artifact: &KitArtifact,
    kind: &str,
    label: &str,
    cancel: Arc<AtomicBool>,
    on_progress: &mut F,
    write_metadata_into_staging: M,
) -> Result<(), String>
where
    F: FnMut(u64, u64, u64, &str),
    M: FnOnce(&Path) -> Result<(), String>,
{
    let expected_sha = normalize_required_sha256(&artifact.sha256, &artifact.file_name)?;
    let unique = unique_suffix();
    let archive_name = Path::new(&artifact.file_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("archive.bin");
    let temp_archive = downloads_dir.join(format!("{kind}-{unique}-{archive_name}.part"));
    let _archive_guard = TempPathGuard::file(temp_archive.clone());

    download_artifact_verified(
        mirrors,
        artifact,
        &expected_sha,
        &temp_archive,
        label,
        &cancel,
        on_progress,
    )
    .await?;

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    on_progress(
        artifact.size_bytes,
        artifact.size_bytes,
        0,
        &format!("Распаковка {label}..."),
    );

    let staging_dir = staging_parent.join(format!(".staging-{kind}-{unique}"));
    let mut staging_guard = TempPathGuard::dir(staging_dir.clone());
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Не удалось создать временный каталог распаковки: {e}"))?;

    let archive_for_extract = temp_archive.clone();
    let staging_for_extract = staging_dir.clone();
    let format_hint = artifact.format.clone();
    let file_name_hint = artifact.file_name.clone();
    let cancel_for_extract = Arc::clone(&cancel);

    tokio::task::spawn_blocking(move || {
        extract_archive_safe(
            &archive_for_extract,
            &staging_for_extract,
            format_hint.as_deref(),
            Some(&file_name_hint),
            &cancel_for_extract,
        )?;
        unwrap_single_wrapper_dir(&staging_for_extract)?;
        clear_macos_quarantine(&staging_for_extract);
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| format!("Внутренняя ошибка потока распаковки {label}: {e}"))??;

    // Write kit_info.json / runtime_manifest.json into staging_dir BEFORE atomic_replace_dir
    // so the installed directory is never observable without valid metadata.
    write_metadata_into_staging(&staging_dir)?;
    atomic_replace_dir(&staging_dir, final_dir)?;
    staging_guard.disarm();
    Ok(())
}

fn select_platform_kit_artifact<'a>(
    manifest: &'a KitManifest,
    platform_key: &str,
) -> Result<&'a KitArtifact, String> {
    let mut available_platforms: Vec<&str> = manifest
        .kits
        .iter()
        .filter(|(_, art)| art.available)
        .map(|(k, _)| k.as_str())
        .collect();
    available_platforms.sort_unstable();
    let avail_str = if available_platforms.is_empty() {
        "нет".to_string()
    } else {
        available_platforms.join(", ")
    };

    let artifact = manifest.kits.get(platform_key).ok_or_else(|| {
        format!(
            "Платформа '{platform_key}' отсутствует в манифесте комплекта (доступны: {avail_str})"
        )
    })?;

    if !artifact.available {
        return Err(format!(
            "Компоненты сборки для платформы '{platform_key}' пока недоступны (доступны: {avail_str})"
        ));
    }

    normalize_required_sha256(&artifact.sha256, &artifact.file_name)?;
    Ok(artifact)
}

fn normalize_required_sha256(raw: &str, file_name: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "В манифесте указан некорректный SHA-256 для '{file_name}' (ожидается 64 hex-символа)"
        ));
    }
    Ok(trimmed)
}

fn build_artifact_candidate_urls(
    mirrors: &[MirrorConfig],
    artifact: &KitArtifact,
) -> Result<Vec<(String, String)>, String> {
    let mut candidate_urls: Vec<(String, String)> = Vec::new();
    let mut seen_urls: std::collections::HashSet<String> = std::collections::HashSet::new();

    // 1. Probed mirrors FIRST (fastest reachable regional mirror wins)
    let file_trimmed = artifact.file_name.trim();
    if !file_trimmed.is_empty() {
        if file_trimmed.contains("..") || file_trimmed.contains('\\') || file_trimmed.contains('\0')
        {
            return Err(format!(
                "Небезопасное имя файла артефакта в манифесте: {}",
                artifact.file_name
            ));
        }
        for mirror in mirrors {
            let url = build_release_url(&mirror.base_url, file_trimmed);
            if seen_urls.insert(url.clone()) {
                candidate_urls.push((mirror.id.clone(), url));
            }
        }
    }

    // 2. Explicit artifact.url LAST as deduplicated fallback
    if let Some(explicit_url) = artifact
        .url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        if explicit_url.starts_with("https://") && seen_urls.insert(explicit_url.to_string()) {
            candidate_urls.push(("direct".to_string(), explicit_url.to_string()));
        }
    }

    Ok(candidate_urls)
}

fn artifact_request_url(base_url: &str, expected_sha256: &str) -> String {
    if expected_sha256.is_empty()
        || base_url.contains("?sha=")
        || base_url.contains("&sha=")
    {
        return base_url.to_string();
    }
    let sep = if base_url.contains('?') { '&' } else { '?' };
    format!("{base_url}{sep}sha={expected_sha256}")
}

#[allow(clippy::too_many_arguments)]
async fn download_artifact_verified<F>(
    mirrors: &[MirrorConfig],
    artifact: &KitArtifact,
    expected_sha256: &str,
    dest_file: &Path,
    label: &str,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<u64, String>
where
    F: FnMut(u64, u64, u64, &str),
{
    let candidate_urls = build_artifact_candidate_urls(mirrors, artifact)?;

    if candidate_urls.is_empty() {
        return Err(format!("Нет URL или зеркал для загрузки {label}"));
    }

    let client = build_http_client(HTTP_READ_TIMEOUT)?;
    let mut last_error = String::from("Не удалось скачать файл");

    for (mirror_id, url) in &candidate_urls {
        let req_url = artifact_request_url(url, expected_sha256);
        for attempt in 0..DOWNLOAD_RETRIES_PER_MIRROR {
            if cancel.load(Ordering::Relaxed) {
                return Err("Сборка отменена пользователем (cancelled)".to_string());
            }

            let detail_connect = format!("Загрузка {label} ({mirror_id})...");
            on_progress(0, artifact.size_bytes, 0, &detail_connect);

            let send_fut = client
                .get(&req_url)
                .header(reqwest::header::CACHE_CONTROL, "no-cache")
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .send();
            let send_res = tokio::select! {
                biased;
                _ = wait_cancelled(cancel) => {
                    return Err("Сборка отменена пользователем (cancelled)".to_string());
                }
                res = send_fut => res,
            };

            let resp = match send_res {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    let status = r.status();
                    last_error = format!("{mirror_id}: HTTP {status}");
                    if should_demote_status(status) && mirror_id != "direct" {
                        demote_mirror(mirror_id).await;
                    }
                    if status == reqwest::StatusCode::NOT_FOUND
                        || status == reqwest::StatusCode::GONE
                    {
                        break; // Do not retry HTTP 404/410; try next mirror immediately
                    }
                    sleep_cancellable(Duration::from_millis(300 * (attempt as u64 + 1)), cancel)
                        .await?;
                    continue;
                }
                Err(e) => {
                    if is_timeout_error(&e) && mirror_id != "direct" {
                        demote_mirror(mirror_id).await;
                    }
                    last_error = format!("{mirror_id}: ошибка сети: {e}");
                    sleep_cancellable(Duration::from_millis(300 * (attempt as u64 + 1)), cancel)
                        .await?;
                    continue;
                }
            };

            let total_bytes = resp
                .content_length()
                .filter(|&len| len > 0)
                .unwrap_or(artifact.size_bytes);

            let mut file = wup_pack::retry_transient_io(Some(cancel), || File::create(dest_file))
                .map_err(|e| format!("Не удалось создать временный файл загрузки: {e}"))?;
            let mut hasher = Sha256::new();
            let mut downloaded: u64 = 0;
            let mut stream = resp.bytes_stream();
            let mut last_emit = Instant::now()
                .checked_sub(PROGRESS_INTERVAL)
                .unwrap_or_else(Instant::now);
            let mut samples: VecDeque<(Instant, u64)> = VecDeque::with_capacity(32);
            samples.push_back((Instant::now(), 0));
            let mut stream_err: Option<(String, bool)> = None;

            loop {
                let next_item = tokio::select! {
                    biased;
                    _ = wait_cancelled(cancel) => {
                        drop(file);
                        return Err("Сборка отменена пользователем (cancelled)".to_string());
                    }
                    item = stream.next() => item,
                };
                let Some(item) = next_item else {
                    break;
                };
                if cancel.load(Ordering::Relaxed) {
                    drop(file);
                    return Err("Сборка отменена пользователем (cancelled)".to_string());
                }
                match item {
                    Ok(chunk) => {
                        if chunk.is_empty() {
                            continue;
                        }
                        if let Err(e) = file.write_all(&chunk) {
                            drop(file);
                            return Err(format!("Ошибка записи загружаемого архива: {e}"));
                        }
                        hasher.update(&chunk);
                        downloaded += chunk.len() as u64;

                        let now = Instant::now();
                        if now.saturating_duration_since(last_emit) >= PROGRESS_INTERVAL {
                            samples.push_back((now, downloaded));
                            while samples.len() > 2 {
                                if let Some(&(ts, _)) = samples.front() {
                                    if now.saturating_duration_since(ts) > SPEED_WINDOW {
                                        samples.pop_front();
                                    } else {
                                        break;
                                    }
                                } else {
                                    break;
                                }
                            }
                            let speed_bps = if let Some(&(oldest_ts, oldest_bytes)) = samples.front()
                            {
                                let dt = now.saturating_duration_since(oldest_ts).as_secs_f64();
                                if dt >= 0.05 && downloaded >= oldest_bytes {
                                    ((downloaded - oldest_bytes) as f64 / dt) as u64
                                } else {
                                    0
                                }
                            } else {
                                0
                            };
                            let reported_done = if total_bytes > 0 {
                                let cap = ((total_bytes as u128 * 99) / 100) as u64;
                                downloaded.min(cap)
                            } else {
                                downloaded
                            };
                            on_progress(reported_done, total_bytes, speed_bps, &detail_connect);
                            last_emit = now;
                        }
                    }
                    Err(e) => {
                        let timed_out = is_timeout_error(&e);
                        stream_err = Some((format!("{mirror_id}: обрыв потока: {e}"), timed_out));
                        break;
                    }
                }
            }

            if let Some((err, timed_out)) = stream_err {
                drop(file);
                if timed_out && mirror_id != "direct" {
                    demote_mirror(mirror_id).await;
                }
                last_error = err;
                let _ = wup_pack::retry_transient_io(Some(cancel), || fs::remove_file(dest_file));
                sleep_cancellable(Duration::from_millis(300 * (attempt as u64 + 1)), cancel)
                    .await?;
                continue;
            }

            file.flush()
                .map_err(|e| format!("Ошибка сброса буфера файла: {e}"))?;
            file.sync_all()
                .map_err(|e| format!("Ошибка синхронизации файла: {e}"))?;
            drop(file);

            let actual_sha = hex::encode(hasher.finalize());
            if actual_sha != expected_sha256 {
                if mirror_id != "direct" {
                    demote_mirror(mirror_id).await;
                }
                last_error = format!(
                    "{mirror_id}: несовпадение SHA-256 для {label} (ожидалось {expected_sha256}, получено {actual_sha})"
                );
                let _ = wup_pack::retry_transient_io(None, || fs::remove_file(dest_file));
                break; // Try next mirror immediately on checksum mismatch
            }

            on_progress(downloaded, total_bytes.max(downloaded), 0, &detail_connect);
            return Ok(downloaded);
        }
    }

    Err(format!(
        "Не удалось загрузить и проверить {label}: {last_error}"
    ))
}

fn detect_archive_format(
    archive_path: &Path,
    format_hint: Option<&str>,
    file_name_hint: Option<&str>,
) -> Result<ArchiveFormat, String> {
    // 1. Magic byte sniffing (most reliable)
    let mut magic = [0u8; 4];
    let n = wup_pack::retry_transient_io(None, || File::open(archive_path))
        .and_then(|mut f| f.read(&mut magic))
        .map_err(|e| format!("Не удалось открыть архив '{}': {e}", archive_path.display()))?;

    if n >= 4 && (magic == [0x50, 0x4B, 0x03, 0x04] || magic == [0x50, 0x4B, 0x05, 0x06]) {
        return Ok(ArchiveFormat::Zip);
    }
    if n >= 4 && magic == [0x28, 0xB5, 0x2F, 0xFD] {
        return Ok(ArchiveFormat::TarZst);
    }
    if n >= 2 && magic[0] == 0x1F && magic[1] == 0x8B {
        return Ok(ArchiveFormat::TarGz);
    }

    // 2. Explicit format hint or filename extension fallback
    let hint = format_hint
        .or(file_name_hint)
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| {
            archive_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
        });

    if hint.ends_with(".zip") || hint == "zip" {
        Ok(ArchiveFormat::Zip)
    } else if hint.ends_with(".tar.zst") || hint.ends_with(".tzst") || hint == "tar.zst" {
        Ok(ArchiveFormat::TarZst)
    } else if hint.ends_with(".tar.gz") || hint.ends_with(".tgz") || hint == "tar.gz" {
        Ok(ArchiveFormat::TarGz)
    } else if hint.ends_with(".tar") || hint == "tar" {
        Ok(ArchiveFormat::Tar)
    } else {
        Err(format!(
            "Неизвестный формат архива '{}' (поддерживаются .tar.zst, .tar.gz, .zip)",
            archive_path.display()
        ))
    }
}

/// Sanitizes an archive entry path against Zip-Slip / Tar-Slip (`..`, absolute paths,
/// Windows drive prefixes, NUL bytes) and filters OS metadata junk without stripping
/// legitimate directory names like `install/`.
pub(crate) fn sanitize_archive_path(raw_name: &str) -> Result<Option<PathBuf>, String> {
    if raw_name.contains('\0') {
        return Err("Архив содержит недопустимый нулевой байт в имени файла".to_string());
    }

    let normalized = raw_name.replace('\\', "/");

    if normalized.starts_with('/') {
        return Err(format!(
            "Обнаружен абсолютный путь в архиве (Zip-Slip / Tar-Slip): {raw_name}"
        ));
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!(
            "Обнаружен путь с буквой диска в архиве (Zip-Slip / Tar-Slip): {raw_name}"
        ));
    }

    let mut segments: Vec<&str> = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(format!(
                "Обнаружен выход за пределы каталога в архиве (Zip-Slip / Tar-Slip): {raw_name}"
            ));
        }
        segments.push(seg);
    }

    if segments.is_empty() {
        return Ok(None);
    }

    // Filter macOS & Windows metadata junk
    if segments.iter().any(|s| s.eq_ignore_ascii_case("__MACOSX")) {
        return Ok(None);
    }
    if let Some(&file_name) = segments.last() {
        if file_name.eq_ignore_ascii_case(".DS_Store")
            || file_name.eq_ignore_ascii_case("Thumbs.db")
            || file_name.starts_with("._")
        {
            return Ok(None);
        }
    }

    let mut rel = PathBuf::new();
    for seg in segments {
        rel.push(seg);
    }

    for comp in rel.components() {
        match comp {
            Component::Normal(_) => {}
            _ => {
                return Err(format!(
                    "Небезопасный компонент пути в архиве (Zip-Slip / Tar-Slip): {raw_name}"
                ));
            }
        }
    }

    Ok(Some(rel))
}

/// Validates that a relative symlink target declared at `entry_rel_path` stays inside the archive root.
fn validate_relative_link_target(entry_rel_path: &Path, raw_target: &str) -> Result<PathBuf, String> {
    if raw_target.is_empty() || raw_target.contains('\0') {
        return Err(format!("Некорректная цель ссылки в архиве: {raw_target}"));
    }
    let normalized = raw_target.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(format!(
            "Обнаружена абсолютная символическая ссылка в архиве (Tar-Slip): {raw_target}"
        ));
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!(
            "Обнаружена ссылка с буквой диска в архиве (Tar-Slip): {raw_target}"
        ));
    }

    // Simulate resolving `raw_target` from `entry_rel_path.parent()` inside archive root.
    let mut stack: Vec<String> = entry_rel_path
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| match c {
                    Component::Normal(s) => Some(s.to_string_lossy().to_string()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if stack.pop().is_none() {
                return Err(format!(
                    "Символическая ссылка выходит за пределы каталога назначения (Tar-Slip): {} -> {}",
                    entry_rel_path.display(),
                    raw_target
                ));
            }
        } else {
            stack.push(seg.to_string());
        }
    }

    Ok(PathBuf::from(raw_target))
}

pub(crate) fn extract_archive_safe(
    archive_path: &Path,
    dest_dir: &Path,
    format_hint: Option<&str>,
    file_name_hint: Option<&str>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let format = detect_archive_format(archive_path, format_hint, file_name_hint)?;
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Не удалось создать каталог назначения: {e}"))?;

    match format {
        ArchiveFormat::Zip => extract_zip_safe(archive_path, dest_dir, cancel),
        ArchiveFormat::TarGz => {
            let file = wup_pack::retry_transient_io(Some(cancel), || File::open(archive_path))
                .map_err(|e| format!("Не удалось открыть tar.gz архив: {e}"))?;
            let decoder = GzDecoder::new(BufReader::new(file));
            extract_tar_reader_safe(decoder, dest_dir, cancel)
        }
        ArchiveFormat::TarZst => {
            let file = wup_pack::retry_transient_io(Some(cancel), || File::open(archive_path))
                .map_err(|e| format!("Не удалось открыть tar.zst архив: {e}"))?;
            let decoder = zstd::stream::read::Decoder::new(BufReader::new(file))
                .map_err(|e| format!("Не удалось инициализировать Zstd-декодер: {e}"))?;
            extract_tar_reader_safe(decoder, dest_dir, cancel)
        }
        ArchiveFormat::Tar => {
            let file = wup_pack::retry_transient_io(Some(cancel), || File::open(archive_path))
                .map_err(|e| format!("Не удалось открыть tar архив: {e}"))?;
            extract_tar_reader_safe(BufReader::new(file), dest_dir, cancel)
        }
    }
}

fn extract_tar_reader_safe<R: Read>(
    reader: R,
    dest_dir: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|e| format!("Ошибка чтения заголовков tar-архива: {e}"))?;

    for entry_res in entries {
        if cancel.load(Ordering::Relaxed) {
            return Err("Сборка отменена пользователем (cancelled)".to_string());
        }

        let mut entry =
            entry_res.map_err(|e| format!("Повреждённая запись в tar-архиве: {e}"))?;
        let raw_path = entry
            .path()
            .map_err(|e| format!("Некорректный путь записи в tar-архиве: {e}"))?
            .to_string_lossy()
            .into_owned();

        let Some(clean_rel) = sanitize_archive_path(&raw_path)? else {
            continue;
        };

        let out_path = dest_dir.join(&clean_rel);
        let entry_type = entry.header().entry_type();

        if entry_type.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| {
                format!("Не удалось создать каталог '{}': {e}", out_path.display())
            })?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Не удалось создать родительский каталог '{}': {e}", parent.display())
            })?;
        }

        if entry_type.is_file() {
            if out_path.exists() || out_path.is_symlink() {
                let _ = wup_pack::retry_transient_io(Some(cancel), || fs::remove_file(&out_path));
            }
            let mut out_file = wup_pack::retry_transient_io(Some(cancel), || File::create(&out_path))
                .map_err(|e| format!("Не удалось создать файл '{}': {e}", out_path.display()))?;
            io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Ошибка распаковки '{}': {e}", out_path.display()))?;
            drop(out_file);

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(mode) = entry.header().mode() {
                    let safe_mode = (mode & 0o777) | 0o600;
                    let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(safe_mode));
                }
            }
        } else if entry_type.is_symlink() {
            let link_name = entry
                .link_name()
                .map_err(|e| format!("Некорректная символическая ссылка в tar: {e}"))?
                .ok_or_else(|| format!("Пустая символическая ссылка в tar: {raw_path}"))?;
            let link_str = link_name.to_string_lossy().into_owned();
            let validated_target = validate_relative_link_target(&clean_rel, &link_str)?;

            if out_path.exists() || out_path.is_symlink() {
                let _ = wup_pack::retry_transient_io(Some(cancel), || fs::remove_file(&out_path));
            }
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&validated_target, &out_path).map_err(|e| {
                    format!(
                        "Не удалось создать символическую ссылку '{}': {e}",
                        out_path.display()
                    )
                })?;
            }
            #[cfg(not(unix))]
            {
                let _ = validated_target;
            }
        } else if entry_type.is_hard_link() {
            let link_name = entry
                .link_name()
                .map_err(|e| format!("Некорректная жёсткая ссылка в tar: {e}"))?
                .ok_or_else(|| format!("Пустая жёсткая ссылка в tar: {raw_path}"))?;
            let link_str = link_name.to_string_lossy().into_owned();
            let Some(clean_target_rel) = sanitize_archive_path(&link_str)? else {
                return Err(format!(
                    "Жёсткая ссылка в tar указывает на отфильтрованную цель: '{}' -> '{link_str}'",
                    clean_rel.display()
                ));
            };
            let target_abs = dest_dir.join(&clean_target_rel);
            if !target_abs.exists() {
                return Err(format!(
                    "В tar-архиве отсутствует целевой файл жёсткой ссылки '{}' -> '{}'",
                    clean_rel.display(),
                    clean_target_rel.display()
                ));
            }
            if out_path.exists() || out_path.is_symlink() {
                let _ = wup_pack::retry_transient_io(Some(cancel), || fs::remove_file(&out_path));
            }
            if fs::hard_link(&target_abs, &out_path).is_err() {
                wup_pack::retry_transient_io(Some(cancel), || fs::copy(&target_abs, &out_path))
                    .map_err(|e| {
                        format!(
                            "Не удалось создать жёсткую ссылку или копию '{}' -> '{}': {e}",
                            out_path.display(),
                            target_abs.display()
                        )
                    })?;
            }
        }
    }

    Ok(())
}

fn extract_zip_safe(archive_path: &Path, dest_dir: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let file = wup_pack::retry_transient_io(Some(cancel), || File::open(archive_path))
        .map_err(|e| format!("Не удалось открыть ZIP-архив: {e}"))?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| format!("Повреждённый ZIP-архив: {e}"))?;

    for idx in 0..archive.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Сборка отменена пользователем (cancelled)".to_string());
        }

        let mut entry = archive
            .by_index(idx)
            .map_err(|e| format!("Ошибка чтения записи #{idx} из ZIP: {e}"))?;

        let raw_name = entry.name().to_string();
        let Some(clean_rel) = sanitize_archive_path(&raw_name)? else {
            continue;
        };

        let out_path = dest_dir.join(&clean_rel);

        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| {
                format!("Не удалось создать каталог '{}': {e}", out_path.display())
            })?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Не удалось создать каталог '{}': {e}", parent.display())
            })?;
        }

        let unix_mode = entry.unix_mode();
        let is_symlink = unix_mode.is_some_and(|m| (m & 0o170000) == 0o120000);

        if is_symlink {
            let mut target_str = String::new();
            entry
                .read_to_string(&mut target_str)
                .map_err(|e| format!("Ошибка чтения ссылки из ZIP '{raw_name}': {e}"))?;
            let validated_target = validate_relative_link_target(&clean_rel, target_str.trim())?;
            if out_path.exists() || out_path.is_symlink() {
                let _ = wup_pack::retry_transient_io(Some(cancel), || fs::remove_file(&out_path));
            }
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&validated_target, &out_path).map_err(|e| {
                    format!(
                        "Не удалось создать символическую ссылку '{}': {e}",
                        out_path.display()
                    )
                })?;
            }
            #[cfg(not(unix))]
            {
                let _ = validated_target;
            }
            continue;
        }

        if out_path.exists() || out_path.is_symlink() {
            let _ = wup_pack::retry_transient_io(Some(cancel), || fs::remove_file(&out_path));
        }
        let mut out_file = wup_pack::retry_transient_io(Some(cancel), || File::create(&out_path))
            .map_err(|e| format!("Не удалось создать файл '{}': {e}", out_path.display()))?;
        io::copy(&mut entry, &mut out_file)
            .map_err(|e| format!("Ошибка распаковки '{}': {e}", out_path.display()))?;
        drop(out_file);

        #[cfg(unix)]
        if let Some(mode) = unix_mode {
            use std::os::unix::fs::PermissionsExt;
            let perm_bits = mode & 0o777;
            if perm_bits != 0 {
                let _ = fs::set_permissions(
                    &out_path,
                    fs::Permissions::from_mode(perm_bits | 0o600),
                );
            }
        }
    }

    Ok(())
}

/// If an unpacked archive has a single top-level wrapper directory (e.g. `acnh-kit-macos-arm64/`),
/// promote its contents up one level into `dir`.
fn unwrap_single_wrapper_dir(dir: &Path) -> Result<(), String> {
    let known_subtrees = [
        "python",
        "devkitpro",
        "devkitppc",
        "wut",
        "tools",
        "scripts",
        "runtime",
        "code",
        "content",
        "meta",
        "templates",
        "bin",
        "lib",
    ];

    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("Не удалось прочитать каталог распаковки: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| !n.eq_ignore_ascii_case(".DS_Store") && !n.eq_ignore_ascii_case("__MACOSX"))
                .unwrap_or(true)
        })
        .collect();

    if entries.len() != 1 || !entries[0].is_dir() {
        return Ok(());
    }

    let wrapper = &entries[0];
    if let Some(name) = wrapper.file_name().and_then(|s| s.to_str()) {
        if known_subtrees.iter().any(|k| k.eq_ignore_ascii_case(name)) {
            return Ok(());
        }
    }

    let tmp_wrapper = dir.join(format!(".unwrap-{}", unique_suffix()));
    wup_pack::retry_transient_io(None, || fs::rename(wrapper, &tmp_wrapper))
        .map_err(|e| format!("Не удалось развернуть корневой каталог архива: {e}"))?;

    for child_res in fs::read_dir(&tmp_wrapper)
        .map_err(|e| format!("Не удалось прочитать содержимое обёртки архива: {e}"))?
    {
        let child = child_res.map_err(|e| format!("Ошибка обхода архива: {e}"))?;
        let dst = dir.join(child.file_name());
        wup_pack::retry_transient_io(None, || fs::rename(child.path(), &dst))
            .map_err(|e| format!("Не удалось переместить '{}': {e}", child.path().display()))?;
    }
    wup_pack::clear_readonly_tree(&tmp_wrapper);
    let _ = wup_pack::retry_transient_io(None, || fs::remove_dir_all(&tmp_wrapper));
    Ok(())
}

#[cfg(target_os = "macos")]
fn clear_macos_quarantine(dir: &Path) {
    // Best-effort removal of macOS Gatekeeper quarantine attributes on freshly extracted
    // native tools and bundled Python binaries/dylibs.
    let _ = Command::new("xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(target_os = "macos"))]
fn clear_macos_quarantine(_dir: &Path) {}

fn atomic_replace_dir(staging_dir: &Path, final_dir: &Path) -> Result<(), String> {
    if let Some(parent) = final_dir.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать родительский каталог: {e}"))?;
    }

    let backup_dir = final_dir.with_file_name(format!(
        ".{}.old-{}",
        final_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("dir"),
        unique_suffix()
    ));

    let had_existing = final_dir.exists() || final_dir.is_symlink();
    if had_existing {
        wup_pack::retry_transient_io(None, || fs::rename(final_dir, &backup_dir)).map_err(|e| {
            format!(
                "Не удалось переместить старый каталог '{}': {e}",
                final_dir.display()
            )
        })?;
    }

    if let Err(err) = wup_pack::retry_transient_io(None, || fs::rename(staging_dir, final_dir)) {
        if had_existing && (backup_dir.exists() || backup_dir.is_symlink()) {
            let _ = wup_pack::retry_transient_io(None, || fs::rename(&backup_dir, final_dir));
        }
        return Err(format!(
            "Не удалось атомарно установить каталог '{}': {err}",
            final_dir.display()
        ));
    }

    if had_existing && (backup_dir.exists() || backup_dir.is_symlink()) {
        wup_pack::clear_readonly_tree(&backup_dir);
        let _ = wup_pack::retry_transient_io(None, || {
            wup_pack::clear_readonly_tree(&backup_dir);
            fs::remove_dir_all(&backup_dir)
        });
    }

    Ok(())
}

fn merge_json_metadata(
    path: &Path,
    remove_keys: &[&str],
    patch: serde_json::Value,
) -> Result<(), String> {
    let mut obj = if path.is_file() {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    } else {
        serde_json::Map::new()
    };

    for &key in remove_keys {
        obj.remove(key);
    }

    if let Some(patch_map) = patch.as_object() {
        for (k, v) in patch_map {
            obj.insert(k.clone(), v.clone());
        }
    }

    let serialized = serde_json::to_string_pretty(&serde_json::Value::Object(obj))
        .map_err(|e| format!("Ошибка сериализации метаданных: {e}"))?;
    fs::write(path, serialized)
        .map_err(|e| format!("Не удалось записать '{}': {e}", path.display()))
}

fn write_kit_metadata(
    kit_dir: &Path,
    kit_version: &str,
    platform: &str,
    artifact: &KitArtifact,
) -> Result<(), String> {
    let existing_includes = read_cached_kit_info(kit_dir)
        .map(|i| i.includes)
        .unwrap_or_default();
    let effective_includes = KitIncludes {
        python: existing_includes.python || artifact.includes.python,
        devkitpro: existing_includes.devkitpro || artifact.includes.devkitpro,
        ffmpeg: existing_includes.ffmpeg || artifact.includes.ffmpeg,
    };

    merge_json_metadata(
        &kit_dir.join(KIT_INFO_FILE),
        &[
            "version",
            "runtimeVersion",
            "archiveSha256",
            "archive_sha256",
            "fileName",
        ],
        serde_json::json!({
            "kit_version": kit_version,
            "kitVersion": kit_version,
            "platform": platform,
            "sha256": artifact.sha256.trim().to_ascii_lowercase(),
            "file_name": artifact.file_name,
            "includes": effective_includes,
        }),
    )
}

fn write_runtime_metadata(
    runtime_dir: &Path,
    runtime_version: &str,
    artifact: &KitArtifact,
) -> Result<(), String> {
    merge_json_metadata(
        &runtime_dir.join(RUNTIME_MANIFEST_FILE),
        &[
            "kitVersion",
            "version",
            "runtimeVersion",
            "archiveSha256",
            "archive_sha256",
            "fileName",
        ],
        serde_json::json!({
            "runtime_version": runtime_version,
            "sha256": artifact.sha256.trim().to_ascii_lowercase(),
            "file_name": artifact.file_name,
        }),
    )
}

fn write_active_runtime_pointer(
    runtime_root: &Path,
    runtime_version: &str,
    runtime_dir: &Path,
) -> Result<(), String> {
    let ptr = ActiveRuntimePointer {
        runtime_version: runtime_version.to_string(),
        runtime_dir: runtime_dir.to_string_lossy().to_string(),
    };
    let text = serde_json::to_string_pretty(&ptr).map_err(|e| e.to_string())?;
    fs::write(runtime_root.join(ACTIVE_RUNTIME_POINTER_FILE), text).map_err(|e| e.to_string())
}

fn first_nonempty_json_str(
    obj: &serde_json::Map<String, serde_json::Value>,
    keys: &[&str],
) -> Option<String> {
    for &key in keys {
        if let Some(s) = obj
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(s.to_string());
        }
    }
    None
}

pub(crate) fn read_cached_kit_info(kit_dir: &Path) -> Option<CachedKitInfo> {
    let text = fs::read_to_string(kit_dir.join(KIT_INFO_FILE)).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    let obj = val.as_object()?;
    let kit_version = first_nonempty_json_str(obj, &["kit_version", "kitVersion", "version"])?;
    let platform = first_nonempty_json_str(obj, &["platform"]).unwrap_or_default();
    let sha256 =
        first_nonempty_json_str(obj, &["sha256", "archive_sha256", "archiveSha256"])
            .unwrap_or_default();
    let file_name =
        first_nonempty_json_str(obj, &["file_name", "fileName", "filename", "file"])
            .unwrap_or_default();
    let pipeline_script = first_nonempty_json_str(obj, &["pipeline_script", "pipelineScript"]);
    let includes = obj
        .get("includes")
        .and_then(|v| serde_json::from_value::<KitIncludes>(v.clone()).ok())
        .unwrap_or_default();

    Some(CachedKitInfo {
        kit_version,
        platform,
        sha256,
        file_name,
        pipeline_script,
        includes,
    })
}

pub(crate) fn read_cached_runtime_info(runtime_dir: &Path) -> Option<CachedRuntimeInfo> {
    let text = fs::read_to_string(runtime_dir.join(RUNTIME_MANIFEST_FILE)).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    let obj = val.as_object()?;
    let runtime_version =
        first_nonempty_json_str(obj, &["runtime_version", "runtimeVersion", "version"])?;
    let sha256 =
        first_nonempty_json_str(obj, &["sha256", "archive_sha256", "archiveSha256"])
            .unwrap_or_default();
    let file_name =
        first_nonempty_json_str(obj, &["file_name", "fileName", "filename", "file"])
            .unwrap_or_default();

    Some(CachedRuntimeInfo {
        runtime_version,
        sha256,
        file_name,
    })
}

pub(crate) fn read_active_runtime_info(workspace_root: &Path) -> Option<(PathBuf, CachedRuntimeInfo)> {
    let runtime_root = workspace_root.join("runtime");
    if let Ok(text) = fs::read_to_string(runtime_root.join(ACTIVE_RUNTIME_POINTER_FILE)) {
        if let Ok(ptr) = serde_json::from_str::<ActiveRuntimePointer>(&text) {
            let dir = PathBuf::from(&ptr.runtime_dir);
            if dir.is_dir() {
                if let Some(info) = read_cached_runtime_info(&dir) {
                    return Some((dir, info));
                }
                return Some((
                    dir,
                    CachedRuntimeInfo {
                        runtime_version: ptr.runtime_version,
                        sha256: String::new(),
                        file_name: String::new(),
                    },
                ));
            }
        }
    }

    // Fallback: scan `<workspace>/runtime/*/` for most recently modified valid runtime dir
    let entries = fs::read_dir(&runtime_root).ok()?;
    let mut best: Option<(SystemTime, PathBuf, CachedRuntimeInfo)> = None;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(info) = read_cached_runtime_info(&path) {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            if best.as_ref().map_or(true, |(t, _, _)| mtime > *t) {
                best = Some((mtime, path, info));
            }
        }
    }
    best.map(|(_, p, i)| (p, i))
}

fn verify_kit_native_tools(kit_dir: &Path) -> Result<(), String> {
    for rel in REQUIRED_KIT_NATIVE_TOOLS {
        let p = kit_dir.join(rel);
        let len_ok = fs::metadata(&p).map(|m| m.is_file() && m.len() > 0).unwrap_or(false);
        if !len_ok || !is_executable_file(&p) {
            return Err(format!(
                "В комплекте сборки отсутствует или заблокирован обязательный инструмент '{rel}' (путь: '{}'). Возможно, антивирус поместил файл в карантин — очистите кэш и повторите сборку.",
                p.display()
            ));
        }
    }
    Ok(())
}

fn verify_kit_ffmpeg_tools(kit_dir: &Path) -> Result<(), String> {
    for rel in REQUIRED_KIT_FFMPEG_TOOLS {
        let p = kit_dir.join(rel);
        let len_ok = fs::metadata(&p).map(|m| m.is_file() && m.len() > 0).unwrap_or(false);
        if !len_ok || !is_executable_file(&p) {
            return Err(format!(
                "В комплекте сборки отсутствует или заблокирован обязательный инструмент '{rel}' (путь: '{}'). Возможно, антивирус поместил файл в карантин — очистите кэш и повторите сборку.",
                p.display()
            ));
        }
    }
    Ok(())
}

fn is_kit_cache_valid(kit_dir: &Path, expected_version: &str, artifact: &KitArtifact) -> bool {
    if !kit_dir.is_dir() || locate_pipeline_script(kit_dir).is_err() {
        return false;
    }
    if verify_kit_native_tools(kit_dir).is_err() {
        return false;
    }
    let Some(info) = read_cached_kit_info(kit_dir) else {
        return false;
    };
    if info.kit_version != expected_version {
        return false;
    }
    let expected_sha = artifact.sha256.trim();
    if !expected_sha.is_empty() && !info.sha256.eq_ignore_ascii_case(expected_sha) {
        return false;
    }
    if artifact.includes.python && locate_bundled_python_bin(kit_dir).is_none() {
        return false;
    }
    if (artifact.includes.ffmpeg || info.includes.ffmpeg)
        && verify_kit_ffmpeg_tools(kit_dir).is_err()
    {
        return false;
    }
    true
}

fn is_runtime_cache_valid(
    runtime_dir: &Path,
    expected_version: &str,
    artifact: &KitArtifact,
) -> bool {
    if !runtime_dir.is_dir() || !dir_has_runtime_payload(runtime_dir) {
        return false;
    }
    let Some(info) = read_cached_runtime_info(runtime_dir) else {
        return false;
    };
    if info.runtime_version != expected_version {
        return false;
    }
    let expected_sha = artifact.sha256.trim();
    if !expected_sha.is_empty() && !info.sha256.eq_ignore_ascii_case(expected_sha) {
        return false;
    }
    true
}

fn dir_has_runtime_payload(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    if dir.join("acnh.rpx").is_file() || dir.join("code").join("acnh.rpx").is_file() {
        return true;
    }
    if dir.join(RUNTIME_MANIFEST_FILE).is_file() {
        // Ensure there is at least one file besides runtime_manifest.json
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.filter_map(Result::ok) {
                if e.file_name() != RUNTIME_MANIFEST_FILE {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn bundled_kit_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?;
    let sibling = exe_dir.join("acnh-kit");
    if sibling.is_dir() {
        return Some(sibling);
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(contents_dir) = exe_dir.parent() {
            let resources_kit = contents_dir.join("Resources").join("acnh-kit");
            if resources_kit.is_dir() {
                return Some(resources_kit);
            }
        }
    }
    None
}

fn strip_windows_verbatim_prefix(p: PathBuf) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let s = p.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    p
}

fn absolutize_kit_path(path: &Path) -> Result<PathBuf, String> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| format!("Не удалось определить текущий каталог: {e}"))?
            .join(path)
    };
    Ok(strip_windows_verbatim_prefix(
        fs::canonicalize(&abs).unwrap_or(abs),
    ))
}

fn resolve_local_kit_dir(
    kit_dir: &Path,
    fallback_workspace: Option<&Path>,
) -> Result<ResolvedKit, String> {
    if !kit_dir.exists() || !kit_dir.is_dir() {
        return Err(format!(
            "Локальный каталог компонентов сборки не найден: {}",
            kit_dir.display()
        ));
    }

    let abs_kit_dir = absolutize_kit_path(kit_dir)?;
    if !is_ascii_safe_path(&abs_kit_dir) {
        return Err(format!(
            "Путь к локальному комплекту '{}' должен содержать только ASCII-символы без запятых (ограничение devkitPPC/GCC).",
            abs_kit_dir.display()
        ));
    }

    let pipeline_script = locate_pipeline_script(&abs_kit_dir)?;
    let python_bin = locate_python_bin(&abs_kit_dir)?;

    let kit_version = read_cached_kit_info(&abs_kit_dir)
        .map(|i| i.kit_version)
        .unwrap_or_else(|| "local".to_string());

    let (raw_runtime_dir, runtime_version) =
        locate_local_runtime_dir(&abs_kit_dir, fallback_workspace)?;
    let runtime_dir = absolutize_kit_path(&raw_runtime_dir)?;

    Ok(ResolvedKit {
        kit_dir: abs_kit_dir,
        runtime_dir,
        python_bin,
        pipeline_script,
        kit_version,
        runtime_version,
    })
}

fn locate_local_runtime_dir(
    kit_dir: &Path,
    fallback_workspace: Option<&Path>,
) -> Result<(PathBuf, String), String> {
    // 1. `<kit_dir>/runtime_pack` or `<kit_dir>/runtime` directly or versioned subdir inside it
    for sub_name in ["runtime_pack", "runtime"] {
        let direct_rt = kit_dir.join(sub_name);
        if dir_has_runtime_payload(&direct_rt) {
            let ver = read_cached_runtime_info(&direct_rt)
                .map(|i| i.runtime_version)
                .unwrap_or_else(|| "local".to_string());
            return Ok((direct_rt, ver));
        }
        if direct_rt.is_dir() {
            if let Ok(entries) = fs::read_dir(&direct_rt) {
                let mut subdirs: Vec<PathBuf> = entries
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.is_dir() && dir_has_runtime_payload(p))
                    .collect();
                subdirs.sort();
                if let Some(last) = subdirs.pop() {
                    let ver = read_cached_runtime_info(&last)
                        .map(|i| i.runtime_version)
                        .or_else(|| last.file_name().and_then(|s| s.to_str()).map(String::from))
                        .unwrap_or_else(|| "local".to_string());
                    return Ok((last, ver));
                }
            }
        }
    }

    // 2. Runtime files placed directly in `kit_dir`
    if dir_has_runtime_payload(kit_dir) {
        let ver = read_cached_runtime_info(kit_dir)
            .map(|i| i.runtime_version)
            .unwrap_or_else(|| "local".to_string());
        return Ok((kit_dir.to_path_buf(), ver));
    }

    // 3. Sibling `<kit_dir>/../runtime_pack` or `<kit_dir>/../runtime`
    if let Some(parent) = kit_dir.parent() {
        for sub_name in ["runtime_pack", "runtime"] {
            let sibling_rt = parent.join(sub_name);
            if dir_has_runtime_payload(&sibling_rt) {
                let ver = read_cached_runtime_info(&sibling_rt)
                    .map(|i| i.runtime_version)
                    .unwrap_or_else(|| "local".to_string());
                return Ok((sibling_rt, ver));
            }
        }
    }

    // 4. Cached runtime inside workspace
    if let Some(ws) = fallback_workspace {
        if let Some((rt_dir, info)) = read_active_runtime_info(ws) {
            return Ok((rt_dir, info.runtime_version));
        }
    }

    Err(format!(
        "В локальном комплекте '{}' не найден Wii U Runtime (ожидается каталог runtime/ с acnh.rpx)",
        kit_dir.display()
    ))
}

fn resolve_cached_workspace_kit(workspace_root: &Path) -> Result<ResolvedKit, String> {
    let kit_dir = workspace_root.join("kit");
    let pipeline_script = locate_pipeline_script(&kit_dir)?;
    verify_kit_native_tools(&kit_dir)?;
    let cached_info = read_cached_kit_info(&kit_dir);
    if cached_info.as_ref().is_some_and(|i| i.includes.ffmpeg) {
        verify_kit_ffmpeg_tools(&kit_dir)?;
    }
    if cached_info.as_ref().is_some_and(|i| i.includes.python)
        && locate_bundled_python_bin(&kit_dir).is_none()
    {
        return Err(format!(
            "В кэшированном комплекте '{}' отсутствует встроенный Python",
            kit_dir.display()
        ));
    }
    let python_bin = locate_python_bin(&kit_dir)?;
    let kit_version = cached_info
        .map(|i| i.kit_version)
        .unwrap_or_else(|| "cached".to_string());
    let (runtime_dir, runtime_version) = match read_active_runtime_info(workspace_root) {
        Some((dir, info)) => (dir, info.runtime_version),
        None => {
            let embedded_rt = kit_dir.join("runtime_pack");
            if dir_has_runtime_payload(&embedded_rt) {
                let ver = read_cached_runtime_info(&embedded_rt)
                    .map(|i| i.runtime_version)
                    .unwrap_or_else(|| "cached".to_string());
                (embedded_rt, ver)
            } else {
                return Err(
                    "Кэшированный Wii U Runtime не найден в рабочей папке".to_string(),
                );
            }
        }
    };
    Ok(ResolvedKit {
        kit_dir,
        runtime_dir,
        python_bin,
        pipeline_script,
        kit_version,
        runtime_version,
    })
}

pub(crate) fn has_installed_kit(workspace_root: &Path) -> (bool, Option<String>) {
    let ws_kit = workspace_root.join("kit");
    if locate_pipeline_script(&ws_kit).is_ok() {
        let ver = read_cached_kit_info(&ws_kit).map(|i| i.kit_version);
        return (true, ver);
    }
    if let Some(bundled) = bundled_kit_dir() {
        if locate_pipeline_script(&bundled).is_ok() {
            let ver = read_cached_kit_info(&bundled)
                .map(|i| i.kit_version)
                .or_else(|| Some("bundled".to_string()));
            return (true, ver);
        }
    }
    (false, None)
}

pub(crate) fn locate_pipeline_script(kit_dir: &Path) -> Result<PathBuf, String> {
    if let Some(info) = read_cached_kit_info(kit_dir) {
        if let Some(rel_raw) = info.pipeline_script.as_deref() {
            if let Ok(Some(clean_rel)) = sanitize_archive_path(rel_raw) {
                let candidate = kit_dir.join(clean_rel);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }

    let candidates = [
        "tools/packaging/acnh_build_pipeline.py",
        "acnh_build_pipeline.py",
        "pipeline.py",
        "build_acnh_wiiu.py",
        "acnh_pipeline.py",
        "scripts/pipeline.py",
        "scripts/build_acnh_wiiu.py",
        "tools/pipeline.py",
        "tools/build_acnh_wiiu.py",
        "tools/cleanroom_pipeline.py",
        "tools/packaging/build_acnh_wiiu.py",
    ];

    for rel in candidates {
        let p = kit_dir.join(rel);
        if p.is_file() {
            return Ok(p);
        }
    }

    Err(format!(
        "Скрипт сборки pipeline.py не найден в каталоге комплекта '{}'",
        kit_dir.display()
    ))
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        (meta.permissions().mode() & 0o111) != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(target_os = "macos")]
fn is_macos_system_python_stub(path: &Path) -> bool {
    matches!(
        path.to_str(),
        Some("/usr/bin/python3" | "/usr/bin/python")
    )
}

/// Returns the bundled Python binary inside `kit_dir` if present and executable.
pub(crate) fn locate_bundled_python_bin(kit_dir: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let bundled_candidates = [
        "python/python.exe",
        "python/install/python.exe",
        "python/Scripts/python.exe",
        "python/bin/python.exe",
        "python/bin/python3.exe",
        ".venv/Scripts/python.exe",
    ];
    #[cfg(not(target_os = "windows"))]
    let bundled_candidates = [
        "python/bin/python3",
        "python/bin/python",
        "python/install/bin/python3",
        "python/install/bin/python",
        "python/python3",
        "python/python",
        ".venv/bin/python3",
        ".venv/bin/python",
    ];

    for rel in bundled_candidates {
        let p = kit_dir.join(rel);
        if is_executable_file(&p) {
            return Some(p);
        }
    }
    None
}

/// Returns `true` when `python_bin` resides inside `kit_dir` (bundled standalone Python).
pub(crate) fn is_bundled_python(kit_dir: &Path, python_bin: &Path) -> bool {
    let c_kit = strip_windows_verbatim_prefix(
        fs::canonicalize(kit_dir).unwrap_or_else(|_| kit_dir.to_path_buf()),
    );
    let c_py = strip_windows_verbatim_prefix(
        fs::canonicalize(python_bin).unwrap_or_else(|_| python_bin.to_path_buf()),
    );
    c_py.starts_with(&c_kit)
}

/// Runs a fast (<1s, 10s timeout) real Python preflight probe in a sanitized environment to
/// verify Python >= 3.10 and all native builder wheels (`unicorn`, `lz4.block`, `zstandard`,
/// `etcpak`, `numpy`, `PIL.Image`) load cleanly BEFORE spending minutes extracting 6.31 GB.
pub(crate) fn verify_python_runtime(python_bin: &Path) -> Result<(), String> {
    #[cfg(test)]
    if std::env::var_os("ACNH_SKIP_PYTHON_PREFLIGHT").is_some() {
        return Ok(());
    }

    if !is_executable_file(python_bin) {
        return Err(format!(
            "Интерпретатор Python недоступен или не имеет прав на выполнение: {}",
            python_bin.display()
        ));
    }

    let mut cmd = Command::new(python_bin);
    cmd.arg("-s")
        .arg("-c")
        .arg(PYTHON_PREFLIGHT_SNIPPET)
        .env("PYTHONNOUSERSITE", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONUSERBASE")
        .env_remove("PYTHONSTARTUP")
        .env_remove("VIRTUAL_ENV")
        .env_remove("CONDA_PREFIX")
        .env_remove("CONDA_PYTHON_EXE")
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("DYLD_LIBRARY_PATH")
        .env_remove("DYLD_FALLBACK_LIBRARY_PATH")
        .env_remove("DYLD_INSERT_LIBRARIES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "Не удалось запустить проверку Python '{}': {e}. Очистите кэш комплекта и проверьте антивирус.",
            python_bin.display()
        )
    })?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).trim().to_string()
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).trim().to_string()
    });

    let deadline = Instant::now() + PYTHON_PREFLIGHT_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_reader.join();
                    let _ = stderr_reader.join();
                    return Err(format!(
                        "Проверка окружения Python '{}' превысила таймаут ({} сек). Очистите кэш комплекта и повторите сборку.",
                        python_bin.display(),
                        PYTHON_PREFLIGHT_TIMEOUT.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(format!(
                    "Ошибка ожидания проверки Python '{}': {e}",
                    python_bin.display()
                ));
            }
        }
    };

    let stdout_str = stdout_reader.join().unwrap_or_default();
    let stderr_str = stderr_reader.join().unwrap_or_default();

    if status.success() {
        return Ok(());
    }

    let diag = if !stderr_str.is_empty() {
        stderr_str
    } else if !stdout_str.is_empty() {
        stdout_str
    } else {
        format!("код выхода {:?}", status.code())
    };
    let short_diag: String = diag.chars().take(400).collect();
    Err(format!(
        "Окружение Python '{}' не прошло проверку зависимостей (требуется Python 3.10+ и модули unicorn, lz4, zstandard, etcpak, numpy, Pillow): {short_diag}. Очистите кэш комплекта или обновите его с зеркал Parhelio.",
        python_bin.display()
    ))
}

async fn verify_python_runtime_async(python_bin: &Path) -> Result<(), String> {
    let py = python_bin.to_path_buf();
    tokio::task::spawn_blocking(move || verify_python_runtime(&py))
        .await
        .map_err(|e| format!("Внутренняя ошибка потока проверки Python: {e}"))?
}

/// Locates Python inside `kit_dir/python/...` first, then `ACNH_BUILDER_PYTHON` env var,
/// then falls back to system `python3` / `python` / `py`.
pub(crate) fn locate_python_bin(kit_dir: &Path) -> Result<PathBuf, String> {
    if let Some(bundled) = locate_bundled_python_bin(kit_dir) {
        return Ok(bundled);
    }

    if let Some(env_py) = std::env::var_os("ACNH_BUILDER_PYTHON") {
        let env_path = PathBuf::from(&env_py);
        if is_executable_file(&env_path) {
            return Ok(env_path);
        }
        if let Some(found) = find_on_path(&env_path.to_string_lossy()) {
            return Ok(found);
        }
    }

    #[cfg(target_os = "windows")]
    let system_candidates = ["python.exe", "py.exe", "python3.exe"];
    #[cfg(not(target_os = "windows"))]
    let system_candidates = ["python3", "python"];

    #[cfg(target_os = "macos")]
    let mut deferred_macos_stub: Option<PathBuf> = None;

    for bin in system_candidates {
        if let Some(found) = find_python_on_path(bin) {
            #[cfg(target_os = "macos")]
            if is_macos_system_python_stub(&found) {
                if deferred_macos_stub.is_none() {
                    deferred_macos_stub = Some(found);
                }
                continue;
            }
            return Ok(found);
        }
    }

    #[cfg(target_os = "macos")]
    if let Some(stub) = deferred_macos_stub {
        if verify_python_runtime(&stub).is_ok() {
            return Ok(stub);
        }
    }

    Err(
        "Не найден интерпретатор Python (ни внутри комплекта kit/python/, ни в ACNH_BUILDER_PYTHON, ни в системном PATH)."
            .to_string(),
    )
}

#[cfg(any(target_os = "windows", test))]
fn is_windows_store_python_stub(candidate: &Path) -> bool {
    candidate
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
        .contains("\\microsoft\\windowsapps\\")
}

fn find_on_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if is_executable_file(&candidate) {
            #[cfg(target_os = "windows")]
            if is_windows_store_python_stub(&candidate) {
                continue;
            }
            return Some(candidate);
        }
    }
    None
}

fn find_python_on_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    #[cfg(target_os = "macos")]
    let mut macos_stub: Option<PathBuf> = None;

    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if !is_executable_file(&candidate) {
            continue;
        }
        #[cfg(target_os = "windows")]
        if is_windows_store_python_stub(&candidate) {
            continue;
        }
        #[cfg(target_os = "macos")]
        if is_macos_system_python_stub(&candidate) {
            if macos_stub.is_none() {
                macos_stub = Some(candidate);
            }
            continue;
        }
        return Some(candidate);
    }

    #[cfg(target_os = "macos")]
    {
        return macos_stub;
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Formats a runtime version string for user-facing UI messages without exposing internal build tags.
pub(crate) fn format_runtime_ui_label(version: &str) -> String {
    let trimmed = version.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("W.10.4-safe-nolog")
        || trimmed.to_ascii_lowercase().contains("safe-nolog")
    {
        "Wii U Runtime".to_string()
    } else {
        format!("Wii U Runtime v{trimmed}")
    }
}

fn sanitize_version_component(version: &str) -> Result<String, String> {
    let trimmed = version.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains('\0')
        || !trimmed.is_ascii()
    {
        return Err(format!("Некорректный идентификатор версии: {version}"));
    }
    Ok(trimmed.to_string())
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use tempfile::TempDir;

    #[test]
    fn platform_key_is_valid() {
        let key = current_platform_key();
        assert!(
            matches!(
                key,
                "macos-arm64"
                    | "macos-x64"
                    | "windows-x64"
                    | "windows-arm64"
                    | "linux-x64"
                    | "linux-arm64"
            ),
            "unexpected platform key: {key}"
        );
    }

    #[test]
    fn ascii_workspace_root_handles_cyrillic_and_cjk() {
        // Pure ASCII paths are preserved
        let unix_ok = select_ascii_workspace_root_with_env(
            Some(PathBuf::from("/Users/nikita/.parhelio/acnh-builder")),
            false,
            None,
            None,
            501,
        );
        assert_eq!(unix_ok, PathBuf::from("/Users/nikita/.parhelio/acnh-builder"));

        let win_ok = select_ascii_workspace_root_with_env(
            Some(PathBuf::from(r"C:\Users\Nikita\AppData\Local\Parhelio\acnh-builder")),
            true,
            Some(r"C:\Users\Public"),
            Some("C:"),
            0,
        );
        assert_eq!(
            win_ok,
            PathBuf::from(r"C:\Users\Nikita\AppData\Local\Parhelio\acnh-builder")
        );

        // Cyrillic, CJK, and comma-containing paths fall back to guaranteed safe roots
        let unix_cyr = select_ascii_workspace_root_with_env(
            Some(PathBuf::from("/Users/Никита/.parhelio/acnh-builder")),
            false,
            None,
            None,
            501,
        );
        assert_eq!(unix_cyr, PathBuf::from("/var/tmp/parhelio-acnh-builder-501"));
        assert!(is_ascii_safe_path(&unix_cyr));

        let unix_comma = select_ascii_workspace_root_with_env(
            Some(PathBuf::from("/Users/a,b/.parhelio/acnh-builder")),
            false,
            None,
            None,
            1000,
        );
        assert!(!is_ascii_safe_path(Path::new("/Users/a,b/.parhelio/acnh-builder")));
        assert_eq!(
            unix_comma,
            PathBuf::from("/var/tmp/parhelio-acnh-builder-1000")
        );

        // Windows prefers %PUBLIC%\ParhelioBuild\acnh-builder, then %SystemDrive%\ParhelioBuild\acnh-builder
        let win_cyr = select_ascii_workspace_root_with_env(
            Some(PathBuf::from(r"C:\Users\Никита\AppData\Local\Parhelio\acnh-builder")),
            true,
            Some(r"C:\Users\Public"),
            Some("C:"),
            0,
        );
        assert_eq!(win_cyr, PathBuf::from(r"C:\Users\Public\ParhelioBuild\acnh-builder"));
        assert!(is_ascii_safe_path(&win_cyr));

        let win_cjk_no_public = select_ascii_workspace_root_with_env(
            Some(PathBuf::from(r"C:\Users\太郎\AppData\Local\Parhelio\acnh-builder")),
            true,
            None,
            Some("D:"),
            0,
        );
        assert_eq!(
            win_cjk_no_public,
            PathBuf::from(r"D:\ParhelioBuild\acnh-builder")
        );

        // Windows paths containing `,` or longer than 64 chars fall back
        let win_comma = select_ascii_workspace_root_with_env(
            Some(PathBuf::from(r"C:\Users\Doe,John\AppData\Local\Parhelio\acnh-builder")),
            true,
            Some(r"C:\Users\Public"),
            Some("C:"),
            0,
        );
        assert_eq!(
            win_comma,
            PathBuf::from(r"C:\Users\Public\ParhelioBuild\acnh-builder")
        );

        let win_long = select_ascii_workspace_root_with_env(
            Some(PathBuf::from(
                r"C:\Users\VeryLongWindowsUserAccountName12345\AppData\Local\Parhelio\acnh-builder",
            )),
            true,
            Some(r"C:\Users\Public"),
            Some("C:"),
            0,
        );
        assert_eq!(
            win_long,
            PathBuf::from(r"C:\Users\Public\ParhelioBuild\acnh-builder")
        );

        // default_workspace_root() must always be ASCII-safe
        assert!(is_ascii_safe_path(&default_workspace_root()));
    }

    #[test]
    fn parses_kit_manifest_snake_and_camel_case() {
        let snake_json = r#"{
            "schema_version": 1,
            "kit_version": "2026.12.1",
            "runtime_version": "0.9.4",
            "runtime_pack": {
                "file_name": "ACNH_WiiU_Runtime_0.9.4.zip",
                "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "size_bytes": 4404019
            },
            "kits": {
                "macos-arm64": {
                    "file_name": "acnh-cleanroom-kit-macos-arm64-2026.12.1.tar.zst",
                    "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                    "size_bytes": 198000000
                },
                "windows-x64": {
                    "file_name": "acnh-cleanroom-kit-windows-x64-2026.12.1.zip",
                    "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                    "size_bytes": 215000000
                }
            }
        }"#;

        let parsed: KitManifest = serde_json::from_str(snake_json).expect("snake_case manifest");
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.kit_version, "2026.12.1");
        assert_eq!(parsed.runtime_version, "0.9.4");
        assert_eq!(parsed.runtime_pack.file_name, "ACNH_WiiU_Runtime_0.9.4.zip");
        assert_eq!(parsed.runtime_pack.size_bytes, 4_404_019);
        assert_eq!(parsed.kits.len(), 2);
        assert!(parsed.kits.contains_key("macos-arm64"));

        let camel_json = r#"{
            "schemaVersion": 2,
            "kitVersion": "2026.12.2",
            "runtimeVersion": "0.9.5",
            "runtimePack": {
                "fileName": "ACNH_WiiU_Runtime_0.9.5.zip",
                "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
                "sizeBytes": 4200000
            },
            "kits": {
                "linux-x64": {
                    "fileName": "acnh-kit-linux-x64.tar.gz",
                    "sha256": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
                    "sizeBytes": 180000000
                }
            }
        }"#;

        let parsed_camel: KitManifest =
            serde_json::from_str(camel_json).expect("camelCase manifest");
        assert_eq!(parsed_camel.schema_version, 2);
        assert_eq!(parsed_camel.kit_version, "2026.12.2");
        assert_eq!(parsed_camel.runtime_version, "0.9.5");
        assert_eq!(
            parsed_camel.kits["linux-x64"].file_name,
            "acnh-kit-linux-x64.tar.gz"
        );
    }

    #[test]
    fn sanitize_archive_path_blocks_zip_and_tar_slip() {
        assert!(sanitize_archive_path("../evil.txt").is_err());
        assert!(sanitize_archive_path("a/b/../../../evil.txt").is_err());
        assert!(sanitize_archive_path("/etc/passwd").is_err());
        assert!(sanitize_archive_path(r"C:\Windows\evil.dll").is_err());
        assert!(sanitize_archive_path("foo\0bar").is_err());

        // Junk is skipped cleanly
        assert_eq!(sanitize_archive_path("__MACOSX/foo").unwrap(), None);
        assert_eq!(sanitize_archive_path("dir/.DS_Store").unwrap(), None);
        assert_eq!(sanitize_archive_path("dir/._meta").unwrap(), None);

        // Normal paths (including `install/...`) are preserved intact
        assert_eq!(
            sanitize_archive_path("install/tool/bin.exe").unwrap(),
            Some(PathBuf::from("install/tool/bin.exe"))
        );
    }

    #[test]
    fn tar_gz_extraction_blocks_tar_slip_and_escaping_symlinks() {
        let tmp = TempDir::new().unwrap();
        let dest = tmp.path().join("out");
        let cancel = AtomicBool::new(false);

        // 1. Safe tar.gz extracts cleanly
        let safe_tar = tmp.path().join("safe.tar.gz");
        {
            let f = File::create(&safe_tar).unwrap();
            let enc = GzEncoder::new(f, Compression::fast());
            let mut builder = tar::Builder::new(enc);
            let data = b"print('ok')\n";
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "pipeline.py", &data[..])
                .unwrap();
            builder.finish().unwrap();
        }
        extract_archive_safe(&safe_tar, &dest, None, None, &cancel).unwrap();
        assert_eq!(
            fs::read_to_string(dest.join("pipeline.py")).unwrap(),
            "print('ok')\n"
        );

        // 2. Malicious tar.gz with `../escaped.txt` must fail and never write outside dest
        let evil_tar = tmp.path().join("evil.tar.gz");
        {
            let f = File::create(&evil_tar).unwrap();
            let enc = GzEncoder::new(f, Compression::fast());
            let mut builder = tar::Builder::new(enc);
            let data = b"pwned";
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            // Write raw path bytes into GNU header to bypass tar::Builder's own check
            let path_bytes = b"../escaped.txt";
            header.as_gnu_mut().unwrap().name[..path_bytes.len()].copy_from_slice(path_bytes);
            header.set_cksum();
            builder.append(&header, &data[..]).unwrap();
            builder.finish().unwrap();
        }
        let evil_dest = tmp.path().join("evil_out");
        let res = extract_archive_safe(&evil_tar, &evil_dest, None, None, &cancel);
        assert!(res.is_err(), "Tar-Slip archive must be rejected");
        assert!(!tmp.path().join("escaped.txt").exists());

        // 3. Escaping symlink check
        assert!(validate_relative_link_target(Path::new("bin/py"), "../../etc/passwd").is_err());
        assert!(validate_relative_link_target(Path::new("bin/py"), "/etc/passwd").is_err());
        assert!(validate_relative_link_target(Path::new("bin/python3"), "python3.12").is_ok());
        assert!(
            validate_relative_link_target(Path::new("lib/sub/a.so"), "../b.so").is_ok()
        );
    }

    #[test]
    fn zip_and_tar_zst_extraction_and_zip_slip_guard() {
        let tmp = TempDir::new().unwrap();
        let cancel = AtomicBool::new(false);

        // 1. Safe tar.zst archive (magic-byte detected even with .bin suffix)
        let zst_path = tmp.path().join("kit.bin");
        {
            let f = File::create(&zst_path).unwrap();
            let enc = zstd::stream::write::Encoder::new(f, 1).unwrap().auto_finish();
            let mut builder = tar::Builder::new(enc);
            let data = b"runtime_ok";
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, "acnh-kit-v1/runtime_manifest.json", &data[..])
                .unwrap();
            builder.finish().unwrap();
        }
        let zst_dest = tmp.path().join("zst_out");
        extract_archive_safe(&zst_path, &zst_dest, None, None, &cancel).unwrap();
        unwrap_single_wrapper_dir(&zst_dest).unwrap();
        assert_eq!(
            fs::read_to_string(zst_dest.join("runtime_manifest.json")).unwrap(),
            "runtime_ok"
        );

        // 2. Malicious ZIP containing `../escape.txt` must be rejected
        let evil_zip = tmp.path().join("evil.zip");
        {
            let f = File::create(&evil_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../escape.txt", opts).unwrap();
            zw.write_all(b"bad").unwrap();
            zw.finish().unwrap();
        }
        let zip_dest = tmp.path().join("zip_out");
        let err = extract_archive_safe(&evil_zip, &zip_dest, None, None, &cancel);
        assert!(err.is_err(), "Zip-Slip archive must be rejected");
        assert!(!tmp.path().join("escape.txt").exists());
    }

    #[test]
    fn merges_and_recovers_kit_and_runtime_metadata_without_duplicate_fields() {
        let tmp = TempDir::new().unwrap();
        let kit_dir = tmp.path().join("kit");
        let rt_dir = tmp.path().join("runtime");
        fs::create_dir_all(&kit_dir).unwrap();
        fs::create_dir_all(&rt_dir).unwrap();

        // 1. build_acnh_kit.py-style kit_info.json (camelCase kitVersion + pipelineScript)
        fs::write(
            kit_dir.join(KIT_INFO_FILE),
            r#"{
                "schemaVersion": 1,
                "kitVersion": "1.3.0",
                "runtimeVersion": "W.10.4-safe-nolog",
                "pipelineScript": "tools/packaging/acnh_build_pipeline.py",
                "files": {}
            }"#,
        )
        .unwrap();

        let before_kit = read_cached_kit_info(&kit_dir).expect("reads build_acnh_kit kit_info");
        assert_eq!(before_kit.kit_version, "1.3.0");
        assert_eq!(
            before_kit.pipeline_script.as_deref(),
            Some("tools/packaging/acnh_build_pipeline.py")
        );

        let kit_art = KitArtifact {
            file_name: "acnh-builder-kit-macos-arm64.tar.gz".into(),
            sha256: "2611b4c53dbf50561b06829b4ba34733d4949e3455a06dd8f42627ab1df295a2".into(),
            size_bytes: 25_540_867,
            url: None,
            format: Some("tar.gz".into()),
            available: true,
            includes: KitIncludes::default(),
        };
        write_kit_metadata(&kit_dir, "1.3.0", "macos-arm64", &kit_art).unwrap();

        // Both `kitVersion` (for acnh_build_pipeline.py) and `kit_version` (canonical Rust)
        // must be preserved in sync, while colliding legacy alias keys are stripped.
        let merged_kit_raw = fs::read_to_string(kit_dir.join(KIT_INFO_FILE)).unwrap();
        let merged_kit_val: serde_json::Value = serde_json::from_str(&merged_kit_raw).unwrap();
        let merged_kit_obj = merged_kit_val.as_object().unwrap();
        assert_eq!(
            merged_kit_obj.get("kitVersion").and_then(|v| v.as_str()),
            Some("1.3.0")
        );
        assert_eq!(
            merged_kit_obj.get("kit_version").and_then(|v| v.as_str()),
            Some("1.3.0")
        );
        assert!(!merged_kit_obj.contains_key("version"));
        assert!(!merged_kit_obj.contains_key("archiveSha256"));
        assert!(!merged_kit_obj.contains_key("fileName"));
        assert!(merged_kit_obj.contains_key("files"));
        assert!(serde_json::from_str::<CachedKitInfo>(&merged_kit_raw).is_ok());

        let after_kit = read_cached_kit_info(&kit_dir).expect("reads merged kit_info");
        assert_eq!(after_kit.kit_version, "1.3.0");
        assert_eq!(after_kit.sha256, kit_art.sha256);
        assert_eq!(
            after_kit.pipeline_script.as_deref(),
            Some("tools/packaging/acnh_build_pipeline.py")
        );

        // 2. build_acnh_kit.py-style runtime_manifest.json (`version`)
        fs::write(
            rt_dir.join(RUNTIME_MANIFEST_FILE),
            r#"{
                "schemaVersion": 1,
                "version": "W.10.4-safe-nolog",
                "titleId": "0005000021AC0001",
                "files": {}
            }"#,
        )
        .unwrap();

        let before_rt =
            read_cached_runtime_info(&rt_dir).expect("reads build_acnh_kit runtime_manifest");
        assert_eq!(before_rt.runtime_version, "W.10.4-safe-nolog");

        let rt_art = KitArtifact {
            file_name: "ACNH_WiiU_Runtime_W.10.4-safe-nolog.zip".into(),
            sha256: "bbf4e234efc83b26990db60ebb5a9b634ec794d13759447a1d59f80d65da1a9d".into(),
            size_bytes: 4_298_178,
            url: None,
            format: Some("zip".into()),
            available: true,
            includes: KitIncludes::default(),
        };
        write_runtime_metadata(&rt_dir, "W.10.4-safe-nolog", &rt_art).unwrap();

        let merged_rt_raw = fs::read_to_string(rt_dir.join(RUNTIME_MANIFEST_FILE)).unwrap();
        let merged_rt_val: serde_json::Value = serde_json::from_str(&merged_rt_raw).unwrap();
        let merged_rt_obj = merged_rt_val.as_object().unwrap();
        assert!(!merged_rt_obj.contains_key("version"));
        assert!(!merged_rt_obj.contains_key("runtimeVersion"));
        assert!(serde_json::from_str::<CachedRuntimeInfo>(&merged_rt_raw).is_ok());

        let after_rt = read_cached_runtime_info(&rt_dir).expect("reads merged runtime_manifest");
        assert_eq!(after_rt.runtime_version, "W.10.4-safe-nolog");
        assert_eq!(after_rt.sha256, rt_art.sha256);

        // 3. Previously polluted files with colliding aliases recover with canonical precedence
        fs::write(
            kit_dir.join(KIT_INFO_FILE),
            r#"{
                "kitVersion": "old-camel",
                "version": "old-ver",
                "kit_version": "canonical-kit",
                "archiveSha256": "1111111111111111111111111111111111111111111111111111111111111111",
                "archive_sha256": "2222222222222222222222222222222222222222222222222222222222222222",
                "sha256": "3333333333333333333333333333333333333333333333333333333333333333",
                "pipelineScript": "old.py",
                "pipeline_script": "canonical.py"
            }"#,
        )
        .unwrap();
        let recovered_kit = read_cached_kit_info(&kit_dir).expect("recovers polluted kit_info");
        assert_eq!(recovered_kit.kit_version, "canonical-kit");
        assert_eq!(
            recovered_kit.sha256,
            "3333333333333333333333333333333333333333333333333333333333333333"
        );
        assert_eq!(recovered_kit.pipeline_script.as_deref(), Some("canonical.py"));

        fs::write(
            rt_dir.join(RUNTIME_MANIFEST_FILE),
            r#"{
                "version": "old-ver",
                "runtimeVersion": "old-camel",
                "runtime_version": "canonical-rt",
                "archiveSha256": "4444444444444444444444444444444444444444444444444444444444444444",
                "archive_sha256": "5555555555555555555555555555555555555555555555555555555555555555"
            }"#,
        )
        .unwrap();
        let recovered_rt =
            read_cached_runtime_info(&rt_dir).expect("recovers polluted runtime_manifest");
        assert_eq!(recovered_rt.runtime_version, "canonical-rt");
        assert_eq!(
            recovered_rt.sha256,
            "5555555555555555555555555555555555555555555555555555555555555555"
        );
    }

    #[test]
    fn honors_available_flag_created_at_alias_and_mirror_priority() {
        let manifest_json = r#"{
            "schemaVersion": 1,
            "kitVersion": "1.3.0",
            "runtimeVersion": "W.10.4-safe-nolog",
            "createdAt": "2026-12-17T08:14:37Z",
            "runtimePack": {
                "fileName": "ACNH_WiiU_Runtime_W.10.4-safe-nolog.zip",
                "sizeBytes": 4298178,
                "sha256": "bbf4e234efc83b26990db60ebb5a9b634ec794d13759447a1d59f80d65da1a9d",
                "url": "https://dl.parhelio.ru/releases/ACNH_WiiU_Runtime_W.10.4-safe-nolog.zip"
            },
            "kits": {
                "macos-arm64": {
                    "available": true,
                    "format": "tar.gz",
                    "fileName": "acnh-builder-kit-macos-arm64.tar.gz",
                    "sizeBytes": 25540867,
                    "sha256": "2611b4c53dbf50561b06829b4ba34733d4949e3455a06dd8f42627ab1df295a2",
                    "url": "https://dl.parhelio.ru/releases/acnh-builder-kit-macos-arm64.tar.gz"
                },
                "windows-x64": {
                    "available": false,
                    "format": "zip",
                    "fileName": "acnh-builder-kit-windows-x64.zip",
                    "sizeBytes": 0,
                    "sha256": "",
                    "url": "https://dl.parhelio.ru/releases/acnh-builder-kit-windows-x64.zip"
                },
                "linux-x64": {
                    "available": true,
                    "format": "tar.gz",
                    "fileName": "acnh-builder-kit-linux-x64.tar.gz",
                    "sizeBytes": 100,
                    "sha256": ""
                }
            }
        }"#;

        let manifest: KitManifest = serde_json::from_str(manifest_json).unwrap();
        assert_eq!(manifest.updated_at.as_deref(), Some("2026-12-17T08:14:37Z"));
        assert!(manifest.runtime_pack.available);
        assert!(manifest.kits["macos-arm64"].available);
        assert!(!manifest.kits["windows-x64"].available);

        // macos-arm64 is available with valid 64-hex sha256
        let mac = select_platform_kit_artifact(&manifest, "macos-arm64").unwrap();
        assert_eq!(mac.file_name, "acnh-builder-kit-macos-arm64.tar.gz");

        // windows-x64 is available=false -> rejected cleanly, listing only available platforms
        let win_err = select_platform_kit_artifact(&manifest, "windows-x64").unwrap_err();
        assert!(win_err.contains("macos-arm64"), "err={win_err}");
        assert!(!win_err.contains("доступны: windows-x64"), "err={win_err}");

        // linux-x64 has available=true but empty sha256 -> rejected cleanly
        let lin_err = select_platform_kit_artifact(&manifest, "linux-x64").unwrap_err();
        assert!(lin_err.contains("SHA-256"), "err={lin_err}");

        // Probed mirrors MUST come before explicit artifact.url and duplicate URLs are skipped
        let mirrors = vec![
            MirrorConfig {
                id: "ru".into(),
                name: "RU".into(),
                region: "RU".into(),
                base_url: "https://parhelio-dl.s3.cloud.ru".into(),
                ping_path: "/ping.txt".into(),
            },
            MirrorConfig {
                id: "global".into(),
                name: "Global".into(),
                region: "Global".into(),
                base_url: "https://dl.parhelio.ru".into(),
                ping_path: "/ping.txt".into(),
            },
        ];
        let urls = build_artifact_candidate_urls(&mirrors, mac).unwrap();
        assert_eq!(
            urls,
            vec![
                (
                    "ru".to_string(),
                    "https://parhelio-dl.s3.cloud.ru/releases/acnh-builder-kit-macos-arm64.tar.gz"
                        .to_string()
                ),
                (
                    "global".to_string(),
                    "https://dl.parhelio.ru/releases/acnh-builder-kit-macos-arm64.tar.gz"
                        .to_string()
                ),
            ]
        );

        // Distinct explicit HTTPS fallback URL is appended LAST
        let mut custom_art = mac.clone();
        custom_art.url = Some("https://cdn.example.org/custom/kit.tar.gz".into());
        let urls_with_fallback = build_artifact_candidate_urls(&mirrors, &custom_art).unwrap();
        assert_eq!(urls_with_fallback.len(), 3);
        assert_eq!(urls_with_fallback[0].0, "ru");
        assert_eq!(urls_with_fallback[1].0, "global");
        assert_eq!(urls_with_fallback[2].0, "direct");
        assert_eq!(
            urls_with_fallback[2].1,
            "https://cdn.example.org/custom/kit.tar.gz"
        );
    }

    #[test]
    fn formats_runtime_ui_label_without_internal_nolog_tag() {
        assert_eq!(format_runtime_ui_label("W.10.4-safe-nolog"), "Wii U Runtime");
        assert_eq!(format_runtime_ui_label("W.10.3-safe-nolog"), "Wii U Runtime");
        assert_eq!(format_runtime_ui_label(""), "Wii U Runtime");
        assert_eq!(format_runtime_ui_label("1.4.0"), "Wii U Runtime v1.4.0");
    }

    #[test]
    fn artifact_request_url_appends_sha_query_and_respects_existing_query() {
        let sha = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
        assert_eq!(
            artifact_request_url("https://dl.parhelio.ru/releases/kit.tar.gz", sha),
            format!("https://dl.parhelio.ru/releases/kit.tar.gz?sha={sha}")
        );
        assert_eq!(
            artifact_request_url("https://dl.parhelio.ru/releases/kit.tar.gz?v=1", sha),
            format!("https://dl.parhelio.ru/releases/kit.tar.gz?v=1&sha={sha}")
        );
        let already = format!("https://dl.parhelio.ru/releases/kit.tar.gz?sha={sha}");
        assert_eq!(artifact_request_url(&already, sha), already);
    }

    #[test]
    fn kit_includes_cache_validation_native_tools_and_hardlink_guards() {
        let tmp = TempDir::new().unwrap();
        let kit_dir = tmp.path().join("kit");
        fs::create_dir_all(kit_dir.join("bin")).unwrap();
        fs::write(kit_dir.join("pipeline.py"), "print('ok')\n").unwrap();

        let sha = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let mut art = KitArtifact {
            file_name: "kit.tar.gz".into(),
            sha256: sha.into(),
            size_bytes: 100,
            url: None,
            format: Some("tar.gz".into()),
            available: true,
            includes: KitIncludes {
                python: true,
                devkitpro: true,
                ffmpeg: false,
            },
        };
        write_kit_metadata(&kit_dir, "2.0.0", "macos-arm64", &art).unwrap();

        // Missing native tools -> cache invalid!
        assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));

        // Create all 4 required native tools with executable bit on Unix.
        for rel in REQUIRED_KIT_NATIVE_TOOLS {
            let p = kit_dir.join(rel);
            fs::write(&p, b"#!/bin/sh\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }

        // Still invalid because manifest says includes.python=true and no bundled python exists!
        assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));

        // Add bundled python under python/install/... (executable!) -> cache now valid!
        #[cfg(target_os = "windows")]
        let py_rel = "python/install/python.exe";
        #[cfg(not(target_os = "windows"))]
        let py_rel = "python/install/bin/python3";
        let py_path = kit_dir.join(py_rel);
        fs::create_dir_all(py_path.parent().unwrap()).unwrap();
        fs::write(&py_path, b"#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Non-executable python must be ignored!
            fs::set_permissions(&py_path, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(locate_bundled_python_bin(&kit_dir).is_none());
            fs::set_permissions(&py_path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(locate_bundled_python_bin(&kit_dir), Some(py_path.clone()));
        assert!(is_bundled_python(&kit_dir, &py_path));
        assert!(is_kit_cache_valid(&kit_dir, "2.0.0", &art));

        // Removing one native tool (simulating AV quarantine) invalidates cache immediately.
        fs::remove_file(kit_dir.join(REQUIRED_KIT_NATIVE_TOOLS[0])).unwrap();
        assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));

        // WindowsApps stub detection normalizes forward slashes too.
        assert!(is_windows_store_python_stub(Path::new(
            "C:/Users/Test/AppData/Local/Microsoft/WindowsApps/python3.exe"
        )));
        assert!(is_windows_store_python_stub(Path::new(
            r"C:\Users\Test\AppData\Local\Microsoft\WindowsApps\python.exe"
        )));

        // Local kit directory containing a comma is rejected.
        let bad_local = tmp.path().join("kit,bad");
        fs::create_dir_all(&bad_local).unwrap();
        assert!(resolve_local_kit_dir(&bad_local, None).is_err());

        // Tar archive with dangling hardlink target must fail loudly.
        let dangling_tar = tmp.path().join("dangling_hl.tar");
        {
            let f = File::create(&dangling_tar).unwrap();
            let mut builder = tar::Builder::new(f);
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Link);
            header.set_size(0);
            header.set_mode(0o644);
            builder
                .append_link(&mut header, "bin/alias", "bin/does_not_exist")
                .unwrap();
            builder.finish().unwrap();
        }
        let hl_dest = tmp.path().join("hl_out");
        let cancel = AtomicBool::new(false);
        let hl_err = extract_archive_safe(&dangling_tar, &hl_dest, Some("tar"), None, &cancel)
            .unwrap_err();
        assert!(hl_err.contains("жёсткой ссылки"), "hl_err={hl_err}");

        art.includes.python = false;
        assert!(!art.includes.python);

        // Re-create the deleted native tool and verify ffmpeg/ffprobe cache validation.
        {
            let restored = kit_dir.join(REQUIRED_KIT_NATIVE_TOOLS[0]);
            fs::write(&restored, b"#!/bin/sh\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&restored, fs::Permissions::from_mode(0o755)).unwrap();
            }
            assert!(is_kit_cache_valid(&kit_dir, "2.0.0", &art));

            // Enabling includes.ffmpeg requires non-empty executable bin/ffmpeg & bin/ffprobe.
            art.includes.ffmpeg = true;
            assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));

            for rel in REQUIRED_KIT_FFMPEG_TOOLS {
                let p = kit_dir.join(rel);
                fs::write(&p, b"#!/bin/sh\n").unwrap();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    // Non-executable ffmpeg/ffprobe must be rejected on Unix.
                    fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
                }
            }
            #[cfg(unix)]
            assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));

            #[cfg(unix)]
            for rel in REQUIRED_KIT_FFMPEG_TOOLS {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(kit_dir.join(rel), fs::Permissions::from_mode(0o755)).unwrap();
            }
            assert!(is_kit_cache_valid(&kit_dir, "2.0.0", &art));

            // 0-byte ffprobe (simulating truncated/quarantined stub) invalidates cache.
            fs::write(kit_dir.join(REQUIRED_KIT_FFMPEG_TOOLS[1]), b"").unwrap();
            assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));

            // Restore ffprobe and verify kit_info.json includes.ffmpeg=true also enforces check
            // even when artifact.includes.ffmpeg is false.
            fs::write(kit_dir.join(REQUIRED_KIT_FFMPEG_TOOLS[1]), b"#!/bin/sh\n").unwrap();
            write_kit_metadata(&kit_dir, "2.0.0", "macos-arm64", &art).unwrap();
            art.includes.ffmpeg = false;
            assert!(is_kit_cache_valid(&kit_dir, "2.0.0", &art));
            fs::remove_file(kit_dir.join(REQUIRED_KIT_FFMPEG_TOOLS[0])).unwrap();
            assert!(!is_kit_cache_valid(&kit_dir, "2.0.0", &art));
        }

        // Sweep stale .kit.old-*, .staging-*, runtime/.staging-*, and runtime/.*.old-* dirs.
        {
            let ws_sweep = tmp.path().join("sweep_ws");
            fs::create_dir_all(ws_sweep.join(".kit.old-1234")).unwrap();
            fs::create_dir_all(ws_sweep.join(".staging-kit-5678")).unwrap();
            fs::create_dir_all(ws_sweep.join("kit")).unwrap();
            fs::create_dir_all(ws_sweep.join("runtime/.staging-runtime-9999")).unwrap();
            fs::create_dir_all(ws_sweep.join("runtime/.1.5.0.old-8888")).unwrap();
            fs::create_dir_all(ws_sweep.join("runtime/1.5.1")).unwrap();

            sweep_stale_workspace_staging_dirs(&ws_sweep);
            assert!(!ws_sweep.join(".kit.old-1234").exists());
            assert!(!ws_sweep.join(".staging-kit-5678").exists());
            assert!(ws_sweep.join("kit").is_dir());
            assert!(!ws_sweep.join("runtime/.staging-runtime-9999").exists());
            assert!(!ws_sweep.join("runtime/.1.5.0.old-8888").exists());
            assert!(ws_sweep.join("runtime/1.5.1").is_dir());
        }

        // Verify real verify_python_runtime preflight probe behavior on executable scripts.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let ok_py = tmp.path().join("mock_ok_python");
            fs::write(&ok_py, "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(&ok_py, fs::Permissions::from_mode(0o755)).unwrap();
            verify_python_runtime(&ok_py).expect("mock python exiting 0 must pass preflight");

            let bad_py = tmp.path().join("mock_bad_python");
            fs::write(
                &bad_py,
                "#!/bin/sh\necho 'ModuleNotFoundError: No module named unicorn' >&2\nexit 1\n",
            )
            .unwrap();
            fs::set_permissions(&bad_py, fs::Permissions::from_mode(0o755)).unwrap();
            let err = verify_python_runtime(&bad_py).unwrap_err();
            assert!(err.contains("unicorn"), "unexpected preflight err: {err}");
        }
    }

    #[tokio::test]
    async fn manifest_fetch_and_retry_sleep_honor_cancellation_promptly() {
        assert!(should_demote_status(reqwest::StatusCode::NOT_FOUND));
        assert!(should_demote_status(reqwest::StatusCode::GONE));
        assert!(should_demote_status(reqwest::StatusCode::INTERNAL_SERVER_ERROR));
        assert!(should_demote_status(reqwest::StatusCode::BAD_GATEWAY));
        assert!(should_demote_status(reqwest::StatusCode::SERVICE_UNAVAILABLE));
        assert!(!should_demote_status(reqwest::StatusCode::OK));
        assert!(!should_demote_status(reqwest::StatusCode::TOO_MANY_REQUESTS));

        let pre_cancelled = AtomicBool::new(true);
        let t0 = Instant::now();
        let err = fetch_kit_manifest_cancellable(DEFAULT_KIT_MANIFEST_FILE, &pre_cancelled)
            .await
            .unwrap_err();
        assert!(err.contains("(cancelled)"), "err={err}");
        assert!(t0.elapsed() < Duration::from_millis(200));

        let mid_cancel = Arc::new(AtomicBool::new(false));
        let trigger = Arc::clone(&mid_cancel);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(60)).await;
            trigger.store(true, Ordering::SeqCst);
        });
        let t1 = Instant::now();
        let sleep_err = sleep_cancellable(Duration::from_secs(10), &mid_cancel)
            .await
            .unwrap_err();
        assert!(sleep_err.contains("(cancelled)"), "sleep_err={sleep_err}");
        assert!(
            t1.elapsed() < Duration::from_secs(1),
            "cancellable sleep took too long: {:?}",
            t1.elapsed()
        );
    }
}
