pub mod games;
pub mod inputs;
pub mod patch;
pub mod wuhb;
pub mod wup_pack;

use crate::drives::available_space_for_path;
use anyhow::{anyhow, bail, ensure, Context, Result};
use inputs::{open_virtual_source, parse_user_keys, InputKind, OpenOptions, UserKeys, VirtualSource};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

// ============================================================================
// Shared Atomic I/O, Windows Retries, Overlap Safety & Cross-Process Locking
// ============================================================================

const TRANSIENT_IO_MAX_ATTEMPTS: usize = 10;
static ATOMIC_SEQ: AtomicU64 = AtomicU64::new(1);
static ACTIVE_BUILD_MUTEX: Mutex<()> = Mutex::new(());

fn is_transient_io_error(err: &std::io::Error) -> bool {
    if err.kind() == ErrorKind::PermissionDenied {
        return true;
    }
    #[cfg(target_os = "windows")]
    if let Some(code) = err.raw_os_error() {
        // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32),
        // ERROR_LOCK_VIOLATION (33), ERROR_USER_MAPPED_FILE (1224)
        if matches!(code, 5 | 32 | 33 | 1224) {
            return true;
        }
    }
    false
}

/// Retries transient filesystem errors (e.g. Windows Defender / Search Indexer sharing
/// violations and permission locks) up to 10 attempts with capped exponential backoff
/// (`25ms..=500ms`), respecting cancellation.
pub(crate) fn retry_transient_io<T, F>(
    cancel: Option<&AtomicBool>,
    mut op: F,
) -> std::io::Result<T>
where
    F: FnMut() -> std::io::Result<T>,
{
    for attempt in 0..TRANSIENT_IO_MAX_ATTEMPTS {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(std::io::Error::new(
                ErrorKind::Interrupted,
                "Operation cancelled (cancelled)",
            ));
        }
        match op() {
            Ok(val) => return Ok(val),
            Err(err) => {
                if attempt + 1 < TRANSIENT_IO_MAX_ATTEMPTS && is_transient_io_error(&err) {
                    let delay_ms = (25u64 << attempt.min(5)).min(500);
                    let mut slept = 0u64;
                    while slept < delay_ms {
                        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                            return Err(std::io::Error::new(
                                ErrorKind::Interrupted,
                                "Operation cancelled (cancelled)",
                            ));
                        }
                        let slice = (delay_ms - slept).min(25);
                        std::thread::sleep(Duration::from_millis(slice));
                        slept += slice;
                    }
                    continue;
                }
                return Err(err);
            }
        }
    }
    unreachable!("TRANSIENT_IO_MAX_ATTEMPTS >= 1")
}

/// Recursively clears read-only attributes on a file or directory tree without following symlinks.
pub(crate) fn clear_readonly_tree(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_symlink() {
        return;
    }
    let mut perms = meta.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = perms.mode();
        let need = if meta.file_type().is_dir() { 0o700 } else { 0o200 };
        if (mode & need) != need {
            perms.set_mode(mode | need);
            let _ = fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    {
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
    if meta.file_type().is_dir() {
        if let Ok(rd) = fs::read_dir(path) {
            for entry in rd.flatten() {
                clear_readonly_tree(&entry.path());
            }
        }
    }
}

/// Removes an existing file, symlink, or directory tree with read-only clearing and transient retries.
pub(crate) fn remove_existing_entry(path: &Path, cancel: Option<&AtomicBool>) -> Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(anyhow!(
                "Failed inspecting existing path {}: {e}",
                path.display()
            ));
        }
    };

    if meta.file_type().is_symlink() {
        match retry_transient_io(cancel, || fs::remove_file(path)) {
            Ok(()) => Ok(()),
            Err(file_err) => retry_transient_io(cancel, || fs::remove_dir(path))
                .map_err(|_| anyhow!("Failed removing symlink {}: {file_err}", path.display())),
        }
    } else if meta.file_type().is_dir() {
        clear_readonly_tree(path);
        retry_transient_io(cancel, || {
            clear_readonly_tree(path);
            fs::remove_dir_all(path)
        })
        .with_context(|| format!("Failed removing directory {}", path.display()))
    } else {
        clear_readonly_tree(path);
        retry_transient_io(cancel, || {
            clear_readonly_tree(path);
            fs::remove_file(path)
        })
        .with_context(|| format!("Failed removing file {}", path.display()))
    }
}

pub(crate) fn unique_backup_path(target: &Path) -> PathBuf {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let pid = std::process::id();
    let seq = ATOMIC_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = OsString::from(".old-");
    name.push(pid.to_string());
    name.push("-");
    name.push(seq.to_string());
    parent.join(name)
}

/// Atomically replaces `target` with `staging` (which must reside on the same filesystem):
/// backs up any existing target to a unique `.old-<pid>-<seq>` sibling, renames `staging -> target`,
/// rolls back the backup if rename fails, then removes the backup with transient retries.
pub(crate) fn atomic_replace_file(
    staging: &Path,
    target: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    let backup = match fs::symlink_metadata(target) {
        Ok(meta) => {
            if meta.file_type().is_dir() && !meta.file_type().is_symlink() {
                bail!(
                    "Cannot replace existing directory '{}' with file",
                    target.display()
                );
            }
            let bak = unique_backup_path(target);
            clear_readonly_tree(target);
            retry_transient_io(cancel, || fs::rename(target, &bak)).with_context(|| {
                format!("Failed to stage backup for existing {}", target.display())
            })?;
            Some(bak)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => {
            return Err(anyhow!(
                "Failed inspecting destination {}: {e}",
                target.display()
            ));
        }
    };

    if let Err(err) = retry_transient_io(cancel, || fs::rename(staging, target)) {
        if let Some(ref bak) = backup {
            let _ = retry_transient_io(None, || fs::rename(bak, target));
        }
        return Err(err)
            .with_context(|| format!("Failed to atomically replace {}", target.display()));
    }

    if let Some(ref bak) = backup {
        let _ = remove_existing_entry(bak, None);
    }
    Ok(())
}

fn resolve_canonical_path(path: &Path) -> Result<PathBuf> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .context("Failed to resolve current directory")?
            .join(path)
    };

    if let Ok(canon) = fs::canonicalize(&abs) {
        return Ok(canon);
    }

    if let Ok(meta) = fs::symlink_metadata(&abs) {
        if meta.file_type().is_symlink() {
            bail!("Destination path is a broken symlink: {}", path.display());
        }
    }

    let mut tail: Vec<Component<'_>> = Vec::new();
    let mut cur: &Path = &abs;
    let canon_ancestor = loop {
        if let Ok(canon) = fs::canonicalize(cur) {
            break canon;
        }
        let Some(parent) = cur.parent() else {
            bail!(
                "Failed to resolve existing ancestor for path {}",
                path.display()
            );
        };
        if parent == cur {
            bail!(
                "Failed to resolve existing ancestor for path {}",
                path.display()
            );
        }
        if let Some(comp) = cur.components().next_back() {
            tail.push(comp);
        }
        cur = parent;
    };

    let mut resolved = canon_ancestor;
    for comp in tail.into_iter().rev() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            Component::Normal(seg) => {
                resolved.push(seg);
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            _ => {}
        }
    }

    Ok(resolved)
}

/// Ensures `src` and `dst` are neither identical nor nested inside each other (resolving symlinks
/// and non-existent trailing path components).
pub(crate) fn ensure_non_overlapping_dirs(
    src: &Path,
    dst: &Path,
    src_label: &str,
    dst_label: &str,
) -> Result<()> {
    let c_src = fs::canonicalize(src)
        .with_context(|| format!("Failed to resolve {src_label} path ({})", src.display()))?;
    let c_dst = resolve_canonical_path(dst)?;

    if c_dst == c_src || c_dst.starts_with(&c_src) || c_src.starts_with(&c_dst) {
        bail!(
            "{src_label} ({}) and {dst_label} ({}) must not be identical or nested inside each other",
            src.display(),
            dst.display()
        );
    }
    Ok(())
}

/// Temporary directory whose `Drop` clears read-only attributes and retries transient Windows I/O locks.
pub(crate) struct ResilientTempDir {
    path: Option<PathBuf>,
}

impl ResilientTempDir {
    pub(crate) fn new(prefix: &str) -> Result<Self> {
        let dir = tempfile::Builder::new()
            .prefix(prefix)
            .tempdir()
            .context("Failed to create temporary build workspace")?;
        Ok(Self {
            path: Some(dir.keep()),
        })
    }

    pub(crate) fn path(&self) -> &Path {
        self.path.as_deref().expect("ResilientTempDir active")
    }
}

impl Drop for ResilientTempDir {
    fn drop(&mut self) {
        if let Some(p) = self.path.take() {
            clear_readonly_tree(&p);
            let _ = retry_transient_io(None, || {
                clear_readonly_tree(&p);
                fs::remove_dir_all(&p)
            });
        }
    }
}

/// Temporary file guard whose `Drop` clears read-only attributes and retries transient Windows I/O locks.
pub(crate) struct ResilientTempFile {
    path: Option<PathBuf>,
}

impl ResilientTempFile {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    pub(crate) fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for ResilientTempFile {
    fn drop(&mut self) {
        if let Some(p) = self.path.take() {
            clear_readonly_tree(&p);
            let _ = retry_transient_io(None, || {
                clear_readonly_tree(&p);
                fs::remove_file(&p)
            });
        }
    }
}

/// Returns the local Parhelio BYOA cache/state root directory.
/// Falls back to a UID-scoped `0o700` directory under `/var/tmp/parhelio-byoa-<uid>` on Unix
/// when `dirs::cache_dir()` is unavailable.
pub(crate) fn byoa_state_dir() -> Result<PathBuf> {
    if let Some(base) = dirs::cache_dir() {
        let dir = base.join("parhelio-byoa");
        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create BYOA cache directory {}", dir.display()))?;
        return Ok(dir);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        extern "C" {
            fn geteuid() -> u32;
        }
        let uid = unsafe { geteuid() };
        let dir = PathBuf::from(format!("/var/tmp/parhelio-byoa-{uid}"));
        match fs::symlink_metadata(&dir) {
            Ok(meta) => {
                ensure!(
                    meta.file_type().is_dir() && !meta.file_type().is_symlink(),
                    "BYOA cache path {} is not a real directory",
                    dir.display()
                );
                ensure!(
                    meta.uid() == uid,
                    "BYOA cache directory {} is not owned by current user (uid={uid})",
                    dir.display()
                );
                if (meta.permissions().mode() & 0o777) != 0o700 {
                    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let mut builder = fs::DirBuilder::new();
                builder.recursive(true).mode(0o700);
                builder.create(&dir).with_context(|| {
                    format!("Failed to create BYOA cache directory {}", dir.display())
                })?;
                let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
            }
            Err(e) => {
                return Err(anyhow!(
                    "Failed inspecting BYOA cache directory {}: {e}",
                    dir.display()
                ));
            }
        }
        Ok(dir)
    }

    #[cfg(not(unix))]
    {
        let dir = std::env::temp_dir().join("parhelio-byoa");
        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create BYOA cache directory {}", dir.display()))?;
        Ok(dir)
    }
}

fn parse_lock_pid(content: &str) -> Option<u32> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("pid=") {
            if let Ok(pid) = rest.trim().parse::<u32>() {
                return Some(pid);
            }
        }
    }
    content.trim().parse::<u32>().ok()
}

fn is_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    let mut sys = System::new();
    let target = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[target]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(target).is_some()
}

fn lockfile_is_fresh(lock_path: &Path) -> bool {
    fs::metadata(lock_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|mt| SystemTime::now().duration_since(mt).ok())
        .is_some_and(|age| age < Duration::from_secs(5))
}

/// Cross-process PID lockfile guard with dead-process stale lock recovery and retry cleanup.
pub(crate) struct PidLockGuard {
    path: PathBuf,
}

impl PidLockGuard {
    fn try_create(lock_path: &Path) -> std::io::Result<Self> {
        if let Some(parent) = lock_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(lock_path)?;
        let my_pid = std::process::id();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(f, "pid={my_pid}\ntimestamp={ts}");
        let _ = f.sync_all();
        Ok(Self {
            path: lock_path.to_path_buf(),
        })
    }

    pub(crate) fn acquire_or_fail(lock_path: &Path, label: &str) -> Result<Self> {
        for _ in 0..3 {
            match Self::try_create(lock_path) {
                Ok(guard) => return Ok(guard),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let content = fs::read_to_string(lock_path).unwrap_or_default();
                    if let Some(owner_pid) = parse_lock_pid(&content) {
                        if is_process_alive(owner_pid) {
                            bail!(
                                "{label} is already running in another process (PID {owner_pid}, lock: {}). Wait for it to finish.",
                                lock_path.display()
                            );
                        }
                    } else if lockfile_is_fresh(lock_path) {
                        bail!(
                            "{label} is already running in another process (lock: {}). Wait for it to finish.",
                            lock_path.display()
                        );
                    }
                    let _ = retry_transient_io(None, || fs::remove_file(lock_path));
                }
                Err(e) => {
                    return Err(anyhow!(
                        "Failed to create {label} lockfile {}: {e}",
                        lock_path.display()
                    ));
                }
            }
        }
        bail!(
            "Failed to acquire {label} lockfile {} after repeated attempts",
            lock_path.display()
        )
    }

    pub(crate) fn acquire_waiting(
        lock_path: &Path,
        cancel: &AtomicBool,
        label: &str,
    ) -> Result<Self> {
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("{label} cancelled by user (cancelled)");
            }
            match Self::try_create(lock_path) {
                Ok(guard) => return Ok(guard),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let content = fs::read_to_string(lock_path).unwrap_or_default();
                    let active = match parse_lock_pid(&content) {
                        Some(owner_pid) => is_process_alive(owner_pid),
                        None => lockfile_is_fresh(lock_path),
                    };
                    if !active {
                        let _ = retry_transient_io(Some(cancel), || fs::remove_file(lock_path));
                        continue;
                    }
                    if Instant::now() >= deadline {
                        bail!(
                            "Timed out waiting for {label} lockfile {}",
                            lock_path.display()
                        );
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    return Err(anyhow!(
                        "Failed to create {label} lockfile {}: {e}",
                        lock_path.display()
                    ));
                }
            }
        }
    }
}

impl Drop for PidLockGuard {
    fn drop(&mut self) {
        clear_readonly_tree(&self.path);
        let _ = retry_transient_io(None, || fs::remove_file(&self.path));
    }
}

fn existing_ancestor(path: &Path) -> PathBuf {
    let mut cur = path.to_path_buf();
    while !cur.exists() {
        if !cur.pop() {
            break;
        }
    }
    if cur.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        cur
    }
}

#[cfg(any(not(unix), test))]
fn strip_windows_verbatim_str(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case(r"\\?\UNC\") {
        format!(r"\\{}", &trimmed[8..])
    } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(any(not(unix), test))]
fn normalize_windows_path_parts(raw: &str) -> (bool, Vec<String>) {
    let stripped = strip_windows_verbatim_str(raw);
    let is_unc = stripped.starts_with(r"\\") || stripped.starts_with("//");
    let parts = stripped
        .split(['\\', '/'])
        .filter(|seg| !seg.is_empty())
        .map(|seg| seg.to_ascii_lowercase())
        .collect();
    (is_unc, parts)
}

#[cfg(any(not(unix), test))]
fn windows_mount_match_depth(resolved: &str, mount: &str) -> Option<usize> {
    let (res_unc, res_parts) = normalize_windows_path_parts(resolved);
    let (mnt_unc, mnt_parts) = normalize_windows_path_parts(mount);
    if res_unc != mnt_unc || mnt_parts.is_empty() || res_parts.len() < mnt_parts.len() {
        return None;
    }
    if res_parts[..mnt_parts.len()] == mnt_parts[..] {
        Some(mnt_parts.len())
    } else {
        None
    }
}

#[cfg(any(not(unix), test))]
fn windows_fallback_volume_key(raw: &str) -> Option<String> {
    let (is_unc, parts) = normalize_windows_path_parts(raw);
    if is_unc {
        if parts.len() >= 2 {
            return Some(format!("unc://{}/{}", parts[0], parts[1]));
        }
        return None;
    }
    let first = parts.first()?;
    let bytes = first.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(format!("drive:{first}"));
    }
    None
}

#[cfg(any(not(unix), test))]
fn windows_paths_on_same_volume(a: &str, b: &str, mounts: &[&str]) -> bool {
    let best_mount = |p: &str| -> Option<String> {
        let mut best: Option<(usize, String)> = None;
        for &mount in mounts {
            if let Some(depth) = windows_mount_match_depth(p, mount) {
                if best.as_ref().is_none_or(|(best_depth, _)| depth > *best_depth) {
                    let (is_unc, parts) = normalize_windows_path_parts(mount);
                    let key = if is_unc {
                        format!("unc://{}", parts.join("/"))
                    } else {
                        format!("mount:{}", parts.join("/"))
                    };
                    best = Some((depth, key));
                }
            }
        }
        best.map(|(_, key)| key)
    };

    match (best_mount(a), best_mount(b)) {
        (Some(ma), Some(mb)) => ma == mb,
        (None, None) => match (windows_fallback_volume_key(a), windows_fallback_volume_key(b)) {
            (Some(ka), Some(kb)) => ka == kb,
            _ => false,
        },
        _ => false,
    }
}

fn paths_on_same_volume(a: &Path, b: &Path) -> bool {
    let anc_a = existing_ancestor(a);
    let anc_b = existing_ancestor(b);

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (fs::metadata(&anc_a), fs::metadata(&anc_b)) {
            (Ok(ma), Ok(mb)) => ma.dev() == mb.dev(),
            _ => false,
        }
    }

    #[cfg(not(unix))]
    {
        let canon_a = fs::canonicalize(&anc_a).unwrap_or(anc_a);
        let canon_b = fs::canonicalize(&anc_b).unwrap_or(anc_b);
        let disks = sysinfo::Disks::new_with_refreshed_list();
        let mount_strings: Vec<String> = disks
            .list()
            .iter()
            .map(|disk| {
                let mp = fs::canonicalize(disk.mount_point())
                    .unwrap_or_else(|_| disk.mount_point().to_path_buf());
                mp.to_string_lossy().into_owned()
            })
            .collect();
        let mount_refs: Vec<&str> = mount_strings.iter().map(String::as_str).collect();
        windows_paths_on_same_volume(
            &canon_a.to_string_lossy(),
            &canon_b.to_string_lossy(),
            &mount_refs,
        )
    }
}

/// Supported local build output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    /// Aroma Wii U Homebrew Bundle (`.wuhb`)
    Wuhb,
    /// Encrypted WUP Installer GX2 folder (`title.tmd`, `title.tik`, `title.cert`, `*.app`, `*.h3`)
    Wup,
    /// Decrypted Loadiine / Cemu title folder (`code/`, `content/`, `meta/`)
    Decrypted,
}

impl OutputFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            OutputFormat::Wuhb => "wuhb",
            OutputFormat::Wup => "wup",
            OutputFormat::Decrypted => "decrypted",
        }
    }
}

/// High-level inspection status for a user-supplied input file or folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InspectionStatus {
    /// Legal user copy verified and ready for 1-click build.
    Ready,
    /// Valid primary copy detected, but a secondary input is required (e.g. Update v688 or optional RPX).
    NeedsExtraInput,
    /// Game detected, but version/edition does not match the port requirement.
    VersionMismatch,
    /// Game detected, but required files are missing or corrupt.
    Incomplete,
    /// Encrypted Wii U format (retail WUP / WUD / WUX) requiring user-supplied Wii U Common Key / `keys.txt` / `otp.bin`.
    NeedsCommonKey,
    /// Legal user copy verified, but automated local build is blocked by proprietary SDK/legal constraints.
    BlockedByProprietarySdk,
    /// Input does not match any supported BYOA game.
    Unsupported,
}

/// Static metadata describing a registered BYOA game builder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ByoaGameInfo {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub subtitle: String,
    pub port_version: String,
    pub title_id: String,
    pub accent_hex: String,
    pub supported_outputs: Vec<OutputFormat>,
    pub build_available: bool,
    pub legal_source_hint: String,
    pub accepted_formats_hint: String,
    pub needs_secondary_input: bool,
    pub secondary_input_hint: Option<String>,
    pub default_wuhb_filename: Option<String>,
    pub default_wup_folder_name: Option<String>,
    pub default_decrypted_folder_name: Option<String>,
    pub legal_blockers: Vec<String>,
}

/// Result of inspecting any user-supplied file or folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputInspection {
    pub input_path: String,
    pub input_kind: InputKind,
    pub matched_game_id: Option<String>,
    pub matched_game_title: Option<String>,
    pub detected_version: Option<String>,
    pub detected_region: Option<String>,
    pub status: InspectionStatus,
    pub compatible: bool,
    pub build_available: bool,
    pub verified_sha256: Option<String>,
    pub message: String,
    pub fix_hint: Option<String>,
    pub warnings: Vec<String>,
    pub legal_blockers: Vec<String>,
    pub supported_outputs: Vec<OutputFormat>,
    pub estimated_output_bytes: Option<u64>,
    pub needs_patch_pack: bool,
    pub patch_pack_name: Option<String>,
    pub patch_pack_size_bytes: Option<u64>,
    pub extra_details: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectRequest {
    pub input_path: String,
    #[serde(default)]
    pub extra_input_paths: Vec<String>,
    #[serde(default)]
    pub preferred_game_id: Option<String>,
    #[serde(default)]
    pub strict_game_id: bool,
    #[serde(default)]
    pub wiiu_common_key_hex: Option<String>,
    #[serde(default)]
    pub keys_path: Option<String>,
    #[serde(default)]
    pub output_format: Option<OutputFormat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    pub game_id: String,
    pub input_path: String,
    #[serde(default)]
    pub extra_input_paths: Vec<String>,
    pub output_format: OutputFormat,
    /// `"sd_auto"` | `"folder"` | `"decrypt"`
    pub target_mode: String,
    pub target_path: String,
    #[serde(default)]
    pub patch_pack_path: Option<String>,
    #[serde(default)]
    pub wiiu_common_key_hex: Option<String>,
    #[serde(default)]
    pub keys_path: Option<String>,
    /// Explicit opt-in to build a zero-key test WUP when no Wii U Common Key is supplied.
    /// Defaults to `false` so WUP builds never silently produce uninstallable zero-key tickets.
    #[serde(default)]
    pub allow_zero_common_key: bool,
}

/// Live progress payload emitted via callback (and forwarded to Tauri `"byoa-progress"` in GUI mode).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildProgress {
    pub game_id: String,
    /// `"inspecting"` | `"downloading_patch"` | `"extracting"` | `"converting"` | `"patching"`
    /// | `"packing_wuhb"` | `"packing_wup"` | `"copying"` | `"verifying"` | `"done"` | `"cancelled"` | `"error"`
    pub phase: String,
    pub percent: f64,
    pub current_step: usize,
    pub total_steps: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub current_file: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildResult {
    pub game_id: String,
    pub output_format: OutputFormat,
    pub destination_path: String,
    pub bytes_written: u64,
    pub files_written: usize,
    pub elapsed_ms: u64,
    pub verified_sha256: Option<String>,
    pub warnings: Vec<String>,
    pub summary: String,
}

/// Artifact produced by a game builder's `build()` implementation.
#[derive(Debug, Clone)]
pub struct BuiltArtifact {
    /// Final written path (file for `.wuhb`, directory for WUP / Decrypted)
    pub path: PathBuf,
    pub bytes_written: u64,
    pub files_written: usize,
    pub verified_sha256: Option<String>,
    pub warnings: Vec<String>,
    pub summary: String,
}

pub struct InspectContext<'a> {
    pub extra_sources: &'a [Arc<dyn VirtualSource>],
    pub extra_paths: &'a [PathBuf],
    pub user_keys: &'a UserKeys,
    pub output_format: Option<OutputFormat>,
}

pub struct BuildContext<'a> {
    /// Temporary scratch directory automatically cleaned up on drop.
    pub work_dir: &'a Path,
    /// Exact resolved final destination path:
    /// - `OutputFormat::Wuhb`: `.wuhb` file path (e.g. `sd:/wiiu/apps/Minecraft.WiiU.wuhb`)
    /// - `OutputFormat::Wup`: WUP folder path (e.g. `sd:/install/Minecraft_WiiU`)
    /// - `OutputFormat::Decrypted`: decrypted title folder path (e.g. `<folder>/Minecraft_WiiU-Decrypted`)
    pub destination_path: &'a Path,
    pub extra_sources: &'a [Arc<dyn VirtualSource>],
    pub extra_paths: &'a [PathBuf],
    pub patch_pack_override: Option<&'a Path>,
    pub user_keys: &'a UserKeys,
    pub allow_zero_common_key: bool,
    pub cancel: Arc<AtomicBool>,
    pub progress: &'a (dyn Fn(BuildProgress) + Send + Sync),
}

impl BuildContext<'_> {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn check_cancelled(&self) -> Result<()> {
        if self.is_cancelled() {
            bail!("Build cancelled by user (cancelled)");
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn emit(
        &self,
        game_id: &str,
        phase: &str,
        percent: f64,
        current_step: usize,
        total_steps: usize,
        bytes_done: u64,
        bytes_total: u64,
        current_file: impl Into<String>,
        message: impl Into<String>,
    ) {
        (self.progress)(BuildProgress {
            game_id: game_id.to_string(),
            phase: phase.to_string(),
            percent: percent.clamp(0.0, 100.0),
            current_step,
            total_steps,
            bytes_done,
            bytes_total,
            current_file: current_file.into(),
            message: message.into(),
        });
    }
}

/// Core trait implemented by every BYOA game port builder.
/// Strictly Tauri-independent so the exact same implementation powers both
/// Parhelio Launcher GUI and standalone zero-dependency per-game CLI binaries.
pub trait ByoaBuilder: Send + Sync {
    fn info(&self) -> ByoaGameInfo;

    /// Fast probe on an opened `VirtualSource`.
    /// Return `Ok(None)` if this input definitely belongs to a different game.
    /// Return `Ok(Some(inspection))` if recognized (even if wrong version, incomplete, or blocked).
    fn inspect(
        &self,
        source: Arc<dyn VirtualSource>,
        ctx: &InspectContext<'_>,
    ) -> Result<Option<InputInspection>>;

    /// Execute the legal local BYOA build from the user's verified `source`,
    /// writing the requested `OutputFormat` to `ctx.destination_path`.
    fn build(
        &self,
        source: Arc<dyn VirtualSource>,
        format: OutputFormat,
        ctx: &BuildContext<'_>,
    ) -> Result<BuiltArtifact>;

    /// Optional format-specific output size estimate in bytes (used for accurate preflight disk checks).
    fn estimated_output_bytes_for_format(&self, _format: OutputFormat) -> Option<u64> {
        None
    }

    /// Optional format-specific patch pack spec (used to check whether the pack is already cached on disk
    /// before preflight disk-space validation).
    fn patch_pack_for_format(&self, _format: OutputFormat) -> Option<patch::PatchPackRef> {
        None
    }

    /// Returns `true` when building `format` requires a user-supplied Wii U Common Key
    /// (`otp.bin`, `keys.txt`, or 32-hex key) for real-console installation.
    fn requires_wiiu_common_key(&self, _format: OutputFormat) -> bool {
        false
    }
}

static REGISTRY: OnceLock<RwLock<Vec<Arc<dyn ByoaBuilder>>>> = OnceLock::new();

fn registry() -> &'static RwLock<Vec<Arc<dyn ByoaBuilder>>> {
    REGISTRY.get_or_init(|| RwLock::new(games::builtin_builders()))
}

/// Clean extension hook allowing external modules (such as an ACNH BYOA builder)
/// to register themselves at runtime without modifying `byoa/mod.rs`.
pub fn register_external_builder(builder: Arc<dyn ByoaBuilder>) {
    let mut guard = registry().write().expect("byoa registry lock poisoned");
    let id = builder.info().id;
    guard.retain(|existing| existing.info().id != id);
    guard.push(builder);
}

pub fn all_builders() -> Vec<Arc<dyn ByoaBuilder>> {
    registry()
        .read()
        .expect("byoa registry lock poisoned")
        .clone()
}

pub fn find_builder(game_id: &str) -> Option<Arc<dyn ByoaBuilder>> {
    all_builders()
        .into_iter()
        .find(|b| {
            let info = b.info();
            info.id.eq_ignore_ascii_case(game_id) || info.slug.eq_ignore_ascii_case(game_id)
        })
}

pub fn list_games() -> Vec<ByoaGameInfo> {
    all_builders().into_iter().map(|b| b.info()).collect()
}

fn strip_outer_quotes(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| trimmed.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
    {
        inner.trim()
    } else {
        trimmed
    }
}

fn reject_sentinel_key(key: [u8; 16]) -> Result<[u8; 16]> {
    if key == [0u8; 16] || key == [0xFFu8; 16] {
        bail!("Invalid Wii U Common Key: all-zero or all-0xFF sentinel key is not allowed");
    }
    Ok(key)
}

fn validate_user_keys(keys: &UserKeys) -> Result<()> {
    if let Some(k) = keys.wiiu_common_key {
        let _ = reject_sentinel_key(k)?;
    }
    Ok(())
}

fn build_open_options(
    wiiu_common_key_hex: Option<&str>,
    keys_path: Option<&str>,
) -> Result<OpenOptions> {
    let wiiu_common_key = match wiiu_common_key_hex.map(strip_outer_quotes).filter(|s| !s.is_empty()) {
        Some(raw_str) => {
            let compact: String = raw_str.chars().filter(|c| !c.is_whitespace()).collect();
            let hex_str = compact
                .strip_prefix("0x")
                .or_else(|| compact.strip_prefix("0X"))
                .unwrap_or(&compact);
            if hex_str.len() != 32 || !hex_str.bytes().all(|b| b.is_ascii_hexdigit()) {
                bail!("Wii U Common Key must be a valid 32-character hexadecimal string");
            }
            let raw = hex::decode(hex_str)
                .map_err(|_| anyhow!("Wii U Common Key must be a valid 32-character hexadecimal string"))?;
            if raw.len() != 16 {
                bail!("Wii U Common Key must be exactly 16 bytes (32 hex chars)");
            }
            let mut key = [0u8; 16];
            key.copy_from_slice(&raw);
            Some(reject_sentinel_key(key)?)
        }
        None => None,
    };

    let keys_path = keys_path
        .map(strip_outer_quotes)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    Ok(OpenOptions {
        wiiu_common_key,
        disc_key: None,
        keys_path,
    })
}

/// Validates user-supplied key options and returns `Ok(true)` iff they yield a valid non-sentinel
/// Wii U Common Key (from 32-hex key, 1024-byte `otp.bin`, or `keys.txt`).
pub fn resolve_has_wiiu_common_key(
    wiiu_common_key_hex: Option<&str>,
    keys_path: Option<&str>,
) -> Result<bool> {
    let open_opts = build_open_options(wiiu_common_key_hex, keys_path)?;
    let keys = parse_user_keys(&open_opts)?;
    validate_user_keys(&keys)?;
    Ok(keys.wiiu_common_key.is_some())
}

/// Auto-discover valid Wii U Common Key files (`otp.bin` / `keys.txt`) across priority target
/// directories, mounted removable drives, and standard user / Parhelio / Cemu directories.
pub fn discover_wiiu_key_candidates(priority_dirs: &[PathBuf]) -> Vec<PathBuf> {
    inputs::discover_wiiu_key_candidates(priority_dirs)
}

fn validate_destination_name(raw: &str, label: &str) -> Result<String> {
    let name = raw.trim();
    ensure!(
        !name.is_empty()
            && name != "."
            && name != ".."
            && name.encode_utf16().count() <= 255
            && !name.ends_with(['.', ' '])
            && !name.chars().any(|c| {
                c.is_control()
                    || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            }),
        "Invalid {label} name {:?}: contains path separators or characters unsupported on FAT32/Windows",
        raw
    );
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    ensure!(
        !matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ),
        "Invalid {label} name {:?}: reserved FAT32/Windows device name",
        raw
    );
    Ok(name.to_string())
}

/// Resolve the exact final destination file or folder path for a BYOA build output.
pub fn resolve_byoa_destination(
    info: &ByoaGameInfo,
    format: OutputFormat,
    target_mode: &str,
    target_root: &Path,
) -> Result<PathBuf> {
    let raw_wuhb = info
        .default_wuhb_filename
        .clone()
        .unwrap_or_else(|| format!("{}.wuhb", info.slug));
    let raw_wup = info
        .default_wup_folder_name
        .clone()
        .unwrap_or_else(|| format!("{}_WiiU", info.slug));
    let raw_dec = info
        .default_decrypted_folder_name
        .clone()
        .unwrap_or_else(|| format!("{}_WiiU-Decrypted", info.slug));

    match (target_mode, format) {
        ("sd_auto", OutputFormat::Wuhb) => {
            let clean_wuhb = validate_destination_name(&raw_wuhb, "WUHB output filename")?;
            Ok(target_root.join("wiiu").join("apps").join(clean_wuhb))
        }
        ("sd_auto", OutputFormat::Wup) => {
            let clean_wup = validate_destination_name(&raw_wup, "WUP output folder")?;
            Ok(target_root.join("install").join(clean_wup))
        }
        ("sd_auto", OutputFormat::Decrypted) => {
            let clean_dec = validate_destination_name(&raw_dec, "decrypted output folder")?;
            Ok(target_root.join(clean_dec))
        }
        ("folder", OutputFormat::Wuhb) | ("decrypt", OutputFormat::Wuhb) => {
            let clean_wuhb = validate_destination_name(&raw_wuhb, "WUHB output filename")?;
            Ok(target_root.join(clean_wuhb))
        }
        ("folder", OutputFormat::Wup) | ("decrypt", OutputFormat::Wup) => {
            let clean_wup = validate_destination_name(&raw_wup, "WUP output folder")?;
            Ok(target_root.join(clean_wup))
        }
        ("folder", OutputFormat::Decrypted) | ("decrypt", OutputFormat::Decrypted) => {
            let clean_dec = validate_destination_name(&raw_dec, "decrypted output folder")?;
            Ok(target_root.join(clean_dec))
        }
        _ => bail!(
            "Unsupported target_mode '{}' for format '{}'",
            target_mode,
            format.as_str()
        ),
    }
}

fn needs_key_inspection(
    req: &InspectRequest,
    path: &Path,
    msg: &str,
) -> Option<InputInspection> {
    if !(msg.contains("NEEDS_WIIU_COMMON_KEY") || msg.contains("NEEDS_DISC_KEY")) {
        return None;
    }
    let kind = inputs::detect_input_kind(path);
    let clean_msg = msg
        .strip_prefix("NEEDS_WIIU_COMMON_KEY:")
        .or_else(|| msg.strip_prefix("NEEDS_DISC_KEY:"))
        .map(str::trim)
        .unwrap_or(msg)
        .to_string();
    Some(InputInspection {
        input_path: req.input_path.clone(),
        input_kind: kind,
        matched_game_id: req.preferred_game_id.clone(),
        matched_game_title: None,
        detected_version: None,
        detected_region: None,
        status: InspectionStatus::NeedsCommonKey,
        compatible: false,
        build_available: false,
        verified_sha256: None,
        message: clean_msg,
        fix_hint: Some(
            "Provide your Wii U Common Key (keys.txt or otp.bin), or supply an unpacked folder / .wua archive."
                .to_string(),
        ),
        warnings: vec![],
        legal_blockers: vec![],
        supported_outputs: vec![],
        estimated_output_bytes: None,
        needs_patch_pack: false,
        patch_pack_name: None,
        patch_pack_size_bytes: None,
        extra_details: serde_json::json!({}),
    })
}

fn strip_key_error_prefix(err: anyhow::Error) -> anyhow::Error {
    let msg = format!("{err:#}");
    if let Some(clean) = msg
        .strip_prefix("NEEDS_WIIU_COMMON_KEY:")
        .or_else(|| msg.strip_prefix("NEEDS_DISC_KEY:"))
    {
        anyhow!("{}", clean.trim())
    } else {
        err
    }
}

/// Inspect any user-dropped file or directory and auto-detect which BYOA game it belongs to.
pub fn inspect_input(req: &InspectRequest) -> Result<InputInspection> {
    let input_path = PathBuf::from(req.input_path.trim());
    if req.input_path.trim().is_empty() || !input_path.exists() {
        bail!("Input path does not exist: {}", input_path.display());
    }

    let open_opts = build_open_options(
        req.wiiu_common_key_hex.as_deref(),
        req.keys_path.as_deref(),
    )?;
    let user_keys = parse_user_keys(&open_opts)?;
    validate_user_keys(&user_keys)?;

    // Special friendly diagnostic if encrypted WUD/WUX or encrypted retail WUP lacks keys
    let source = match open_virtual_source(&input_path, &open_opts) {
        Ok(src) => src,
        Err(err) => {
            let msg = format!("{err:#}");
            if let Some(insp) = needs_key_inspection(req, &input_path, &msg) {
                return Ok(insp);
            }
            return Err(err);
        }
    };

    let mut extra_paths = Vec::new();
    let mut extra_sources = Vec::new();
    for p in &req.extra_input_paths {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        let pb = PathBuf::from(trimmed);
        if !pb.exists() {
            bail!("Secondary input path does not exist: {}", pb.display());
        }
        match open_virtual_source(&pb, &open_opts) {
            Ok(src) => {
                extra_sources.push(src);
                extra_paths.push(pb);
            }
            Err(err) => {
                let msg = format!("{err:#}");
                if let Some(insp) = needs_key_inspection(req, &pb, &msg) {
                    return Ok(insp);
                }
                return Err(err)
                    .with_context(|| format!("Failed to open secondary input {}", pb.display()));
            }
        }
    }

    let ctx = InspectContext {
        extra_sources: &extra_sources,
        extra_paths: &extra_paths,
        user_keys: &user_keys,
        output_format: req.output_format,
    };

    let pref_trimmed = req
        .preferred_game_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut builders = all_builders();
    if let Some(pref) = pref_trimmed {
        if req.strict_game_id {
            builders.retain(|b| {
                let info = b.info();
                info.id.eq_ignore_ascii_case(pref) || info.slug.eq_ignore_ascii_case(pref)
            });
            if builders.is_empty() {
                bail!("Unsupported game: {pref}");
            }
        } else {
            builders.sort_by_key(|b| {
                let info = b.info();
                if info.id.eq_ignore_ascii_case(pref) || info.slug.eq_ignore_ascii_case(pref) {
                    0
                } else {
                    1
                }
            });
        }
    }

    let mut best_fallback: Option<InputInspection> = None;
    for builder in builders {
        let b_info = builder.info();
        let is_preferred = pref_trimmed.is_some_and(|pref| {
            b_info.id.eq_ignore_ascii_case(pref) || b_info.slug.eq_ignore_ascii_case(pref)
        });
        match builder.inspect(Arc::clone(&source), &ctx) {
            Ok(Some(insp)) => {
                if (req.strict_game_id && is_preferred) || insp.status == InspectionStatus::Ready {
                    return Ok(insp);
                }
                if best_fallback.is_none() {
                    best_fallback = Some(insp);
                }
            }
            Ok(None) => continue,
            Err(err) => {
                if is_preferred {
                    return Err(err);
                }
                continue;
            }
        }
    }

    if let Some(found) = best_fallback {
        return Ok(found);
    }

    let entry_count = source.list_entries().map(|v| v.len()).unwrap_or(0);
    Ok(InputInspection {
        input_path: req.input_path.clone(),
        input_kind: source.kind(),
        matched_game_id: None,
        matched_game_title: None,
        detected_version: None,
        detected_region: None,
        status: InspectionStatus::Unsupported,
        compatible: false,
        build_available: false,
        verified_sha256: None,
        message: if req.strict_game_id {
            if let Some(pref) = pref_trimmed {
                format!("Input ({entry_count} files) does not match requested game '{pref}'.")
            } else {
                format!("Could not match this input ({entry_count} files) to a supported game.")
            }
        } else {
            format!("Could not match this input ({entry_count} files) to a supported game.")
        },
        fix_hint: Some(
            "Select your copy of Minecraft: Wii U Edition (.wua / folder / WUP / .zip), Buckshot Roulette (folder / .pck / .exe / .app), or Slime Rancher (folder / .exe / .zip)."
                .to_string(),
        ),
        warnings: vec![],
        legal_blockers: vec![],
        supported_outputs: vec![],
        estimated_output_bytes: None,
        needs_patch_pack: false,
        patch_pack_name: None,
        patch_pack_size_bytes: None,
        extra_details: serde_json::json!({ "entryCount": entry_count }),
    })
}

fn check_build_cancelled(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Build cancelled by user (cancelled)");
    }
    Ok(())
}

fn emit_terminal_error(
    on_progress: &(dyn Fn(BuildProgress) + Send + Sync),
    game_id: &str,
    cancel: &AtomicBool,
    message: String,
) {
    let phase = if cancel.load(Ordering::Relaxed) {
        "cancelled"
    } else {
        "error"
    };
    on_progress(BuildProgress {
        game_id: game_id.to_string(),
        phase: phase.to_string(),
        percent: 0.0,
        current_step: 0,
        total_steps: 0,
        bytes_done: 0,
        bytes_total: 0,
        current_file: String::new(),
        message,
    });
}

const DISK_SPACE_MARGIN_BYTES: u64 = 32 * 1024 * 1024;
const MAX_EXISTING_SCAN_ENTRIES: usize = 50_000;

fn existing_path_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.file_type().is_file() {
        return meta.len();
    }
    if !meta.file_type().is_dir() {
        return 0;
    }
    let mut total = 0u64;
    let mut scanned = 0usize;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            scanned += 1;
            if scanned > MAX_EXISTING_SCAN_ENTRIES {
                return total;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(entry.path());
            } else if ft.is_file() {
                if let Ok(m) = entry.metadata() {
                    total = total.saturating_add(m.len());
                }
            }
        }
    }
    total
}

fn check_disk_space_budget(
    destination: &Path,
    output_bytes: u64,
    free_dest: Option<u64>,
    existing_dest_bytes: u64,
    cache_root: Option<&Path>,
    pack_download_bytes: u64,
    free_cache: Option<u64>,
    dest_and_cache_same_volume: bool,
) -> Result<()> {
    let dest_label = destination
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| destination.display().to_string());

    if dest_and_cache_same_volume && output_bytes > 0 && pack_download_bytes > 0 {
        let combined_needed = output_bytes
            .saturating_add(pack_download_bytes)
            .saturating_add(DISK_SPACE_MARGIN_BYTES);
        if let Some(free) = free_dest {
            if free < combined_needed {
                let need_mib = combined_needed.div_ceil(1024 * 1024);
                let avail_mib = free / (1024 * 1024);
                let out_mib = output_bytes.div_ceil(1024 * 1024);
                let pack_mib = pack_download_bytes.div_ceil(1024 * 1024);
                if existing_dest_bytes > 0 && free.saturating_add(existing_dest_bytes) >= combined_needed {
                    let existing_mib = existing_dest_bytes.div_ceil(1024 * 1024);
                    let short_mib = combined_needed.saturating_sub(free).div_ceil(1024 * 1024);
                    bail!(
                        "Insufficient free space on shared destination/cache drive for atomic update: need {need_mib} MiB free ({out_mib} MiB output + {pack_mib} MiB patch pack + 32 MiB margin) alongside existing '{dest_label}' ({existing_mib} MiB), available {avail_mib} MiB. Delete the existing output first or free {short_mib} MiB."
                    );
                }
                bail!(
                    "Insufficient free space on shared destination/cache drive: need {need_mib} MiB ({out_mib} MiB output + {pack_mib} MiB patch pack + 32 MiB margin), available {avail_mib} MiB"
                );
            }
        }
        return Ok(());
    }

    if output_bytes > 0 {
        let dest_needed = output_bytes.saturating_add(DISK_SPACE_MARGIN_BYTES);
        if let Some(free) = free_dest {
            if free < dest_needed {
                let need_mib = dest_needed.div_ceil(1024 * 1024);
                let avail_mib = free / (1024 * 1024);
                if existing_dest_bytes > 0 && free.saturating_add(existing_dest_bytes) >= dest_needed {
                    let existing_mib = existing_dest_bytes.div_ceil(1024 * 1024);
                    let short_mib = dest_needed.saturating_sub(free).div_ceil(1024 * 1024);
                    bail!(
                        "Insufficient free space on destination drive for atomic update: need {need_mib} MiB free for sibling staging alongside existing '{dest_label}' ({existing_mib} MiB), available {avail_mib} MiB. Delete the existing output first or free {short_mib} MiB."
                    );
                }
                bail!(
                    "Insufficient free space on destination drive: need {need_mib} MiB, available {avail_mib} MiB"
                );
            }
        }
    }

    if pack_download_bytes > 0 {
        let cache_needed = pack_download_bytes.saturating_add(DISK_SPACE_MARGIN_BYTES);
        if let Some(free) = free_cache {
            if free < cache_needed {
                let cache_disp = cache_root
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "cache".to_string());
                bail!(
                    "Insufficient free space on cache drive ({cache_disp}): need {} MiB for patch pack download, available {} MiB",
                    cache_needed.div_ceil(1024 * 1024),
                    free / (1024 * 1024)
                );
            }
        }
    }

    Ok(())
}

/// Preflight disk space check tailored to actual BYOA I/O:
/// - Builders stage outputs atomically in `destination.parent()` (NOT `std::env::temp_dir()`),
///   so `destination`'s volume needs `output_bytes + 32 MiB` free (including alongside any
///   existing `destination` during atomic sibling replacement).
/// - Patch packs download into `dirs::cache_dir()` (`cache_root`) ONLY when not already cached
///   or provided offline; if `cache_root` shares a volume with `destination`, their actual needed
///   bytes are summed once without double-counting `temp_dir`.
fn check_build_disk_space(
    destination: &Path,
    output_bytes: Option<u64>,
    cache_root: Option<&Path>,
    pack_download_bytes: u64,
) -> Result<()> {
    let dest_bytes = output_bytes.unwrap_or(0);
    let pack_bytes = if cache_root.is_some() {
        pack_download_bytes
    } else {
        0
    };
    if dest_bytes == 0 && pack_bytes == 0 {
        return Ok(());
    }

    let dest_probe = destination.parent().unwrap_or(destination);
    let same_volume =
        pack_bytes > 0 && cache_root.is_some_and(|cr| paths_on_same_volume(dest_probe, cr));
    let free_dest = if dest_bytes > 0 || same_volume {
        available_space_for_path(dest_probe)
    } else {
        None
    };
    let free_cache = if pack_bytes > 0 && !same_volume {
        cache_root.and_then(available_space_for_path)
    } else {
        None
    };

    // Only scan existing destination bytes if free space on the destination volume is actually tight.
    let dest_threshold = if same_volume {
        dest_bytes
            .saturating_add(pack_bytes)
            .saturating_add(DISK_SPACE_MARGIN_BYTES)
    } else {
        dest_bytes.saturating_add(DISK_SPACE_MARGIN_BYTES)
    };
    let existing_dest_bytes = if dest_bytes > 0
        && free_dest.is_some_and(|free| free < dest_threshold)
    {
        existing_path_bytes(destination)
    } else {
        0
    };

    check_disk_space_budget(
        destination,
        dest_bytes,
        free_dest,
        existing_dest_bytes,
        cache_root,
        pack_bytes,
        free_cache,
        same_volume,
    )
}

/// Orchestrates a complete local game build + install onto SD card or folder.
pub fn build_and_install(
    req: &BuildRequest,
    cancel: Arc<AtomicBool>,
    on_progress: &(dyn Fn(BuildProgress) + Send + Sync),
) -> Result<BuildResult> {
    let started = Instant::now();
    if cancel.load(Ordering::Relaxed) {
        emit_terminal_error(
            on_progress,
            &req.game_id,
            &cancel,
            "Build cancelled by user (cancelled)".to_string(),
        );
        bail!("Build cancelled by user (cancelled)");
    }

    // Serialize concurrent builds both in-process and across GUI/CLI processes.
    let _in_proc_guard = ACTIVE_BUILD_MUTEX
        .try_lock()
        .map_err(|_| anyhow!("Another BYOA build is already in progress. Wait for it to finish."))?;
    let lock_path = byoa_state_dir()?.join("byoa-build.lock");
    let _cross_proc_guard = PidLockGuard::acquire_or_fail(&lock_path, "BYOA build")?;

    let builder = match find_builder(&req.game_id) {
        Some(b) => b,
        None => {
            let err = anyhow!("Unsupported game: {}", req.game_id);
            emit_terminal_error(on_progress, &req.game_id, &cancel, format!("{err:#}"));
            return Err(err);
        }
    };
    let info = builder.info();

    let run_build = || -> Result<BuiltArtifact> {
        check_build_cancelled(&cancel)?;

        if !info.build_available {
            let reason = if !info.legal_blockers.is_empty() {
                info.legal_blockers.join("; ")
            } else {
                "automated local build is disabled for this title".to_string()
            };
            bail!("{} build is not available: {}", info.title, reason);
        }

        if !info.supported_outputs.contains(&req.output_format) {
            bail!(
                "{} does not support output format '{}' (supported: {:?})",
                info.title,
                req.output_format.as_str(),
                info.supported_outputs
            );
        }

        let target_root = PathBuf::from(req.target_path.trim());
        if req.target_path.trim().is_empty() || !target_root.exists() || !target_root.is_dir() {
            bail!(
                "Target directory is unavailable: {}",
                target_root.display()
            );
        }

        let input_path = PathBuf::from(req.input_path.trim());
        if req.input_path.trim().is_empty() || !input_path.exists() {
            bail!("Source game path does not exist: {}", input_path.display());
        }

        on_progress(BuildProgress {
            game_id: info.id.clone(),
            phase: "inspecting".to_string(),
            percent: 2.0,
            current_step: 1,
            total_steps: 4,
            bytes_done: 0,
            bytes_total: 0,
            current_file: input_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            message: format!("Opening {} source…", info.title),
        });

        check_build_cancelled(&cancel)?;
        let open_opts = build_open_options(
            req.wiiu_common_key_hex.as_deref(),
            req.keys_path.as_deref(),
        )?;
        let user_keys = parse_user_keys(&open_opts)?;
        validate_user_keys(&user_keys)?;

        check_build_cancelled(&cancel)?;
        let source = open_virtual_source(&input_path, &open_opts).map_err(strip_key_error_prefix)?;

        let mut extra_paths = Vec::new();
        let mut extra_sources = Vec::new();
        for p in &req.extra_input_paths {
            check_build_cancelled(&cancel)?;
            let trimmed = p.trim();
            if trimmed.is_empty() {
                continue;
            }
            let pb = PathBuf::from(trimmed);
            if !pb.exists() {
                bail!("Secondary input path does not exist: {}", pb.display());
            }
            let src = open_virtual_source(&pb, &open_opts)
                .map_err(strip_key_error_prefix)
                .with_context(|| format!("Failed to open secondary input {}", pb.display()))?;
            extra_sources.push(src);
            extra_paths.push(pb);
        }

        check_build_cancelled(&cancel)?;
        let inspect_ctx = InspectContext {
            extra_sources: &extra_sources,
            extra_paths: &extra_paths,
            user_keys: &user_keys,
            output_format: Some(req.output_format),
        };

        let insp = builder
            .inspect(Arc::clone(&source), &inspect_ctx)?
            .ok_or_else(|| {
                anyhow!(
                    "Selected input does not match {} (status: unsupported)",
                    info.title
                )
            })?;
        if insp.status != InspectionStatus::Ready || !insp.compatible || !insp.build_available {
            let mut msg = format!(
                "{} input is not ready for build (status: {:?}): {}",
                info.title, insp.status, insp.message
            );
            if let Some(hint) = insp.fix_hint.as_deref().filter(|s| !s.trim().is_empty()) {
                msg.push_str(&format!(" ({hint})"));
            }
            bail!("{msg}");
        }

        check_build_cancelled(&cancel)?;
        let destination =
            resolve_byoa_destination(&info, req.output_format, &req.target_mode, &target_root)?;

        ensure_non_overlapping_dirs(&input_path, &destination, "Source input", "Build destination")?;
        for pb in &extra_paths {
            ensure_non_overlapping_dirs(pb, &destination, "Secondary input", "Build destination")?;
        }

        match fs::symlink_metadata(&destination) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    bail!(
                        "Destination path '{}' is a symbolic link and cannot be overwritten safely",
                        destination.display()
                    );
                }
                if req.output_format == OutputFormat::Wuhb && meta.file_type().is_dir() {
                    bail!(
                        "Destination path '{}' is an existing directory and cannot be overwritten with a .wuhb file",
                        destination.display()
                    );
                }
                if matches!(req.output_format, OutputFormat::Wup | OutputFormat::Decrypted)
                    && meta.file_type().is_file()
                {
                    bail!(
                        "Destination path '{}' is an existing file and cannot be overwritten with a folder",
                        destination.display()
                    );
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                return Err(anyhow!(
                    "Failed inspecting destination path {}: {e}",
                    destination.display()
                ));
            }
        }

        let patch_pack_override = req
            .patch_pack_path
            .as_deref()
            .map(strip_outer_quotes)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        let est_output_bytes = builder
            .estimated_output_bytes_for_format(req.output_format)
            .or(insp.estimated_output_bytes);
        let (cache_root, pack_download_bytes) =
            if let Some(pack_ref) = builder.patch_pack_for_format(req.output_format) {
                if patch::is_patch_pack_already_local(&pack_ref, patch_pack_override.as_deref()) {
                    (None, 0u64)
                } else {
                    let sz = pack_ref
                        .expected_size
                        .or(insp.patch_pack_size_bytes)
                        .unwrap_or(0);
                    if sz > 0 {
                        (Some(patch::pack_cache_volume_root()), sz)
                    } else {
                        (None, 0u64)
                    }
                }
            } else if insp.needs_patch_pack && patch_pack_override.is_none() {
                let sz = insp.patch_pack_size_bytes.unwrap_or(0);
                let already_local = insp.patch_pack_name.as_deref().is_some_and(|name| {
                    let spec = patch::PatchPackRef {
                        file_name: name.to_string(),
                        expected_sha256: None,
                        expected_size: insp.patch_pack_size_bytes,
                    };
                    patch::is_patch_pack_already_local(&spec, None)
                });
                if sz > 0 && !already_local {
                    (Some(patch::pack_cache_volume_root()), sz)
                } else {
                    (None, 0u64)
                }
            } else {
                (None, 0u64)
            };

        check_build_disk_space(
            &destination,
            est_output_bytes,
            cache_root.as_deref(),
            pack_download_bytes,
        )?;

        check_build_cancelled(&cancel)?;
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create destination parent {}", parent.display())
            })?;
        }

        let work_temp = ResilientTempDir::new("parhelio-byoa-")?;

        check_build_cancelled(&cancel)?;
        let build_ctx = BuildContext {
            work_dir: work_temp.path(),
            destination_path: &destination,
            extra_sources: &extra_sources,
            extra_paths: &extra_paths,
            patch_pack_override: patch_pack_override.as_deref(),
            user_keys: &user_keys,
            allow_zero_common_key: req.allow_zero_common_key,
            cancel: Arc::clone(&cancel),
            progress: on_progress,
        };

        builder.build(source, req.output_format, &build_ctx)
    };

    let artifact = match run_build() {
        Ok(art) => art,
        Err(err) => {
            emit_terminal_error(on_progress, &info.id, &cancel, format!("{err:#}"));
            return Err(err);
        }
    };

    let elapsed_ms = started.elapsed().as_millis() as u64;
    let dest_str = artifact.path.to_string_lossy().to_string();

    on_progress(BuildProgress {
        game_id: info.id.clone(),
        phase: "done".to_string(),
        percent: 100.0,
        current_step: 4,
        total_steps: 4,
        bytes_done: artifact.bytes_written,
        bytes_total: artifact.bytes_written,
        current_file: dest_str.clone(),
        message: artifact.summary.clone(),
    });

    Ok(BuildResult {
        game_id: info.id,
        output_format: req.output_format,
        destination_path: dest_str,
        bytes_written: artifact.bytes_written,
        files_written: artifact.files_written,
        elapsed_ms,
        verified_sha256: artifact.verified_sha256,
        warnings: artifact.warnings,
        summary: artifact.summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyExternalBuilder;

    impl ByoaBuilder for DummyExternalBuilder {
        fn info(&self) -> ByoaGameInfo {
            ByoaGameInfo {
                id: "test-external-game".into(),
                slug: "test-ext".into(),
                title: "External Plugin Test".into(),
                subtitle: "Extension hook test".into(),
                port_version: "1.0".into(),
                title_id: "0005000011223344".into(),
                accent_hex: "#1BB59B".into(),
                supported_outputs: vec![OutputFormat::Decrypted],
                build_available: true,
                legal_source_hint: "Test marker file".into(),
                accepted_formats_hint: "Folder".into(),
                needs_secondary_input: false,
                secondary_input_hint: None,
                default_wuhb_filename: None,
                default_wup_folder_name: Some("TestExt".into()),
                default_decrypted_folder_name: Some("TestExt-Decrypted".into()),
                legal_blockers: vec![],
            }
        }

        fn inspect(
            &self,
            source: Arc<dyn VirtualSource>,
            _ctx: &InspectContext<'_>,
        ) -> Result<Option<InputInspection>> {
            if !source.exists("parhelio_ext_marker.txt") {
                return Ok(None);
            }
            let info = self.info();
            Ok(Some(InputInspection {
                input_path: source.root_path().to_string_lossy().to_string(),
                input_kind: source.kind(),
                matched_game_id: Some(info.id),
                matched_game_title: Some(info.title),
                detected_version: Some("1.0".into()),
                detected_region: None,
                status: InspectionStatus::Ready,
                compatible: true,
                build_available: true,
                verified_sha256: None,
                message: "Matched external builder".into(),
                fix_hint: None,
                warnings: vec![],
                legal_blockers: vec![],
                supported_outputs: vec![OutputFormat::Decrypted],
                estimated_output_bytes: Some(16),
                needs_patch_pack: false,
                patch_pack_name: None,
                patch_pack_size_bytes: None,
                extra_details: serde_json::json!({}),
            }))
        }

        fn build(
            &self,
            source: Arc<dyn VirtualSource>,
            _format: OutputFormat,
            ctx: &BuildContext<'_>,
        ) -> Result<BuiltArtifact> {
            std::fs::create_dir_all(ctx.destination_path)?;
            let data = source.read_file("parhelio_ext_marker.txt")?;
            std::fs::write(ctx.destination_path.join("out.txt"), &data)?;
            Ok(BuiltArtifact {
                path: ctx.destination_path.to_path_buf(),
                bytes_written: data.len() as u64,
                files_written: 1,
                verified_sha256: Some(patch::sha256_hex(&data)),
                warnings: vec![],
                summary: "Built via external hook".into(),
            })
        }
    }

    static TEST_BUILD_SERIAL: Mutex<()> = Mutex::new(());

    #[test]
    fn external_builder_registration_inspect_and_build_flow() -> Result<()> {
        let _serial = TEST_BUILD_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        register_external_builder(Arc::new(DummyExternalBuilder));
        assert!(list_games().iter().any(|g| g.id == "test-external-game"));

        let tmp = tempfile::tempdir()?;
        let src_dir = tmp.path().join("src");
        let dst_dir = tmp.path().join("dst");
        std::fs::create_dir_all(&src_dir)?;
        std::fs::create_dir_all(&dst_dir)?;
        std::fs::write(src_dir.join("parhelio_ext_marker.txt"), b"ACNH_HOOK_OK")?;

        let insp = inspect_input(&InspectRequest {
            input_path: src_dir.to_string_lossy().to_string(),
            extra_input_paths: vec![],
            preferred_game_id: None,
            strict_game_id: false,
            wiiu_common_key_hex: None,
            keys_path: None,
            output_format: None,
        })?;
        assert_eq!(insp.matched_game_id.as_deref(), Some("test-external-game"));
        assert_eq!(insp.status, InspectionStatus::Ready);

        // strict_game_id with a different game must NOT fall through to DummyExternalBuilder
        let strict_miss = inspect_input(&InspectRequest {
            input_path: src_dir.to_string_lossy().to_string(),
            extra_input_paths: vec![],
            preferred_game_id: Some("minecraft-wiiu".into()),
            strict_game_id: true,
            wiiu_common_key_hex: None,
            keys_path: None,
            output_format: None,
        })?;
        assert_eq!(strict_miss.status, InspectionStatus::Unsupported);
        assert_eq!(strict_miss.matched_game_id, None);

        // Nonexistent secondary input must NOT be silently swallowed
        assert!(inspect_input(&InspectRequest {
            input_path: src_dir.to_string_lossy().to_string(),
            extra_input_paths: vec![tmp.path().join("does-not-exist").to_string_lossy().to_string()],
            preferred_game_id: None,
            strict_game_id: false,
            wiiu_common_key_hex: None,
            keys_path: None,
            output_format: None,
        })
        .is_err());

        // Pre-cancelled build must emit "cancelled" phase and fail
        let phases = Arc::new(Mutex::new(Vec::<String>::new()));
        let phases_cb = Arc::clone(&phases);
        let cancel_err = build_and_install(
            &BuildRequest {
                game_id: "test-external-game".into(),
                input_path: src_dir.to_string_lossy().to_string(),
                extra_input_paths: vec![],
                output_format: OutputFormat::Decrypted,
                target_mode: "folder".into(),
                target_path: dst_dir.to_string_lossy().to_string(),
                patch_pack_path: None,
                wiiu_common_key_hex: None,
                keys_path: None,
                allow_zero_common_key: false,
            },
            Arc::new(AtomicBool::new(true)),
            &move |p| {
                phases_cb.lock().unwrap().push(p.phase);
            },
        );
        assert!(cancel_err.is_err());
        assert_eq!(phases.lock().unwrap().last().map(String::as_str), Some("cancelled"));

        // Overlapping destination inside input_path must be rejected
        assert!(build_and_install(
            &BuildRequest {
                game_id: "test-external-game".into(),
                input_path: src_dir.to_string_lossy().to_string(),
                extra_input_paths: vec![],
                output_format: OutputFormat::Decrypted,
                target_mode: "folder".into(),
                target_path: src_dir.to_string_lossy().to_string(),
                patch_pack_path: None,
                wiiu_common_key_hex: None,
                keys_path: None,
                allow_zero_common_key: false,
            },
            Arc::new(AtomicBool::new(false)),
            &|_| {},
        )
        .is_err());

        let res = build_and_install(
            &BuildRequest {
                game_id: "test-external-game".into(),
                input_path: src_dir.to_string_lossy().to_string(),
                extra_input_paths: vec![],
                output_format: OutputFormat::Decrypted,
                target_mode: "folder".into(),
                target_path: dst_dir.to_string_lossy().to_string(),
                patch_pack_path: None,
                wiiu_common_key_hex: None,
                keys_path: None,
                allow_zero_common_key: false,
            },
            Arc::new(AtomicBool::new(false)),
            &|_| {},
        )?;
        assert_eq!(res.files_written, 1);
        assert_eq!(
            std::fs::read(Path::new(&res.destination_path).join("out.txt"))?,
            b"ACNH_HOOK_OK"
        );
        Ok(())
    }

    #[test]
    fn resolves_all_target_modes_and_strips_internal_key_prefix() -> Result<()> {
        let info = ByoaGameInfo {
            id: "demo".into(),
            slug: "demo".into(),
            title: "Demo".into(),
            subtitle: "".into(),
            port_version: "1.0".into(),
            title_id: "0005000010000000".into(),
            accent_hex: "#000000".into(),
            supported_outputs: vec![OutputFormat::Wuhb, OutputFormat::Wup, OutputFormat::Decrypted],
            build_available: true,
            legal_source_hint: "".into(),
            accepted_formats_hint: "".into(),
            needs_secondary_input: false,
            secondary_input_hint: None,
            default_wuhb_filename: Some("Demo.wuhb".into()),
            default_wup_folder_name: Some("Demo_WUP".into()),
            default_decrypted_folder_name: Some("Demo_Decrypted".into()),
            legal_blockers: vec![],
        };
        let root = Path::new("/tmp/out");
        assert_eq!(
            resolve_byoa_destination(&info, OutputFormat::Wuhb, "decrypt", root)?,
            root.join("Demo.wuhb")
        );
        assert_eq!(
            resolve_byoa_destination(&info, OutputFormat::Wup, "decrypt", root)?,
            root.join("Demo_WUP")
        );
        assert_eq!(
            resolve_byoa_destination(&info, OutputFormat::Decrypted, "decrypt", root)?,
            root.join("Demo_Decrypted")
        );

        // Unsafe default names must be rejected
        let mut bad_info = info.clone();
        bad_info.default_wuhb_filename = Some("../evil.wuhb".into());
        assert!(resolve_byoa_destination(&bad_info, OutputFormat::Wuhb, "folder", root).is_err());
        bad_info.default_wup_folder_name = Some("CON .txt".into());
        assert!(resolve_byoa_destination(&bad_info, OutputFormat::Wup, "folder", root).is_err());

        // Encrypted WUP folder with title.tik but lacking common key should return NeedsCommonKey without internal prefix
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("enc_wup");
        std::fs::create_dir_all(&wup_dir)?;
        let mut tmd = vec![0u8; 0xB04 + 48];
        tmd[0x1DE..0x1E0].copy_from_slice(&1u16.to_be_bytes());
        std::fs::write(wup_dir.join("title.tmd"), &tmd)?;
        std::fs::write(wup_dir.join("title.tik"), vec![0u8; 0x200])?;
        std::fs::write(wup_dir.join("00000000.app"), vec![0xAAu8; 32])?;
        let insp = inspect_input(&InspectRequest {
            input_path: wup_dir.to_string_lossy().to_string(),
            extra_input_paths: vec![],
            preferred_game_id: None,
            strict_game_id: false,
            wiiu_common_key_hex: None,
            keys_path: None,
            output_format: None,
        })?;
        assert_eq!(insp.status, InspectionStatus::NeedsCommonKey);
        assert!(!insp.message.starts_with("NEEDS_WIIU_COMMON_KEY:"));
        Ok(())
    }

    #[test]
    fn build_open_options_normalizes_and_rejects_sentinel_keys() -> Result<()> {
        let ok = build_open_options(
            Some("  \"0X1337 1337 1337 1337 1337 1337 1337 1337\"  "),
            Some("'/tmp/keys.txt'"),
        )?;
        assert_eq!(ok.wiiu_common_key, Some([0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37, 0x13, 0x37]));
        assert_eq!(ok.keys_path, Some(PathBuf::from("/tmp/keys.txt")));

        assert!(build_open_options(Some("00000000000000000000000000000000"), None).is_err());
        assert!(build_open_options(Some("0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"), None).is_err());
        assert!(build_open_options(Some("1234"), None).is_err());
        Ok(())
    }

    #[test]
    fn atomic_replace_file_replaces_and_cleans_backup() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let target = tmp.path().join("pack.ppack");
        let stage = tmp.path().join("pack.stage");
        fs::write(&target, b"old-content")?;
        fs::write(&stage, b"new-content")?;
        atomic_replace_file(&stage, &target, None)?;
        assert_eq!(fs::read(&target)?, b"new-content");
        assert!(!stage.exists());
        let names: Vec<String> = fs::read_dir(tmp.path())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["pack.ppack".to_string()]);
        Ok(())
    }

    #[test]
    fn windows_same_volume_strips_verbatim_prefix_and_ignores_case() {
        let mounts = [r"C:\", r"D:\", r"\\?\E:\"];
        assert!(windows_paths_on_same_volume(
            r"C:\foo",
            r"\\?\c:\bar",
            &mounts
        ));
        assert!(windows_paths_on_same_volume(
            r"\\?\C:\Users\Player\AppData",
            r"c:/Temp/parhelio",
            &mounts
        ));
        assert!(!windows_paths_on_same_volume(
            r"C:\foo",
            r"D:\bar",
            &mounts
        ));
        assert!(!windows_paths_on_same_volume(
            r"\\?\c:\foo",
            r"\\?\d:\bar",
            &mounts
        ));
        assert!(windows_paths_on_same_volume(
            r"e:\wiiu\apps",
            r"\\?\E:\install",
            &mounts
        ));

        // UNC verbatim vs standard UNC share comparison (case-insensitive)
        assert!(windows_paths_on_same_volume(
            r"\\Server\Share\a",
            r"\\?\UNC\server\SHARE\b",
            &mounts
        ));
        assert!(!windows_paths_on_same_volume(
            r"\\Server\ShareA\a",
            r"\\?\UNC\server\ShareB\b",
            &mounts
        ));

        // Mounted subfolder volume on Windows must be distinguished from parent drive
        let nested_mounts = [r"C:\", r"C:\mnt\sd\"];
        assert!(!windows_paths_on_same_volume(
            r"C:\foo",
            r"\\?\c:\mnt\sd\bar",
            &nested_mounts
        ));

        // Fallback drive comparison when mount list is empty
        assert!(windows_paths_on_same_volume(r"C:\foo", r"\\?\c:\bar", &[]));
        assert!(!windows_paths_on_same_volume(r"C:\foo", r"D:\bar", &[]));
    }

    #[test]
    fn disk_space_budget_avoids_temp_double_count_and_checks_cache_only_when_uncached() {
        const MIB: u64 = 1024 * 1024;
        let dest = Path::new("/Volumes/WIIU/install/Minecraft_WiiU");
        let cache = Path::new("/Users/test/Library/Caches/parhelio-byoa");
        let out_bytes = 1500 * MIB;
        let pack_bytes = 10 * MIB;

        // 1. Same volume, pack ALREADY cached (pack_download_bytes = 0):
        //    Only 1× output + 32 MiB margin is required (1532 MiB), NOT 2× (~3064 MiB)!
        assert!(check_disk_space_budget(
            dest,
            out_bytes,
            Some(1600 * MIB),
            0,
            None,
            0,
            None,
            false,
        )
        .is_ok());

        // 2. Same volume, pack NOT cached: sums output + pack + 32 MiB ONCE (1542 MiB)
        assert!(check_disk_space_budget(
            dest,
            out_bytes,
            Some(1542 * MIB),
            0,
            Some(cache),
            pack_bytes,
            None,
            true,
        )
        .is_ok());
        let err_same = check_disk_space_budget(
            dest,
            out_bytes,
            Some(1541 * MIB),
            0,
            Some(cache),
            pack_bytes,
            None,
            true,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err_same.contains("Insufficient free space"),
            "unexpected error: {err_same}"
        );

        // 3. Separate volumes (SD card + local cache):
        //    When pack is NOT cached, cache volume is checked for pack + 32 MiB.
        let err_cache = check_disk_space_budget(
            dest,
            out_bytes,
            Some(2000 * MIB),
            0,
            Some(cache),
            330 * MIB,
            Some(300 * MIB),
            false,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err_cache.contains("Insufficient free space on cache drive"),
            "unexpected error: {err_cache}"
        );

        //    When pack IS cached (pack_download_bytes == 0), tiny free space on cache does NOT block SD write!
        assert!(check_disk_space_budget(
            dest,
            out_bytes,
            Some(1600 * MIB),
            0,
            Some(cache),
            0,
            Some(1 * MIB),
            false,
        )
        .is_ok());

        // 4. Overwriting existing installation on tight SD card explains atomic sibling staging cleanly
        let err_overwrite = check_disk_space_budget(
            dest,
            out_bytes,
            Some(1000 * MIB),
            1500 * MIB,
            None,
            0,
            None,
            false,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err_overwrite.contains("Insufficient free space on destination drive for atomic update"),
            "unexpected error: {err_overwrite}"
        );
        assert!(err_overwrite.contains("Minecraft_WiiU"));
    }
}
