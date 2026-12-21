use crate::acnh_builder::kit::{self, ResolvedKit};
use crate::acnh_builder::switch_ingest::{self, ExtractedSwitchDump};
use crate::acnh_builder::wup_pack;
use crate::drives::available_space_for_path;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const DEFAULT_WUP_FOLDER_NAME: &str = "ACNH_WiiU_WUP_NoLog";
const DEFAULT_DECRYPTED_FOLDER_NAME: &str = "ACNH_WiiU";
const SWITCH_DUMP_MANIFEST_FILE: &str = ".source_manifest.json";
const WORKSPACE_LOCK_FILE: &str = ".build.lock";
const EXPECTED_GAME_RPL_COUNT: usize = 11;
const REQUIRED_GAME_RPLS: [&str; EXPECTED_GAME_RPL_COUNT] = [
    "acnh_hot_0.rpl",
    "acnh_main_0.rpl",
    "acnh_main_1.rpl",
    "acnh_main_2.rpl",
    "acnh_main_3.rpl",
    "acnh_main_4.rpl",
    "acnh_main_5.rpl",
    "acnh_main_6.rpl",
    "acnh_main_7.rpl",
    "acnh_main_8.rpl",
    "acnh_sdk_0.rpl",
];
const REQUIRED_META_BINARIES: [&str; 6] = [
    "iconTex.tga",
    "bootTvTex.tga",
    "bootDrcTex.tga",
    "bootLogoTex.tga",
    "bootSound.btsnd",
    "bootMovie.h264",
];
const REQUIRED_EXEFS_FILES: [&str; 3] = ["main", "sdk", "main.npdm"];
const LIMIT_32BIT_PAK_BYTES: u64 = 2047 * 1024 * 1024;
const MAX_BOOT_MOVIE_H264_BYTES: u64 = 81_920; // 80 KiB (0x14000) Cafe OS bootMovie cap
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(200);
const COPY_SPEED_WINDOW: Duration = Duration::from_secs(3);
const COPY_PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(120);
const COPY_PROGRESS_MAX_PCT: f64 = 99.0;
const STDERR_TAIL_MAX_LINES: usize = 80;
const STDOUT_TAIL_MAX_LINES: usize = 30;
const MAX_DIAG_LINE_LEN: usize = 512;

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;
const MIN_FULL_WORKSPACE_FREE_BYTES: u64 = 22 * GIB;
const KIT_DOWNLOAD_RESERVE_BYTES: u64 = 2 * GIB;
const MIN_RUNTIME_ONLY_WORKSPACE_FREE_BYTES: u64 = 1 * GIB;
// Actual ACNH Wii U WUP / decrypted title is ~3.54 GiB; 4 GiB target (5 GiB local WUP stage)
// leaves ~469 MiB headroom while allowing installs on 8 GB Wii U SD cards (~7.46 GiB formatted).
const MIN_SD_STAGE_WORKSPACE_FREE_BYTES: u64 = 5 * GIB;
const MIN_TARGET_FREE_BYTES: u64 = 4 * GIB;
const MIN_TARGET_OVERWRITE_FLOOR_BYTES: u64 = 128 * MIB;

static ACTIVE_PIPELINE_PID: AtomicU32 = AtomicU32::new(0);

struct ActivePipelinePidGuard;

impl ActivePipelinePidGuard {
    fn register(pid: Option<u32>) -> Self {
        if let Some(p) = pid {
            ACTIVE_PIPELINE_PID.store(p, Ordering::SeqCst);
        }
        Self
    }
}

impl Drop for ActivePipelinePidGuard {
    fn drop(&mut self) {
        ACTIVE_PIPELINE_PID.store(0, Ordering::SeqCst);
    }
}

/// Immediately terminates the currently running Python pipeline process tree (if any).
/// Intended for hard exit paths such as a 2nd Ctrl-C in the standalone CLI.
pub fn force_kill_active_child() {
    let pid = ACTIVE_PIPELINE_PID.swap(0, Ordering::SeqCst);
    if pid != 0 {
        kill_process_tree(pid);
    }
}

/// Removes the default workspace `.build.lock` if it is currently owned by this process.
pub fn release_workspace_lock_if_owned() {
    let lock_path = kit::default_workspace_root().join(WORKSPACE_LOCK_FILE);
    if let Ok(content) = fs::read_to_string(&lock_path) {
        if parse_lock_pid(&content) == Some(std::process::id()) {
            let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&lock_path));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct SwitchDumpSourceManifest {
    canonical_path: String,
    source_len: u64,
    source_mtime_nanos: u128,
    main_sha256: String,
    sdk_sha256: String,
    romfs_file_count: usize,
    romfs_total_bytes: u64,
    control_icon_rel: Option<String>,
}

struct WorkspaceLockGuard {
    path: PathBuf,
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

impl WorkspaceLockGuard {
    fn acquire(workspace_root: &Path) -> Result<Self, String> {
        let lock_path = workspace_root.join(WORKSPACE_LOCK_FILE);
        let my_pid = std::process::id();

        for _ in 0..3 {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(mut f) => {
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    let _ = writeln!(f, "pid={my_pid}\ntimestamp={ts}");
                    let _ = f.sync_all();
                    return Ok(Self { path: lock_path });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let content = fs::read_to_string(&lock_path).unwrap_or_default();
                    if let Some(owner_pid) = parse_lock_pid(&content) {
                        if is_process_alive(owner_pid) {
                            return Err(format!(
                                "Рабочая папка сборки уже занята другим процессом (PID {owner_pid}, файл блокировки: {}). Дождитесь завершения текущей сборки в GUI или CLI.",
                                lock_path.display()
                            ));
                        }
                    } else {
                        // Lock file may have just been created and not yet flushed by another process.
                        let is_fresh = fs::metadata(&lock_path)
                            .and_then(|m| m.modified())
                            .ok()
                            .and_then(|mt| SystemTime::now().duration_since(mt).ok())
                            .is_some_and(|age| age < Duration::from_secs(5));
                        if is_fresh {
                            return Err(format!(
                                "Рабочая папка сборки уже занята другим процессом (файл блокировки: {}). Дождитесь завершения текущей сборки.",
                                lock_path.display()
                            ));
                        }
                    }
                    // Stale lock from a crashed/killed process — clean up and retry acquire.
                    let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&lock_path));
                }
                Err(e) => {
                    return Err(format!(
                        "Не удалось создать файл блокировки рабочей папки '{}': {e}",
                        lock_path.display()
                    ));
                }
            }
        }

        Err(format!(
            "Не удалось захватить блокировку рабочей папки '{}' после повторных попыток.",
            lock_path.display()
        ))
    }
}

impl Drop for WorkspaceLockGuard {
    fn drop(&mut self) {
        let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&self.path));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcnhBuildRequest {
    #[serde(default, alias = "source_path")]
    pub source_path: String,
    #[serde(default, alias = "prod_keys_path")]
    pub prod_keys_path: Option<String>,
    #[serde(default, alias = "otp_or_common_key")]
    pub otp_or_common_key: Option<String>,
    #[serde(alias = "target_mode")]
    pub target_mode: String, // "sd_auto" | "folder" | "decrypt"
    #[serde(alias = "target_path")]
    pub target_path: String,
    #[serde(default, alias = "wup_folder_name")]
    pub wup_folder_name: Option<String>,
    #[serde(default, alias = "runtime_only_update")]
    pub runtime_only_update: bool,
    #[serde(default, alias = "local_kit_dir")]
    pub local_kit_dir: Option<String>,
    #[serde(default)]
    pub jobs: Option<usize>,
    #[serde(default, alias = "kit_manifest_file")]
    pub kit_manifest_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcnhBuildProgress {
    pub stage: String,
    pub percent: f64,
    pub stage_current: u64,
    pub stage_total: u64,
    pub speed_bytes_per_sec: u64,
    pub detail: String,
    pub elapsed_seconds: f64,
    pub destination_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcnhBuildResult {
    pub destination_path: String,
    pub target_mode: String,
    pub runtime_version: String,
    pub was_runtime_only_update: bool,
    pub bytes_written: u64,
    pub files_written: usize,
    pub elapsed_seconds: f64,
    pub tmd_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcnhCacheStatus {
    pub workspace_dir: String,
    pub has_kit: bool,
    pub kit_version: Option<String>,
    pub runtime_version: Option<String>,
    pub has_cached_game_build: bool,
    pub cached_rpls_count: usize,
    pub has_cached_shaders: bool,
    pub has_cached_romfs: bool,
    pub can_fast_update_runtime: bool,
    pub workspace_bytes: u64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub(crate) struct PipelineProgressEvent {
    #[serde(default)]
    pub event: Option<String>,
    #[serde(alias = "phase")]
    pub stage: String,
    #[serde(default, alias = "progress")]
    pub percent: Option<f64>,
    #[serde(
        default,
        alias = "stageCurrent",
        alias = "current",
        alias = "done"
    )]
    pub stage_current: u64,
    #[serde(default, alias = "stageTotal", alias = "total")]
    pub stage_total: u64,
    #[serde(default, alias = "speedBytesPerSec", alias = "speed")]
    pub speed_bytes_per_sec: u64,
    #[serde(default, alias = "message", alias = "msg", alias = "status")]
    pub detail: String,
}

struct DirCleanupGuard {
    path: PathBuf,
    armed: bool,
}

impl DirCleanupGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for DirCleanupGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = remove_path_if_exists(&self.path);
        }
    }
}

struct ProgressEmitterState<F> {
    callback: F,
    last_percent: f64,
    terminal_emitted: bool,
}

struct ProgressEmitter<F> {
    state: Arc<Mutex<ProgressEmitterState<F>>>,
    started_at: Instant,
    destination_path: String,
}

impl<F> Clone for ProgressEmitter<F> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            started_at: self.started_at,
            destination_path: self.destination_path.clone(),
        }
    }
}

impl<F> ProgressEmitter<F>
where
    F: FnMut(AcnhBuildProgress) + Send + 'static,
{
    fn new(callback: F, started_at: Instant, destination_path: String) -> Self {
        Self {
            state: Arc::new(Mutex::new(ProgressEmitterState {
                callback,
                last_percent: 0.0,
                terminal_emitted: false,
            })),
            started_at,
            destination_path,
        }
    }

    fn emit(
        &self,
        stage: &str,
        percent: f64,
        stage_current: u64,
        stage_total: u64,
        speed_bytes_per_sec: u64,
        detail: impl Into<String>,
    ) {
        let clamped = if percent.is_finite() {
            percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let rounded_pct = (clamped * 10.0).round() / 10.0;
        let elapsed_seconds = (self.started_at.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        if let Ok(mut st) = self.state.lock() {
            let effective_pct = if matches!(stage, "error" | "cancelled") {
                rounded_pct.max(st.last_percent)
            } else {
                st.last_percent = st.last_percent.max(rounded_pct);
                rounded_pct
            };
            if matches!(stage, "done" | "error" | "cancelled") {
                st.terminal_emitted = true;
            }
            let event = AcnhBuildProgress {
                stage: stage.to_string(),
                percent: effective_pct,
                stage_current,
                stage_total,
                speed_bytes_per_sec,
                detail: detail.into(),
                elapsed_seconds,
                destination_path: self.destination_path.clone(),
            };
            (st.callback)(event);
        }
    }

    fn emit_terminal_once(&self, stage: &str, detail: impl Into<String>) {
        let elapsed_seconds = (self.started_at.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        if let Ok(mut st) = self.state.lock() {
            if st.terminal_emitted {
                return;
            }
            st.terminal_emitted = true;
            let event = AcnhBuildProgress {
                stage: stage.to_string(),
                percent: st.last_percent,
                stage_current: 0,
                stage_total: 0,
                speed_bytes_per_sec: 0,
                detail: detail.into(),
                elapsed_seconds,
                destination_path: self.destination_path.clone(),
            };
            (st.callback)(event);
        }
    }
}

/// Computes live moving-window transfer speed (`bytes/sec`) and throttles progress emission
/// during verified SD/disk copies and WUP packing without underflow panics or noisy micro-burst spikes.
struct TransferSpeedTracker {
    started_at: Instant,
    start_bytes: u64,
    samples: VecDeque<(Instant, u64)>,
    last_emit: Option<Instant>,
    last_speed_bps: u64,
}

impl TransferSpeedTracker {
    fn new(now: Instant) -> Self {
        Self::new_with_offset(now, 0)
    }

    fn new_with_offset(now: Instant, initial_bytes: u64) -> Self {
        let mut samples = VecDeque::with_capacity(64);
        samples.push_back((now, initial_bytes));
        Self {
            started_at: now,
            start_bytes: initial_bytes,
            samples,
            last_emit: None,
            last_speed_bps: 0,
        }
    }

    fn sample_at(&mut self, now: Instant, bytes: u64) -> u64 {
        if self.samples.back().is_some_and(|&(_, prev)| bytes < prev) {
            self.samples.clear();
            self.started_at = now;
            self.start_bytes = bytes;
            self.last_speed_bps = 0;
            self.samples.push_back((now, bytes));
            return 0;
        }
        let should_push = self.samples.back().is_none_or(|&(ts, prev)| {
            bytes > prev && now.saturating_duration_since(ts) >= Duration::from_millis(50)
        });
        if should_push {
            self.samples.push_back((now, bytes));
        }
        while self.samples.len() > 2 {
            if let Some(&(ts, _)) = self.samples.front() {
                if now.saturating_duration_since(ts) > COPY_SPEED_WINDOW {
                    self.samples.pop_front();
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        if let Some(&(oldest_ts, oldest_bytes)) = self.samples.front() {
            let dt = now.saturating_duration_since(oldest_ts).as_secs_f64();
            if dt >= 0.05 && bytes > oldest_bytes {
                let bps = ((bytes - oldest_bytes) as f64 / dt).round();
                if bps.is_finite() && bps >= 1.0 {
                    self.last_speed_bps = bps as u64;
                    return self.last_speed_bps;
                }
            }
        }

        let total_dt = now.saturating_duration_since(self.started_at).as_secs_f64();
        if total_dt >= 0.05 && bytes > self.start_bytes {
            let bps = ((bytes - self.start_bytes) as f64 / total_dt).round();
            if bps.is_finite() && bps >= 1.0 {
                self.last_speed_bps = bps as u64;
                return self.last_speed_bps;
            }
        }

        self.last_speed_bps
    }

    fn should_emit_at(&mut self, now: Instant, cur: u64, total: u64) -> bool {
        let is_done = total > 0 && cur >= total;
        if is_done
            || self
                .last_emit
                .is_none_or(|t| now.saturating_duration_since(t) >= COPY_PROGRESS_EMIT_INTERVAL)
        {
            self.last_emit = Some(now);
            true
        } else {
            false
        }
    }
}

/// Maps 1x two-pass `wup_pack::pack_title_to_wup` progress (`hash:...` / `pack:...`)
/// into `(pass_idx, overall_fraction_0_to_1, user_facing_detail)`.
fn map_wup_pack_progress(cur: u64, total: u64, raw_label: &str) -> (u8, f64, String) {
    let pass_frac = if total > 0 {
        (cur as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if let Some(rest) = raw_label.strip_prefix("hash:") {
        let detail = if rest.is_empty() || rest == "done" {
            "Подготовка файлов WUP...".to_string()
        } else {
            format!("Подготовка файлов WUP ({rest})...")
        };
        (1, pass_frac * 0.5, detail)
    } else {
        let rest = raw_label.strip_prefix("pack:").unwrap_or(raw_label);
        let detail = if rest.is_empty() || rest == "title.tmd" {
            "Упаковка WUP...".to_string()
        } else {
            format!("Упаковка WUP ({rest})...")
        };
        (2, 0.5 + pass_frac * 0.5, detail)
    }
}

/// Maps 1x two-pass `wup_pack::copy_dir_verified` progress (`copy:...` / `verify:...` / `verified`)
/// into `(pass_idx, overall_fraction_0_to_1, user_facing_detail)`.
fn map_verified_copy_progress(
    cur: u64,
    total: u64,
    raw_label: &str,
    is_sd: bool,
) -> (u8, f64, String) {
    let pass_frac = if total > 0 {
        (cur as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if let Some(rest) = raw_label.strip_prefix("copy:") {
        let prefix = if is_sd { "Запись на SD" } else { "Запись файлов" };
        let detail = if rest.is_empty() || rest == "done" {
            format!("{prefix}...")
        } else {
            format!("{prefix}: {rest}")
        };
        (1, pass_frac * 0.5, detail)
    } else if let Some(rest) = raw_label.strip_prefix("verify:") {
        let prefix = if is_sd {
            "Проверка на SD"
        } else {
            "Проверка файлов"
        };
        let detail = if rest.is_empty() || rest == "done" {
            format!("{prefix}...")
        } else {
            format!("{prefix}: {rest}")
        };
        (2, 0.5 + pass_frac * 0.5, detail)
    } else {
        let detail = if is_sd {
            "Проверка на SD завершена.".to_string()
        } else {
            "Проверка файлов завершена.".to_string()
        };
        (3, 1.0, detail)
    }
}

#[derive(Debug, Default, Deserialize)]
struct BuildCheckpoint {
    #[serde(default)]
    stages: BuildCheckpointStages,
}

#[derive(Debug, Default, Deserialize)]
struct BuildCheckpointStages {
    #[serde(default)]
    compile_rpls: Option<CompileRplsCheckpoint>,
    #[serde(default)]
    build_shaders: Option<BuildShadersCheckpoint>,
    #[serde(default)]
    convert_romfs: Option<ConvertRomfsCheckpoint>,
    #[serde(default)]
    stage_title: Option<StageTitleCheckpoint>,
}

#[derive(Debug, Default, Deserialize)]
struct CompileRplsCheckpoint {
    #[serde(default)]
    rt_def_sha256: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct BuildShadersCheckpoint {
    #[serde(default)]
    variants_sha256: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ConvertRomfsCheckpoint {
    #[serde(default)]
    movie_transcoded: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct StageTitleCheckpoint {
    #[serde(default)]
    boot_movie_256x128: Option<bool>,
}

fn sha256_regular_file(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let mut f = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

fn locate_installed_shader_variants(workspace_root: &Path) -> Option<PathBuf> {
    let kit_dir = workspace_root.join("kit");
    let ws_variants = kit_dir.join("data").join("shader_variants.txt");
    if regular_file_len(&ws_variants).is_some() {
        return Some(ws_variants);
    }
    if !kit_dir.is_dir() {
        if let Some(bundled) = kit::bundled_kit_dir() {
            let bundled_variants = bundled.join("data").join("shader_variants.txt");
            if regular_file_len(&bundled_variants).is_some() {
                return Some(bundled_variants);
            }
        }
    }
    None
}

fn locate_installed_rt_def(workspace_root: &Path) -> Option<PathBuf> {
    // Active cached runtime pack takes precedence (mirrors acnh_build_pipeline.py:KitLayout.acnh_rt_def).
    if let Some((rt_dir, _)) = kit::read_active_runtime_info(workspace_root) {
        let rt_def = rt_dir.join("acnh_rt.def");
        if regular_file_len(&rt_def).is_some() {
            return Some(rt_def);
        }
    }

    let kit_dir = workspace_root.join("kit");
    for cand in [
        kit_dir.join("runtime_pack").join("acnh_rt.def"),
        kit_dir.join("build").join("acnh_rt.def"),
        kit_dir.join("tools").join("recomp").join("acnh_rt.def"),
    ] {
        if regular_file_len(&cand).is_some() {
            return Some(cand);
        }
    }

    if !kit_dir.is_dir() {
        if let Some(bundled) = kit::bundled_kit_dir() {
            for cand in [
                bundled.join("runtime_pack").join("acnh_rt.def"),
                bundled.join("runtime").join("acnh_rt.def"),
                bundled.join("acnh_rt.def"),
            ] {
                if regular_file_len(&cand).is_some() {
                    return Some(cand);
                }
            }
        }
    }

    None
}

/// Validates Cafe OS `meta/bootMovie.h264` constraints:
/// - regular non-symlink file, non-empty and `<= 81_920` bytes (80 KiB / `0x14000`),
/// - starts with 4-byte Annex-B SPS NAL `[0x00, 0x00, 0x00, 0x01, 0x67]` (NOT AUD `0x09`),
/// - contains zero AUD NAL units (`00 00 00 01 09` or `00 00 01 09`).
fn validate_boot_movie_h264(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|_| format!("Отсутствует обязательный файл '{}'", path.display()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(format!(
            "Некорректный файл meta/bootMovie.h264 (ожидался обычный файл): {}",
            path.display()
        ));
    }
    let len = meta.len();
    if len == 0 || len > MAX_BOOT_MOVIE_H264_BYTES {
        return Err(format!(
            "Размер meta/bootMovie.h264 ({len} байт) выходит за предел Cafe OS (1..={MAX_BOOT_MOVIE_H264_BYTES} байт / 80 КиБ)"
        ));
    }
    let file = wup_pack::retry_transient_io(None, || File::open(path))
        .map_err(|e| format!("Не удалось открыть '{}': {e}", path.display()))?;
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MAX_BOOT_MOVIE_H264_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Не удалось прочитать '{}': {e}", path.display()))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_BOOT_MOVIE_H264_BYTES {
        return Err(format!(
            "Размер meta/bootMovie.h264 ({} байт) выходит за предел Cafe OS (1..={MAX_BOOT_MOVIE_H264_BYTES} байт / 80 КиБ)",
            bytes.len()
        ));
    }
    if !bytes.starts_with(&[0x00, 0x00, 0x00, 0x01, 0x67]) {
        return Err(
            "meta/bootMovie.h264 должен начинаться с Annex-B SPS NAL (00 00 00 01 67), без AUD (0x09)"
                .to_string(),
        );
    }
    let has_aud_4 = bytes
        .windows(5)
        .any(|w| w == [0x00, 0x00, 0x00, 0x01, 0x09]);
    let has_aud_3 = bytes.windows(4).any(|w| w == [0x00, 0x00, 0x01, 0x09]);
    if has_aud_4 || has_aud_3 {
        return Err(
            "meta/bootMovie.h264 содержит запрещённые Cafe OS AUD NAL (00 00 00 01 09 / 00 00 01 09)"
                .to_string(),
        );
    }
    Ok(())
}

/// Strictly validates `work/checkpoint.json` and `work/meta/bootMovie.h264` so upgrading
/// from older kit/runtime releases (e.g. 1.4.1/1.5.0 -> 1.5.1) never advertises Fast Runtime
/// Update on stale shaders, untranscoded OpeningMovie, oversized/AUD bootMovie, or ABI-mismatched RPLs.
fn is_checkpoint_compatible_for_fast_runtime_update(
    workspace_root: &Path,
    work_dir: &Path,
) -> bool {
    let ckpt_path = work_dir.join("checkpoint.json");
    if regular_file_len(&ckpt_path).is_none_or(|len| len == 0) {
        return false;
    }
    let Ok(raw) = fs::read_to_string(&ckpt_path) else {
        return false;
    };
    let Ok(ckpt) = serde_json::from_str::<BuildCheckpoint>(&raw) else {
        return false;
    };

    // 1. Shader variants SHA-256 must match installed kit's `data/shader_variants.txt` if present.
    if let Some(variants_path) = locate_installed_shader_variants(workspace_root) {
        let Some(expected_sha) = sha256_regular_file(&variants_path) else {
            return false;
        };
        let actual_sha = ckpt
            .stages
            .build_shaders
            .as_ref()
            .and_then(|s| s.variants_sha256.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if !actual_sha.is_some_and(|s| s.eq_ignore_ascii_case(&expected_sha)) {
            return false;
        }
    }

    // 2. Stage 4 RomFS build must have transcoded OpeningMovie (`movie_transcoded == true`).
    if ckpt
        .stages
        .convert_romfs
        .as_ref()
        .and_then(|s| s.movie_transcoded)
        != Some(true)
    {
        return false;
    }

    // 3. Stage 5 bootMovie must be Cafe OS compliant (<= 80 KiB, SPS-first, zero AUD NALs).
    if ckpt
        .stages
        .stage_title
        .as_ref()
        .and_then(|s| s.boot_movie_256x128)
        != Some(true)
    {
        return false;
    }
    if validate_boot_movie_h264(&work_dir.join("meta").join("bootMovie.h264")).is_err() {
        return false;
    }

    // 4. Compiled game RPLs must match the installed `acnh_rt.def` ABI if present.
    if let Some(rt_def_path) = locate_installed_rt_def(workspace_root) {
        let Some(expected_rt_sha) = sha256_regular_file(&rt_def_path) else {
            return false;
        };
        let actual_rt_sha = ckpt
            .stages
            .compile_rpls
            .as_ref()
            .and_then(|s| s.rt_def_sha256.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if !actual_rt_sha.is_some_and(|s| s.eq_ignore_ascii_case(&expected_rt_sha)) {
            return false;
        }
    }

    true
}

/// Inspects the default ASCII-safe ACNH builder workspace to determine whether
/// the clean-room kit, runtime pack, and cached game artifacts (11 RPLs +
/// `wiiu_shaders.pak` + `romfs_0.pak`) are ready for a 10-second Runtime Update.
pub fn inspect_cache_status() -> AcnhCacheStatus {
    let ws = kit::default_workspace_root();
    inspect_cache_status_at(&ws)
}

pub(crate) fn read_bundled_runtime_version(bundled_dir: &Path) -> Option<String> {
    kit::read_cached_runtime_info(&bundled_dir.join("runtime_pack"))
        .or_else(|| kit::read_cached_runtime_info(&bundled_dir.join("runtime")))
        .or_else(|| kit::read_cached_runtime_info(bundled_dir))
        .map(|i| i.runtime_version)
}

/// Inspects cache status at a specific workspace root (useful for tests).
pub fn inspect_cache_status_at(workspace_root: &Path) -> AcnhCacheStatus {
    let (has_kit, kit_version) = kit::has_installed_kit(workspace_root);

    let runtime_version = kit::read_active_runtime_info(workspace_root)
        .map(|(_, info)| info.runtime_version)
        .or_else(|| {
            kit::read_cached_runtime_info(&workspace_root.join("kit").join("runtime_pack"))
                .map(|i| i.runtime_version)
        })
        .or_else(|| kit::bundled_kit_dir().and_then(|b| read_bundled_runtime_version(&b)));

    let work_dir = workspace_root.join("work");
    let cached_rpls_count = count_cached_game_rpls(&work_dir);
    let has_cached_shaders = has_cached_shaders_pak(&work_dir);
    let has_cached_romfs = has_cached_romfs_pak(&work_dir);
    let has_cached_meta = has_cached_meta_binaries(&work_dir);
    let has_cached_exefs = has_cached_exefs_files(&work_dir);
    let has_cached_game_build = cached_rpls_count >= EXPECTED_GAME_RPL_COUNT
        && has_cached_shaders
        && has_cached_romfs
        && has_cached_meta
        && has_cached_exefs;
    let can_fast_update_runtime = has_cached_game_build
        && is_checkpoint_compatible_for_fast_runtime_update(workspace_root, &work_dir);
    let workspace_bytes = dir_size_bytes(workspace_root);

    AcnhCacheStatus {
        workspace_dir: workspace_root.to_string_lossy().to_string(),
        has_kit,
        kit_version,
        runtime_version,
        has_cached_game_build,
        cached_rpls_count,
        has_cached_shaders,
        has_cached_romfs,
        can_fast_update_runtime,
        workspace_bytes,
    }
}

/// Clears cached intermediate build files in the default workspace.
/// When `keep_kit == false`, also deletes the downloaded clean-room kit and runtime packs.
pub fn clear_build_cache(keep_kit: bool) -> Result<(), String> {
    let ws = kit::default_workspace_root();
    clear_build_cache_at(&ws, keep_kit)
}

/// Clears cached files inside a specific workspace directory.
pub fn clear_build_cache_at(workspace_root: &Path, keep_kit: bool) -> Result<(), String> {
    if !workspace_root.exists() {
        return Ok(());
    }
    let _workspace_lock = WorkspaceLockGuard::acquire(workspace_root)?;

    remove_path_if_exists(&workspace_root.join("work"))?;
    remove_path_if_exists(&workspace_root.join("downloads"))?;

    if let Ok(entries) = fs::read_dir(workspace_root) {
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with(".staging-") || name_str.contains(".old-") {
                remove_path_if_exists(&entry.path())?;
            }
        }
    }

    let runtime_root = workspace_root.join("runtime");
    if runtime_root.is_dir() {
        if let Ok(entries) = fs::read_dir(&runtime_root) {
            for entry in entries.filter_map(Result::ok) {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with(".staging-")
                    || (name_str.starts_with('.') && name_str.contains(".old-"))
                {
                    remove_path_if_exists(&entry.path())?;
                }
            }
        }
    }

    if !keep_kit {
        remove_path_if_exists(&workspace_root.join("kit"))?;
        remove_path_if_exists(&workspace_root.join("runtime"))?;
    }

    Ok(())
}

/// End-to-end clean-room ACNH Wii U build & packaging orchestrator.
pub async fn run_acnh_build<F>(
    req: AcnhBuildRequest,
    cancel: Arc<AtomicBool>,
    on_progress: F,
) -> Result<AcnhBuildResult, String>
where
    F: FnMut(AcnhBuildProgress) + Send + 'static,
{
    let started_at = Instant::now();

    let mode = req.target_mode.trim().to_ascii_lowercase();
    let target_root = PathBuf::from(req.target_path.trim());
    let output_folder = sanitize_output_folder_name(req.wup_folder_name.as_deref(), &mode)
        .unwrap_or_else(|_| default_folder_name_for_mode(&mode).to_string());
    let preliminary_dest = compute_destination_path(&mode, &target_root, &output_folder);
    let emitter = ProgressEmitter::new(
        on_progress,
        started_at,
        preliminary_dest.to_string_lossy().to_string(),
    );

    match run_acnh_build_inner(req, Arc::clone(&cancel), emitter.clone(), started_at).await {
        Ok(result) => Ok(result),
        Err(err) => {
            let err_lower = err.to_ascii_lowercase();
            let is_cancelled = cancel.load(Ordering::Relaxed)
                || err_lower.contains("(cancelled)")
                || err_lower.contains("operation cancelled");
            let terminal_stage = if is_cancelled { "cancelled" } else { "error" };
            emitter.emit_terminal_once(terminal_stage, err.clone());
            Err(err)
        }
    }
}

async fn run_acnh_build_inner<F>(
    req: AcnhBuildRequest,
    cancel: Arc<AtomicBool>,
    emitter: ProgressEmitter<F>,
    started_at: Instant,
) -> Result<AcnhBuildResult, String>
where
    F: FnMut(AcnhBuildProgress) + Send + 'static,
{
    // -------------------------------------------------------------------------
    // Step 0: Early Validation (fail fast before any downloads or compilation!)
    // -------------------------------------------------------------------------
    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }
    emitter.emit("inspecting", 0.5, 0, 0, 0, "Проверка параметров сборки...");

    let target_mode = req.target_mode.trim().to_ascii_lowercase();
    if !matches!(target_mode.as_str(), "sd_auto" | "folder" | "decrypt") {
        return Err(format!(
            "Неизвестный режим назначения '{}'. Поддерживаются: sd_auto, folder, decrypt.",
            req.target_mode
        ));
    }

    let target_path_trimmed = req.target_path.trim();
    if target_path_trimmed.is_empty() {
        return Err("Не выбрана SD-карта или папка назначения.".to_string());
    }
    let target_root = PathBuf::from(target_path_trimmed);
    if target_mode == "sd_auto" {
        if !target_root.exists() || !target_root.is_dir() {
            return Err(format!(
                "Целевой каталог недоступен или SD-карта отключена: {}",
                target_root.display()
            ));
        }
    } else if target_root.exists() && !target_root.is_dir() {
        return Err(format!(
            "Целевой путь существует, но не является каталогом: {}",
            target_root.display()
        ));
    }

    let wup_folder_name =
        sanitize_output_folder_name(req.wup_folder_name.as_deref(), &target_mode)?;
    let final_dest_path = compute_destination_path(&target_mode, &target_root, &wup_folder_name);

    // Validate Wii U Common Key / otp.bin immediately whenever WUP packing is requested
    let common_key: Option<[u8; 16]> = if target_mode != "decrypt" {
        let raw_key = req
            .otp_or_common_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                "Для упаковки установочного пакета необходим файл otp.bin или ключ Wii U (32 hex-символа). Для распакованного пакета без ключей выберите соответствующий режим."
                    .to_string()
            })?;
        let key = wup_pack::load_common_key(raw_key).map_err(|e| {
            format!("Ошибка проверки Wii U Common Key / otp.bin: {e}")
        })?;
        Some(key)
    } else {
        None
    };

    let workspace_root = kit::default_workspace_root();
    kit::ensure_workspace_dir(&workspace_root)?;
    let _workspace_lock = WorkspaceLockGuard::acquire(&workspace_root)?;

    // Reject overlapping destination/workspace paths BEFORE creating any target directories.
    wup_pack::ensure_non_overlapping_dirs(
        &workspace_root,
        &final_dest_path,
        "Рабочая папка сборки",
        "Папка назначения",
    )?;

    if matches!(target_mode.as_str(), "folder" | "decrypt") && !target_root.exists() {
        fs::create_dir_all(&target_root).map_err(|e| {
            format!(
                "Не удалось создать целевой каталог '{}': {e}",
                target_root.display()
            )
        })?;
    }

    // Check either cached game build (runtime-only update) or Switch v1.0.0 source (full build)
    let mut resolved_prod_keys: Option<PathBuf> = None;
    let mut source_is_unpacked_folder = false;
    let source_path = PathBuf::from(req.source_path.trim());

    if req.runtime_only_update {
        let cache = inspect_cache_status_at(&workspace_root);
        if !cache.can_fast_update_runtime {
            if cache.has_cached_game_build {
                return Err(
                    "Быстрое обновление Runtime недоступно: кэш сборки устарел или несовместим с текущим комплектом (требуется пересборка шейдеров, заставки или ABI acnh_rt.def). Выполните полную сборку."
                        .to_string(),
                );
            }
            let work_dir = workspace_root.join("work");
            let has_meta = has_cached_meta_binaries(&work_dir);
            let has_exefs = has_cached_exefs_files(&work_dir);
            return Err(format!(
                "Быстрое обновление Runtime недоступно: в кэше нет полной собранной игры (RPL: {}/{}, шейдеры: {}, RomFS: {}, meta: {}, ExeFS: {}). Сначала выполните полную сборку.",
                cache.cached_rpls_count,
                EXPECTED_GAME_RPL_COUNT,
                if cache.has_cached_shaders { "да" } else { "нет" },
                if cache.has_cached_romfs { "да" } else { "нет" },
                if has_meta { "да" } else { "нет" },
                if has_exefs { "да" } else { "нет" },
            ));
        }
    } else {
        if req.source_path.trim().is_empty() {
            return Err("Не указан путь к дампу Nintendo Switch (NSP / XCI / папка).".to_string());
        }
        if !source_path.exists() {
            return Err(format!(
                "Источник Nintendo Switch не найден: {}",
                source_path.display()
            ));
        }

        let explicit_keys = req
            .prod_keys_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        if let Some(ref kp) = explicit_keys {
            if !kp.is_file() {
                return Err(format!("Указанный файл prod.keys не найден: {}", kp.display()));
            }
        }

        emitter.emit(
            "inspecting",
            1.0,
            0,
            0,
            0,
            "Проверка исходного дампа Animal Crossing: New Horizons v1.0.0...",
        );

        let src_clone = source_path.clone();
        let keys_clone = explicit_keys.clone();
        let (discovered_keys, inspection) = tokio::task::spawn_blocking(move || {
            let discovered =
                switch_ingest::discover_prod_keys(&src_clone, keys_clone.as_deref());
            let insp = switch_ingest::inspect_switch_source(
                &src_clone,
                discovered.as_deref().or(keys_clone.as_deref()),
            )?;
            Ok::<_, String>((discovered, insp))
        })
        .await
        .map_err(|e| format!("Ошибка потока проверки источника Switch: {e}"))??;

        resolved_prod_keys = discovered_keys
            .or(explicit_keys)
            .or_else(|| inspection.detected_prod_keys_path.as_ref().map(PathBuf::from));
        source_is_unpacked_folder =
            source_path.is_dir() && inspection.detected_format.eq_ignore_ascii_case("folder");

        if inspection.needs_prod_keys && resolved_prod_keys.is_none() {
            return Err(
                "Для расшифровки файла Nintendo Switch (NSP/XCI) требуется ваш файл prod.keys. Укажите путь к prod.keys или положите его рядом с образом игры."
                    .to_string(),
            );
        }

        if !inspection.is_valid_v100 && !inspection.verification_deferred {
            let detail = if !inspection.message.trim().is_empty() {
                inspection.message.trim().to_string()
            } else {
                "Источник не совпадает с поддерживаемой версией Animal Crossing: New Horizons v1.0.0."
                    .to_string()
            };
            return Err(detail);
        }
    }

    let local_kit_path = req
        .local_kit_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let has_kit = local_kit_path.is_some() || kit::has_installed_kit(&workspace_root).0;
    let reusable_switch_dump_bytes = if !req.runtime_only_update && source_path.is_file() {
        estimate_reusable_switch_dump_bytes(
            &source_path,
            &workspace_root.join("work").join("switch_dump"),
            switch_ingest::EXPECTED_MAIN_SHA256,
            switch_ingest::EXPECTED_SDK_SHA256,
        )
    } else {
        0
    };

    // Free disk space check (workspace + target)
    check_free_disk_space(
        &workspace_root,
        &target_root,
        &final_dest_path,
        &target_mode,
        req.runtime_only_update,
        has_kit,
        reusable_switch_dump_bytes,
    )?;

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    // -------------------------------------------------------------------------
    // Step 1: Resolve Clean-Room Kit + Wii U Runtime Pack
    // -------------------------------------------------------------------------
    let (kit_lo, kit_hi) = if req.runtime_only_update {
        (5.0, 25.0)
    } else {
        (2.0, 10.0)
    };
    emitter.emit(
        "downloading_kit",
        kit_lo,
        0,
        0,
        0,
        "Проверка и загрузка компонентов сборки...",
    );

    let emitter_kit = emitter.clone();
    let resolved_kit: ResolvedKit = kit::ensure_clean_room_kit(
        &workspace_root,
        local_kit_path.as_deref(),
        req.kit_manifest_file.as_deref(),
        Arc::clone(&cancel),
        move |cur, total, speed, detail| {
            let frac = if total > 0 {
                (cur as f64 / total as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pct = kit_lo + frac * (kit_hi - kit_lo);
            emitter_kit.emit("downloading_kit", pct, cur, total, speed, detail);
        },
    )
    .await?;

    emitter.emit(
        "downloading_kit",
        kit_hi,
        1,
        1,
        0,
        format!(
            "Комплект v{} и {} готовы.",
            resolved_kit.kit_version,
            kit::format_runtime_ui_label(&resolved_kit.runtime_version)
        ),
    );

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    // -------------------------------------------------------------------------
    // Step 2: Switch Source Extraction & SHA-256 Verification (Full build only)
    // -------------------------------------------------------------------------
    let work_dir = workspace_root.join("work");
    let out_title_dir = work_dir.join("title");
    fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Не удалось создать рабочий каталог '{}': {e}", work_dir.display()))?;

    let dump_dir = work_dir.join("switch_dump");
    let extracted_dump: Option<ExtractedSwitchDump> = if !req.runtime_only_update {
        emitter.emit(
            "extracting_switch",
            10.0,
            0,
            0,
            0,
            "Извлечение и проверка SHA-256 дампа Switch v1.0.0...",
        );

        let src_for_extract = source_path.clone();
        let dump_dir_for_extract = dump_dir.clone();
        let keys_for_extract = resolved_prod_keys.clone();
        let cancel_for_extract = Arc::clone(&cancel);
        let emitter_extract = emitter.clone();

        let dump = tokio::task::spawn_blocking(move || {
            if source_is_unpacked_folder {
                // Unpacked folder source is read directly in place; reclaim any stale
                // work/switch_dump/ (~6.31 GiB) upfront.
                remove_path_if_exists(&dump_dir_for_extract)?;
            } else if src_for_extract.is_file() {
                if let Some(reused) = try_reuse_cached_switch_dump(
                    &src_for_extract,
                    &dump_dir_for_extract,
                    switch_ingest::EXPECTED_MAIN_SHA256,
                    switch_ingest::EXPECTED_SDK_SHA256,
                    &cancel_for_extract,
                )? {
                    emitter_extract.emit(
                        "extracting_switch",
                        20.0,
                        1,
                        1,
                        0,
                        "Используется проверенный кэш дампа Switch v1.0.0.",
                    );
                    return Ok::<_, String>(reused);
                }
                // Cache miss: reclaim old work/switch_dump/ upfront BEFORE extracting
                // so we never double-copy 6.31 GiB on top of a previous extraction.
                remove_path_if_exists(&dump_dir_for_extract)?;
            } else {
                remove_path_if_exists(&dump_dir_for_extract)?;
            }

            let mut progress_cb = |cur: u64, total: u64, detail: &str| {
                let frac = if total > 0 {
                    (cur as f64 / total as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pct = 10.0 + frac * 10.0;
                emitter_extract.emit("extracting_switch", pct, cur, total, 0, detail);
            };
            let extracted = switch_ingest::extract_switch_source(
                &src_for_extract,
                keys_for_extract.as_deref(),
                &dump_dir_for_extract,
                &cancel_for_extract,
                &mut progress_cb,
            )?;

            // Defense-in-depth SHA-256 check against v1.0.0 golden hashes
            if !extracted
                .main_sha256
                .eq_ignore_ascii_case(switch_ingest::EXPECTED_MAIN_SHA256)
            {
                return Err(format!(
                    "SHA-256 исполняемого файла 'main' не соответствует ACNH v1.0.0 (ожидалось {}, получено {})",
                    switch_ingest::EXPECTED_MAIN_SHA256,
                    extracted.main_sha256
                ));
            }
            if !extracted
                .sdk_sha256
                .eq_ignore_ascii_case(switch_ingest::EXPECTED_SDK_SHA256)
            {
                return Err(format!(
                    "SHA-256 модуля 'sdk' не соответствует ACNH v1.0.0 (ожидалось {}, получено {})",
                    switch_ingest::EXPECTED_SDK_SHA256,
                    extracted.sdk_sha256
                ));
            }

            if src_for_extract.is_file() && extracted.exefs_dir.starts_with(&dump_dir_for_extract) {
                let _ = write_switch_dump_manifest_atomic(
                    &src_for_extract,
                    &dump_dir_for_extract,
                    &extracted,
                );
            }

            Ok::<_, String>(extracted)
        })
        .await
        .map_err(|e| format!("Ошибка потока извлечения дампа Switch: {e}"))??;

        emitter.emit(
            "extracting_switch",
            20.0,
            1,
            1,
            0,
            "Дамп Switch v1.0.0 проверен и готов к сборке.",
        );
        Some(dump)
    } else {
        // Reclaim any stale work/switch_dump/ left by an interrupted full build before
        // staging runtime updates or WUP archives.
        let _ = remove_path_if_exists(&dump_dir);
        None
    };

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    // -------------------------------------------------------------------------
    // Step 3: Spawn Clean-Room Python Pipeline & Stream JSON Progress
    // -------------------------------------------------------------------------
    run_python_pipeline(
        &resolved_kit,
        &work_dir,
        &out_title_dir,
        req.runtime_only_update,
        extracted_dump.as_ref(),
        req.jobs,
        Arc::clone(&cancel),
        &emitter,
    )
    .await?;

    // Verify staged Wii U title layout & Cafe OS meta/bootMovie.h264 before packing/copying
    for sub in ["code", "content", "meta"] {
        let p = out_title_dir.join(sub);
        if !p.is_dir() {
            return Err(format!(
                "Скрипт сборки завершился без создания каталога '{}'",
                p.display()
            ));
        }
    }
    validate_boot_movie_h264(&out_title_dir.join("meta").join("bootMovie.h264"))?;

    // Reclaim Switch dump staging bytes (~6-7 GiB) now that Stage 3 staged work/title & work/exefs
    if !req.runtime_only_update {
        let _ = remove_path_if_exists(&work_dir.join("switch_dump"));
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    // -------------------------------------------------------------------------
    // Step 4: Final Output by target_mode (staged atomically via sibling .tmp-<pid>)
    // -------------------------------------------------------------------------
    let out_start_pct = if req.runtime_only_update { 45.0 } else { 88.0 };
    let staged_title_bytes = dir_size_bytes(&out_title_dir);
    let side_by_side_needed = staged_title_bytes.saturating_add(512 * 1024 * 1024);

    let (bytes_written, files_written, tmd_sha256) = match target_mode.as_str() {
        "decrypt" => {
            emitter.emit(
                "copying_sd",
                out_start_pct,
                0,
                0,
                0,
                "Проверка целостности и копирование распакованного пакета...",
            );

            // Validate complete Wii U title tree BEFORE verified copy.
            let title_pre_check = out_title_dir.clone();
            tokio::task::spawn_blocking(move || wup_pack::validate_title_dir(&title_pre_check))
                .await
                .map_err(|e| format!("Ошибка потока проверки дерева титула: {e}"))??;

            let (tmp_dest, mut tmp_guard) = prepare_atomic_dest_staging(
                &target_root,
                &final_dest_path,
                side_by_side_needed,
            )?;

            let src_dir = out_title_dir.clone();
            let dst_dir = tmp_dest.clone();
            let cancel_copy = Arc::clone(&cancel);
            let emitter_copy = emitter.clone();

            let (bytes, files, final_total) = tokio::task::spawn_blocking(move || {
                let mut speed_tracker = TransferSpeedTracker::new(Instant::now());
                let mut last_pass: u8 = 0;
                let mut max_pct: f64 = out_start_pct;
                let mut last_total: u64 = 0;
                let mut cb = |cur: u64, total: u64, raw_label: &str| {
                    last_total = total;
                    let now = Instant::now();
                    let (pass_idx, overall_frac, detail) =
                        map_verified_copy_progress(cur, total, raw_label, false);
                    let pass_changed = pass_idx != last_pass;
                    if pass_changed {
                        last_pass = pass_idx;
                        speed_tracker = TransferSpeedTracker::new_with_offset(now, cur);
                    }
                    let speed_bps = speed_tracker.sample_at(now, cur);
                    if !pass_changed && !speed_tracker.should_emit_at(now, cur, total) {
                        return;
                    }
                    if pass_changed {
                        let _ = speed_tracker.should_emit_at(now, cur, total);
                    }
                    let pct = (out_start_pct
                        + overall_frac * (COPY_PROGRESS_MAX_PCT - out_start_pct))
                        .max(max_pct);
                    max_pct = pct;
                    emitter_copy.emit("copying_sd", pct, cur, total, speed_bps, detail);
                };
                let (bytes, files) =
                    wup_pack::copy_dir_verified(&src_dir, &dst_dir, &cancel_copy, &mut cb)?;
                Ok::<_, String>((bytes, files, last_total.max(bytes)))
            })
            .await
            .map_err(|e| format!("Ошибка потока копирования расшифрованной игры: {e}"))??;

            emitter.emit(
                "copying_sd",
                99.5,
                final_total,
                final_total,
                0,
                "Завершение записи и проверка файлов…",
            );

            // Validate complete Wii U title tree AFTER verified copy (before atomic swap).
            let title_post_check = tmp_dest.clone();
            tokio::task::spawn_blocking(move || wup_pack::validate_title_dir(&title_post_check))
                .await
                .map_err(|e| format!("Ошибка потока проверки скопированного титула: {e}"))??;

            atomic_swap_dir(&tmp_dest, &final_dest_path)?;
            tmp_guard.disarm();

            let scrub_dest = final_dest_path.clone();
            let _ = tokio::task::spawn_blocking(move || {
                crate::drives::scrub_macos_junk_on_path(&scrub_dest);
                crate::drives::sync_parent_dir(&scrub_dest);
            })
            .await;

            (bytes, files, None)
        }
        "folder" => {
            let key = common_key.ok_or_else(|| "Wii U Common Key отсутствует".to_string())?;
            let pack_hi = out_start_pct + (100.0 - out_start_pct) * 0.72;

            emitter.emit(
                "packing_wup",
                out_start_pct,
                0,
                0,
                0,
                format!("Упаковка WUP в папку {}...", wup_folder_name),
            );

            let (tmp_dest, mut tmp_guard) = prepare_atomic_dest_staging(
                &target_root,
                &final_dest_path,
                side_by_side_needed,
            )?;

            let src_title = out_title_dir.clone();
            let dst_wup = tmp_dest.clone();
            let cancel_pack = Arc::clone(&cancel);
            let emitter_pack = emitter.clone();

            let pack_res = tokio::task::spawn_blocking(move || {
                let mut speed_tracker = TransferSpeedTracker::new(Instant::now());
                let mut last_pass: u8 = 0;
                let mut max_pct: f64 = out_start_pct;
                let mut cb = |cur: u64, total: u64, raw_label: &str| {
                    let now = Instant::now();
                    let (pass_idx, overall_frac, detail) =
                        map_wup_pack_progress(cur, total, raw_label);
                    let pass_changed = pass_idx != last_pass;
                    if pass_changed {
                        last_pass = pass_idx;
                        speed_tracker = TransferSpeedTracker::new_with_offset(now, cur);
                    }
                    let speed_bps = speed_tracker.sample_at(now, cur);
                    if !pass_changed && !speed_tracker.should_emit_at(now, cur, total) {
                        return;
                    }
                    if pass_changed {
                        let _ = speed_tracker.should_emit_at(now, cur, total);
                    }
                    let pct = (out_start_pct + overall_frac * (pack_hi - out_start_pct))
                        .max(max_pct);
                    max_pct = pct;
                    emitter_pack.emit("packing_wup", pct, cur, total, speed_bps, detail);
                };
                wup_pack::pack_title_to_wup(&src_title, &dst_wup, &key, &cancel_pack, &mut cb)
            })
            .await
            .map_err(|e| format!("Ошибка потока упаковки WUP: {e}"))??;

            if cancel.load(Ordering::Relaxed) {
                return Err("Сборка отменена пользователем (cancelled)".to_string());
            }

            emitter.emit(
                "verifying_wup",
                pack_hi,
                0,
                pack_res.content_count as u64,
                0,
                "Криптографическая проверка WUP-пакета...",
            );

            let verify_wup = tmp_dest.clone();
            let verify_title = out_title_dir.clone();
            let cancel_verify = Arc::clone(&cancel);
            let verified_files = tokio::task::spawn_blocking(move || {
                wup_pack::verify_wup_dir(&verify_wup, &verify_title, &key, &cancel_verify)
            })
            .await
            .map_err(|e| format!("Ошибка потока проверки WUP: {e}"))??;

            atomic_swap_dir(&tmp_dest, &final_dest_path)?;
            tmp_guard.disarm();

            let scrub_dest = final_dest_path.clone();
            let _ = tokio::task::spawn_blocking(move || {
                crate::drives::scrub_macos_junk_on_path(&scrub_dest);
                crate::drives::sync_parent_dir(&scrub_dest);
            })
            .await;

            let actual_files = count_files_in_dir(&final_dest_path);
            emitter.emit(
                "verifying_wup",
                99.5,
                verified_files as u64,
                verified_files as u64,
                0,
                format!("WUP-пакет проверен ({actual_files} файлов)."),
            );

            (
                pack_res.total_wup_bytes,
                actual_files,
                Some(pack_res.tmd_sha256),
            )
        }
        "sd_auto" => {
            let key = common_key.ok_or_else(|| "Wii U Common Key отсутствует".to_string())?;
            let span = 100.0 - out_start_pct;
            let pack_hi = out_start_pct + span * 0.45;
            let verify_hi = out_start_pct + span * 0.60;

            let wup_stage_dir = work_dir.join("wup_stage");
            remove_path_if_exists(&wup_stage_dir)?;
            fs::create_dir_all(&wup_stage_dir)
                .map_err(|e| format!("Не удалось создать временную папку WUP: {e}"))?;
            // RAII drop guard guarantees ~6.5 GiB staging dir is always reclaimed even on early `?`
            let _wup_stage_guard = DirCleanupGuard::new(wup_stage_dir.clone());

            emitter.emit(
                "packing_wup",
                out_start_pct,
                0,
                0,
                0,
                "Шифрование и сборка WUP-пакета на локальном диске...",
            );

            let src_title = out_title_dir.clone();
            let stage_dir_pack = wup_stage_dir.clone();
            let cancel_pack = Arc::clone(&cancel);
            let emitter_pack = emitter.clone();

            let pack_res = tokio::task::spawn_blocking(move || {
                let mut speed_tracker = TransferSpeedTracker::new(Instant::now());
                let mut last_pass: u8 = 0;
                let mut max_pct: f64 = out_start_pct;
                let mut cb = |cur: u64, total: u64, raw_label: &str| {
                    let now = Instant::now();
                    let (pass_idx, overall_frac, detail) =
                        map_wup_pack_progress(cur, total, raw_label);
                    let pass_changed = pass_idx != last_pass;
                    if pass_changed {
                        last_pass = pass_idx;
                        speed_tracker = TransferSpeedTracker::new_with_offset(now, cur);
                    }
                    let speed_bps = speed_tracker.sample_at(now, cur);
                    if !pass_changed && !speed_tracker.should_emit_at(now, cur, total) {
                        return;
                    }
                    if pass_changed {
                        let _ = speed_tracker.should_emit_at(now, cur, total);
                    }
                    let pct = (out_start_pct + overall_frac * (pack_hi - out_start_pct))
                        .max(max_pct);
                    max_pct = pct;
                    emitter_pack.emit("packing_wup", pct, cur, total, speed_bps, detail);
                };
                wup_pack::pack_title_to_wup(
                    &src_title,
                    &stage_dir_pack,
                    &key,
                    &cancel_pack,
                    &mut cb,
                )
            })
            .await
            .map_err(|e| format!("Ошибка потока упаковки WUP: {e}"))??;

            if cancel.load(Ordering::Relaxed) {
                return Err("Сборка отменена пользователем (cancelled)".to_string());
            }

            emitter.emit(
                "verifying_wup",
                pack_hi,
                0,
                pack_res.content_count as u64,
                0,
                "Проверка целостности WUP-пакета перед записью на SD...",
            );

            let stage_dir_verify = wup_stage_dir.clone();
            let title_dir_verify = out_title_dir.clone();
            let cancel_verify = Arc::clone(&cancel);
            let verified_count = tokio::task::spawn_blocking(move || {
                wup_pack::verify_wup_dir(&stage_dir_verify, &title_dir_verify, &key, &cancel_verify)
            })
            .await
            .map_err(|e| format!("Ошибка потока проверки WUP: {e}"))??;

            emitter.emit(
                "verifying_wup",
                verify_hi,
                verified_count as u64,
                verified_count as u64,
                0,
                "WUP-пакет проверен. Копирование на SD-карту...",
            );

            if cancel.load(Ordering::Relaxed) {
                return Err("Сборка отменена пользователем (cancelled)".to_string());
            }

            let install_parent = target_root.join("install");
            fs::create_dir_all(&install_parent).map_err(|e| {
                format!(
                    "Не удалось создать каталог '{}': {e}",
                    install_parent.display()
                )
            })?;
            let sd_needed = pack_res.total_wup_bytes.saturating_add(128 * 1024 * 1024);
            let (tmp_sd_dest, mut tmp_sd_guard) =
                prepare_atomic_dest_staging(&install_parent, &final_dest_path, sd_needed)?;

            let stage_dir_copy = wup_stage_dir.clone();
            let sd_dest_copy = tmp_sd_dest.clone();
            let cancel_copy = Arc::clone(&cancel);
            let emitter_copy = emitter.clone();

            let (copied_bytes, copied_files, final_total) = tokio::task::spawn_blocking(move || {
                let mut speed_tracker = TransferSpeedTracker::new(Instant::now());
                let mut last_pass: u8 = 0;
                let mut max_pct: f64 = verify_hi;
                let mut last_total: u64 = 0;
                let mut cb = |cur: u64, total: u64, raw_label: &str| {
                    last_total = total;
                    let now = Instant::now();
                    let (pass_idx, overall_frac, detail) =
                        map_verified_copy_progress(cur, total, raw_label, true);
                    let pass_changed = pass_idx != last_pass;
                    if pass_changed {
                        last_pass = pass_idx;
                        speed_tracker = TransferSpeedTracker::new_with_offset(now, cur);
                    }
                    let speed_bps = speed_tracker.sample_at(now, cur);
                    if !pass_changed && !speed_tracker.should_emit_at(now, cur, total) {
                        return;
                    }
                    if pass_changed {
                        let _ = speed_tracker.should_emit_at(now, cur, total);
                    }
                    let pct = (verify_hi + overall_frac * (COPY_PROGRESS_MAX_PCT - verify_hi))
                        .max(max_pct);
                    max_pct = pct;
                    emitter_copy.emit("copying_sd", pct, cur, total, speed_bps, detail);
                };
                let (bytes, files) =
                    wup_pack::copy_dir_verified(&stage_dir_copy, &sd_dest_copy, &cancel_copy, &mut cb)?;
                Ok::<_, String>((bytes, files, last_total.max(bytes)))
            })
            .await
            .map_err(|e| format!("Ошибка потока копирования на SD-карту: {e}"))??;

            emitter.emit(
                "copying_sd",
                99.5,
                final_total,
                final_total,
                0,
                "Завершение записи и проверка файлов…",
            );

            atomic_swap_dir(&tmp_sd_dest, &final_dest_path)?;
            tmp_sd_guard.disarm();

            let scrub_dest = final_dest_path.clone();
            let _ = tokio::task::spawn_blocking(move || {
                crate::drives::scrub_macos_junk_on_path(&scrub_dest);
                crate::drives::sync_parent_dir(&scrub_dest);
            })
            .await;

            (copied_bytes, copied_files, Some(pack_res.tmd_sha256))
        }
        _ => unreachable!(),
    };

    // -------------------------------------------------------------------------
    // Step 5: Emit Done & Return Result
    // -------------------------------------------------------------------------
    let elapsed_seconds = (started_at.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    let destination_path = final_dest_path.to_string_lossy().to_string();

    emitter.emit(
        "done",
        100.0,
        files_written as u64,
        files_written as u64,
        0,
        if req.runtime_only_update {
            format!(
                "{} успешно обновлён за {:.1} сек!",
                kit::format_runtime_ui_label(&resolved_kit.runtime_version),
                elapsed_seconds
            )
        } else {
            format!(
                "Сборка Animal Crossing: New Horizons для Wii U завершена ({} файлов).",
                files_written
            )
        },
    );

    Ok(AcnhBuildResult {
        destination_path,
        target_mode,
        runtime_version: resolved_kit.runtime_version,
        was_runtime_only_update: req.runtime_only_update,
        bytes_written,
        files_written,
        elapsed_seconds,
        tmd_sha256,
    })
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

fn absolutize_path(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    strip_windows_verbatim_prefix(fs::canonicalize(&abs).unwrap_or(abs))
}

fn build_sanitized_pipeline_path(abs_kit_dir: &Path, abs_python_bin: &Path) -> Option<std::ffi::OsString> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !dirs.iter().any(|existing| existing == &p) {
            dirs.push(p);
        }
    };

    if let Some(py_parent) = abs_python_bin.parent() {
        push_unique(py_parent.to_path_buf());
    }
    let kit_bin = abs_kit_dir.join("bin");
    if kit_bin.is_dir() {
        push_unique(kit_bin);
    }
    let bundled_dkp = abs_kit_dir.join("devkitpro");
    let dkp_tools_bin = bundled_dkp.join("tools").join("bin");
    if dkp_tools_bin.is_dir() {
        push_unique(dkp_tools_bin);
    }
    let dkp_ppc_bin = bundled_dkp.join("devkitPPC").join("bin");
    if dkp_ppc_bin.is_dir() {
        push_unique(dkp_ppc_bin);
    }

    // If devkitPro is NOT bundled inside the kit, keep external DEVKITPRO tool dirs reachable
    // for local developer builds while keeping PATH free of arbitrary user pollution.
    if !bundled_dkp.is_dir() {
        if let Some(host_dkp) = std::env::var_os("DEVKITPRO") {
            let dkp = PathBuf::from(host_dkp);
            for sub in [dkp.join("tools").join("bin"), dkp.join("devkitPPC").join("bin")] {
                if sub.is_dir() {
                    push_unique(sub);
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let sys_root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        push_unique(sys_root.join("System32"));
        push_unique(sys_root.clone());
        push_unique(sys_root.join("System32").join("Wbem"));
        push_unique(
            sys_root
                .join("System32")
                .join("WindowsPowerShell")
                .join("v1.0"),
        );
    }
    #[cfg(target_os = "macos")]
    {
        for sys_dir in [
            "/usr/bin",
            "/bin",
            "/usr/sbin",
            "/sbin",
            "/opt/homebrew/bin",
            "/usr/local/bin",
        ] {
            push_unique(PathBuf::from(sys_dir));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for sys_dir in ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
            push_unique(PathBuf::from(sys_dir));
        }
    }

    std::env::join_paths(dirs).ok()
}

const PIPELINE_STRIPPED_ENV_VARS: [&str; 25] = [
    "PYTHONPATH",
    "PYTHONHOME",
    "PYTHONUSERBASE",
    "PYTHONSTARTUP",
    "PYTHONINSPECT",
    "PYTHONCASEOK",
    "PYTHONLEGACYWINDOWSFSENCODING",
    "PYTHONLEGACYWINDOWSSTDIO",
    "VIRTUAL_ENV",
    "CONDA_PREFIX",
    "CONDA_PYTHON_EXE",
    "CPATH",
    "C_INCLUDE_PATH",
    "CPLUS_INCLUDE_PATH",
    "LIBRARY_PATH",
    "GCC_EXEC_PREFIX",
    "COMPILER_PATH",
    "CFLAGS",
    "CXXFLAGS",
    "LDFLAGS",
    "CPPFLAGS",
    "LD_LIBRARY_PATH",
    "DYLD_LIBRARY_PATH",
    "DYLD_FALLBACK_LIBRARY_PATH",
    "DYLD_INSERT_LIBRARIES",
];

#[allow(clippy::too_many_arguments)]
async fn run_python_pipeline<F>(
    resolved_kit: &ResolvedKit,
    work_dir: &Path,
    out_title_dir: &Path,
    runtime_only: bool,
    extracted_dump: Option<&ExtractedSwitchDump>,
    jobs: Option<usize>,
    cancel: Arc<AtomicBool>,
    emitter: &ProgressEmitter<F>,
) -> Result<(), String>
where
    F: FnMut(AcnhBuildProgress) + Send + 'static,
{
    let initial_stage = if runtime_only {
        "staging_title"
    } else {
        "lifting_code"
    };
    let initial_pct = if runtime_only { 25.0 } else { 20.0 };
    emitter.emit(
        initial_stage,
        initial_pct,
        0,
        0,
        0,
        if runtime_only {
            "Быстрое обновление Runtime и пересборка дерева титула..."
        } else {
            "Запуск сборки ACNH..."
        },
    );

    let abs_kit_dir = absolutize_path(&resolved_kit.kit_dir);
    let abs_runtime_dir = absolutize_path(&resolved_kit.runtime_dir);
    let abs_work_dir = absolutize_path(work_dir);
    let abs_out_title_dir = absolutize_path(out_title_dir);
    let abs_pipeline_script = absolutize_path(&resolved_kit.pipeline_script);
    let abs_python_bin = absolutize_path(&resolved_kit.python_bin);

    let work_tmp_dir = abs_work_dir.join("tmp");
    fs::create_dir_all(&work_tmp_dir).map_err(|e| {
        format!(
            "Не удалось создать временный каталог сборки '{}': {e}",
            work_tmp_dir.display()
        )
    })?;

    let is_bundled_py = kit::is_bundled_python(&abs_kit_dir, &abs_python_bin);

    let mut cmd = Command::new(&abs_python_bin);
    cmd.arg("-u");
    if is_bundled_py {
        cmd.arg("-s");
    }
    cmd.arg(&abs_pipeline_script)
        .arg("--kit-dir")
        .arg(&abs_kit_dir)
        .arg("--runtime-dir")
        .arg(&abs_runtime_dir)
        .arg("--work-dir")
        .arg(&abs_work_dir)
        .arg("--out-title-dir")
        .arg(&abs_out_title_dir)
        .arg("--json-progress");

    if let Some(j) = jobs.filter(|&n| n > 0) {
        cmd.arg("--jobs").arg(j.to_string());
    }

    if runtime_only {
        cmd.arg("--runtime-only");
    } else if let Some(dump) = extracted_dump {
        cmd.arg("--exefs-dir")
            .arg(absolutize_path(&dump.exefs_dir))
            .arg("--romfs-dir")
            .arg(absolutize_path(&dump.romfs_dir));
        if let Some(ref icon_path) = dump.control_icon_path {
            cmd.arg("--control-icon").arg(absolutize_path(icon_path));
        }
    }

    for var in PIPELINE_STRIPPED_ENV_VARS {
        cmd.env_remove(var);
    }

    cmd.current_dir(&abs_work_dir)
        .env("PYTHONNOUSERSITE", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONUNBUFFERED", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .env("TMP", &work_tmp_dir)
        .env("TEMP", &work_tmp_dir)
        .env("TMPDIR", &work_tmp_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if let Some(sanitized_path) = build_sanitized_pipeline_path(&abs_kit_dir, &abs_python_bin) {
        cmd.env("PATH", sanitized_path);
    }

    let bundled_dkp = abs_kit_dir.join("devkitpro");
    if bundled_dkp.is_dir() {
        cmd.env("DEVKITPRO", &bundled_dkp);
        cmd.env("DEVKITPPC", bundled_dkp.join("devkitPPC"));
    }

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    #[cfg(unix)]
    {
        // Put child into its own process group so cancelling cleanly terminates
        // Python + all devkitPPC / GCC / maxwell_cli worker processes.
        cmd.process_group(0);
    }

    let mut child = cmd.spawn().map_err(|e| {
        format!(
            "Не удалось запустить скрипт сборки '{}' через '{}': {e}",
            abs_pipeline_script.display(),
            abs_python_bin.display()
        )
    })?;

    let child_pid = child.id();
    let _active_pid_guard = ActivePipelinePidGuard::register(child_pid);
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Не удалось перехватить stdout процесса сборки".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Не удалось перехватить stderr процесса сборки".to_string())?;

    // Drain stderr concurrently via raw bytes + lossy UTF-8 so non-UTF-8 output never deadlocks
    let mut stderr_task = tokio::spawn(async move {
        let mut reader = BufReader::new(stderr);
        let mut buf: Vec<u8> = Vec::new();
        let mut tail: VecDeque<String> = VecDeque::with_capacity(STDERR_TAIL_MAX_LINES);
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf).await {
                Ok(0) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&buf)
                        .trim_end_matches(['\r', '\n'])
                        .to_string();
                    push_bounded_line(&mut tail, line, STDERR_TAIL_MAX_LINES);
                }
                Err(e) => {
                    push_bounded_line(
                        &mut tail,
                        format!("stderr read error: {e}"),
                        STDERR_TAIL_MAX_LINES,
                    );
                    break;
                }
            }
        }
        tail
    });

    let mut stdout_reader = BufReader::new(stdout);
    let mut stdout_buf: Vec<u8> = Vec::new();
    let mut stdout_tail: VecDeque<String> = VecDeque::with_capacity(STDOUT_TAIL_MAX_LINES);
    let mut pipeline_error_detail: Option<String> = None;
    let mut max_emitted_pct = initial_pct;
    let mut cancel_ticker = tokio::time::interval(CANCEL_POLL_INTERVAL);
    cancel_ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut handle_stdout_line = |line: String| {
        if let Some(ev) = parse_pipeline_progress_line(&line) {
            if ev.event.as_deref().is_some_and(|e| e.eq_ignore_ascii_case("error")) {
                let diag = if ev.detail.trim().is_empty() {
                    format!("Ошибка этапа {}", ev.stage)
                } else {
                    format!("[{}] {}", ev.stage, ev.detail.trim())
                };
                pipeline_error_detail = Some(diag.clone());
                push_bounded_line(&mut stdout_tail, diag.clone(), STDOUT_TAIL_MAX_LINES);
                emitter.emit(
                    "error",
                    max_emitted_pct,
                    ev.stage_current,
                    ev.stage_total,
                    0,
                    diag,
                );
                return;
            }
            let canonical_stage = normalize_pipeline_stage(&ev.stage);
            let mapped_pct = map_pipeline_percent(canonical_stage, &ev, runtime_only);
            let pct = mapped_pct.max(max_emitted_pct);
            max_emitted_pct = pct;
            let detail = if ev.detail.trim().is_empty()
                && (ev.stage.eq_ignore_ascii_case("complete")
                    || ev
                        .event
                        .as_deref()
                        .is_some_and(|e| e.eq_ignore_ascii_case("complete")))
            {
                "Дерево титула Wii U собрано и проверено.".to_string()
            } else {
                ev.detail
            };
            emitter.emit(
                canonical_stage,
                pct,
                ev.stage_current,
                ev.stage_total,
                ev.speed_bytes_per_sec,
                detail,
            );
        } else if !line.trim().is_empty() {
            push_bounded_line(&mut stdout_tail, line, STDOUT_TAIL_MAX_LINES);
        }
    };

    let mut cancelled = false;
    loop {
        tokio::select! {
            _ = cancel_ticker.tick() => {
                if cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    terminate_child_tree(&mut child, child_pid).await;
                    break;
                }
            }
            // Note: `stdout_buf` is cleared ONLY after `Ok(_)` so partial bytes survive
            // cancellation of `read_until` when `cancel_ticker` wakes the select loop.
            next = stdout_reader.read_until(b'\n', &mut stdout_buf) => {
                match next {
                    Ok(0) => {
                        if !stdout_buf.is_empty() {
                            let line = String::from_utf8_lossy(&stdout_buf)
                                .trim_end_matches(['\r', '\n'])
                                .to_string();
                            stdout_buf.clear();
                            handle_stdout_line(line);
                        }
                        break;
                    }
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&stdout_buf)
                            .trim_end_matches(['\r', '\n'])
                            .to_string();
                        stdout_buf.clear();
                        handle_stdout_line(line);
                    }
                    Err(e) => {
                        stdout_buf.clear();
                        push_bounded_line(
                            &mut stdout_tail,
                            format!("stdout read error: {e}"),
                            STDOUT_TAIL_MAX_LINES,
                        );
                        break;
                    }
                }
            }
        }
    }

    // Explicitly close our stdout pipe read handle before waiting on the child process
    drop(stdout_reader);

    if cancelled {
        if tokio::time::timeout(Duration::from_secs(3), &mut stderr_task)
            .await
            .is_err()
        {
            stderr_task.abort();
        }
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    // Wait for process exit while continuing to poll cancel every 200ms
    let exit_status = loop {
        tokio::select! {
            _ = cancel_ticker.tick() => {
                if cancel.load(Ordering::Relaxed) {
                    terminate_child_tree(&mut child, child_pid).await;
                    if tokio::time::timeout(Duration::from_secs(3), &mut stderr_task)
                        .await
                        .is_err()
                    {
                        stderr_task.abort();
                    }
                    return Err("Сборка отменена пользователем (cancelled)".to_string());
                }
            }
            status_res = child.wait() => {
                break status_res.map_err(|e| format!("Ошибка ожидания завершения процесса сборки: {e}"))?;
            }
        }
    };

    let stderr_tail = match tokio::time::timeout(Duration::from_secs(3), &mut stderr_task).await {
        Ok(Ok(tail)) => tail,
        Ok(Err(_)) => VecDeque::new(),
        Err(_) => {
            stderr_task.abort();
            VecDeque::new()
        }
    };

    if cancel.load(Ordering::Relaxed) {
        return Err("Сборка отменена пользователем (cancelled)".to_string());
    }

    if !exit_status.success() {
        let code_str = exit_status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "сигнал".to_string());
        let diag = if let Some(ref structured) = pipeline_error_detail {
            structured.clone()
        } else if !stderr_tail.is_empty() {
            stderr_tail
                .iter()
                .rev()
                .take(15)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        } else if !stdout_tail.is_empty() {
            stdout_tail
                .iter()
                .rev()
                .take(15)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            "Подробный вывод отсутствует.".to_string()
        };
        return Err(format!(
            "Ошибка сборки (код {code_str}):\n{diag}"
        ));
    }

    Ok(())
}

async fn terminate_child_tree(child: &mut tokio::process::Child, pid_opt: Option<u32>) {
    if let Some(pid) = pid_opt {
        let _ = tokio::task::spawn_blocking(move || kill_process_tree(pid)).await;
    }
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_secs(3), child.wait()).await;
}

fn kill_process_tree(root_pid: u32) {
    // On Unix, send SIGKILL to the isolated child process group (-pid) BEFORE the sysinfo
    // sweep so all workers (devkitPPC / GCC / maxwell_cli) stop immediately without reparenting.
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        const SIGKILL: i32 = 9;
        if root_pid > 0 && root_pid <= i32::MAX as u32 {
            // SAFETY: Child was spawned with `process_group(0)` so `-root_pid` targets only
            // the child's own process group.
            unsafe {
                let _ = kill(-(root_pid as i32), SIGKILL);
            }
        }
    }

    // On Windows, run resolved `%SystemRoot%\System32\taskkill.exe /T /F` BEFORE sysinfo sweep
    // while `root_pid` is still in the process table so the entire tree is terminated.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let taskkill_bin = std::env::var_os("SystemRoot")
            .map(|sr| PathBuf::from(sr).join("System32").join("taskkill.exe"))
            .filter(|p| p.is_file())
            .or_else(|| {
                let fallback = PathBuf::from(r"C:\Windows\System32\taskkill.exe");
                fallback.is_file().then_some(fallback)
            })
            .unwrap_or_else(|| PathBuf::from("taskkill.exe"));
        let _ = std::process::Command::new(taskkill_bin)
            .args(["/PID", &root_pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    // Walk process tree via sysinfo and kill any remaining descendants bottom-up
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );

    let root = Pid::from_u32(root_pid);
    let mut order: Vec<Pid> = vec![root];
    let mut visited: HashSet<Pid> = HashSet::new();
    visited.insert(root);

    let mut idx = 0;
    while idx < order.len() {
        let parent_pid = order[idx];
        idx += 1;
        for (&pid, proc_info) in sys.processes() {
            if proc_info.parent() == Some(parent_pid) && visited.insert(pid) {
                order.push(pid);
            }
        }
    }

    for &pid in order.iter().rev() {
        if let Some(proc_info) = sys.process(pid) {
            let _ = proc_info.kill();
        }
    }

    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        const SIGKILL: i32 = 9;
        if root_pid > 0 && root_pid <= i32::MAX as u32 {
            unsafe {
                let _ = kill(-(root_pid as i32), SIGKILL);
            }
        }
    }
}

pub(crate) fn parse_pipeline_progress_line(line: &str) -> Option<PipelineProgressEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Accept either pure JSON objects (`{...}`) or lines prefixed with `JSON_PROGRESS:` / `PROGRESS:`
    let json_slice = if trimmed.starts_with('{') && trimmed.ends_with('}') {
        trimmed
    } else if let Some(rest) = trimmed
        .strip_prefix("JSON_PROGRESS:")
        .or_else(|| trimmed.strip_prefix("PROGRESS:"))
    {
        let candidate = rest.trim();
        if candidate.starts_with('{') && candidate.ends_with('}') {
            candidate
        } else {
            return None;
        }
    } else {
        return None;
    };

    let ev = serde_json::from_str::<PipelineProgressEvent>(json_slice).ok()?;
    if ev.stage.trim().is_empty() {
        return None;
    }
    Some(ev)
}

fn normalize_pipeline_stage(raw: &str) -> &str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "inspecting" | "verify_inputs" => "inspecting",
        "downloading_kit" => "downloading_kit",
        "extracting_switch" => "extracting_switch",
        "lifting_code" | "lift_code" | "lifting" | "lift" => "lifting_code",
        "compiling_rpls" | "compile_rpls" | "rpls" => "compiling_rpls",
        "compiling_shaders" | "build_shaders" | "compile_shaders" | "shaders" => {
            "compiling_shaders"
        }
        "converting_romfs" | "convert_romfs" | "romfs" => "converting_romfs",
        "staging_title" | "stage_title" | "staging" | "verify" | "complete" | "done" => {
            "staging_title"
        }
        "packing_wup" => "packing_wup",
        "verifying_wup" => "verifying_wup",
        "copying_sd" => "copying_sd",
        "error" => "error",
        "cancelled" => "cancelled",
        _ => "staging_title",
    }
}

pub(crate) fn map_pipeline_percent(
    stage: &str,
    ev: &PipelineProgressEvent,
    runtime_only: bool,
) -> f64 {
    let raw_stage = ev.stage.trim().to_ascii_lowercase();
    if raw_stage == "complete"
        || ev
            .event
            .as_deref()
            .is_some_and(|e| e.eq_ignore_ascii_case("complete"))
    {
        return if runtime_only { 45.0 } else { 88.0 };
    }

    let (lo, hi) = if raw_stage == "verify" {
        if runtime_only {
            (40.0, 45.0)
        } else {
            (86.0, 88.0)
        }
    } else if runtime_only {
        match stage {
            "staging_title" => (25.0, 45.0),
            _ => (25.0, 45.0),
        }
    } else {
        match stage {
            "inspecting" => (20.0, 21.0),
            "lifting_code" => (21.0, 30.0),
            "compiling_rpls" => (30.0, 58.0),
            "compiling_shaders" => (58.0, 72.0),
            "converting_romfs" => (72.0, 84.0),
            "staging_title" => (84.0, 86.0),
            _ => (20.0, 88.0),
        }
    };

    if ev.stage_total > 0 {
        let frac = (ev.stage_current as f64 / ev.stage_total as f64).clamp(0.0, 1.0);
        return lo + frac * (hi - lo);
    }

    if let Some(raw_pct) = ev.percent {
        if raw_pct.is_finite() {
            let frac = (raw_pct / 100.0).clamp(0.0, 1.0);
            return lo + frac * (hi - lo);
        }
    }

    lo
}

fn default_folder_name_for_mode(target_mode: &str) -> &'static str {
    if target_mode == "decrypt" {
        DEFAULT_DECRYPTED_FOLDER_NAME
    } else {
        DEFAULT_WUP_FOLDER_NAME
    }
}

fn validate_output_folder_segment(trimmed: &str) -> Result<String, String> {
    if trimmed.starts_with('.') || !trimmed.is_ascii() || trimmed.len() > 128 {
        return Err(format!(
            "Некорректное имя выходной папки '{trimmed}' (допускается только ASCII до 128 символов, без ведущей точки)"
        ));
    }
    wup_pack::validate_fat32_segment(trimmed)
        .map_err(|e| format!("Некорректное имя выходной папки '{trimmed}': {e}"))?;
    Ok(trimmed.to_string())
}

#[cfg(test)]
fn sanitize_wup_folder_name(raw: Option<&str>) -> Result<String, String> {
    sanitize_output_folder_name(raw, "sd_auto")
}

fn sanitize_output_folder_name(raw: Option<&str>, target_mode: &str) -> Result<String, String> {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Ok(default_folder_name_for_mode(target_mode).to_string());
    }
    validate_output_folder_segment(trimmed)
}

fn compute_destination_path(target_mode: &str, target_root: &Path, folder_name: &str) -> PathBuf {
    match target_mode {
        "decrypt" => target_root.join(folder_name),
        "folder" => target_root.join(folder_name),
        "sd_auto" => target_root.join("install").join(folder_name),
        _ => target_root.join(folder_name),
    }
}

fn closest_existing_ancestor(path: &Path) -> PathBuf {
    let mut cur = path.to_path_buf();
    while !cur.exists() {
        if !cur.pop() {
            break;
        }
    }
    cur
}

#[cfg(any(not(unix), test))]
fn normalize_windows_volume_path(raw: &str) -> String {
    let stripped = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    };
    stripped.replace('/', "\\").to_ascii_uppercase()
}

#[cfg(any(not(unix), test))]
fn windows_path_starts_with_mount(norm_target: &str, norm_mount: &str) -> bool {
    let mount_trimmed = norm_mount.trim_end_matches('\\');
    if mount_trimmed.is_empty() {
        return false;
    }
    if norm_target == mount_trimmed {
        return true;
    }
    norm_target
        .strip_prefix(mount_trimmed)
        .is_some_and(|rest| rest.starts_with('\\'))
}

fn paths_on_same_volume(a: &Path, b: &Path) -> bool {
    let anc_a = closest_existing_ancestor(a);
    let anc_b = closest_existing_ancestor(b);

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (fs::metadata(&anc_a), fs::metadata(&anc_b)) {
            return ma.dev() == mb.dev();
        }
        false
    }
    #[cfg(not(unix))]
    {
        let res_a = fs::canonicalize(&anc_a).unwrap_or(anc_a);
        let res_b = fs::canonicalize(&anc_b).unwrap_or(anc_b);
        let norm_a = normalize_windows_volume_path(&res_a.to_string_lossy());
        let norm_b = normalize_windows_volume_path(&res_b.to_string_lossy());

        let disks = sysinfo::Disks::new_with_refreshed_list();
        let mount_for = |norm_target: &str| -> Option<String> {
            let mut best: Option<(usize, String)> = None;
            for disk in disks.list() {
                let mp = disk.mount_point();
                let mp_res = fs::canonicalize(mp).unwrap_or_else(|_| mp.to_path_buf());
                let norm_mp = normalize_windows_volume_path(&mp_res.to_string_lossy());
                if windows_path_starts_with_mount(norm_target, &norm_mp) {
                    let key = norm_mp.trim_end_matches('\\').to_string();
                    let depth = key.len();
                    if best.as_ref().map_or(true, |(d, _)| depth > *d) {
                        best = Some((depth, key));
                    }
                }
            }
            best.map(|(_, m)| m)
        };

        if let (Some(ma), Some(mb)) = (mount_for(&norm_a), mount_for(&norm_b)) {
            return ma == mb;
        }

        // Fallback on Windows: case-insensitive drive prefix compare after stripping `\\?\`
        fn drive_prefix(norm: &str) -> Option<&str> {
            let b = norm.as_bytes();
            if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
                Some(&norm[..2])
            } else {
                None
            }
        }
        if let (Some(da), Some(db)) = (drive_prefix(&norm_a), drive_prefix(&norm_b)) {
            return da == db;
        }
        false
    }
}

fn verified_reusable_work_bytes(work_dir: &Path, reusable_switch_dump_bytes: u64) -> u64 {
    let mut reusable = reusable_switch_dump_bytes;

    // 1. Verified ELF game RPLs
    let rpls_dir = work_dir.join("rpls");
    for name in REQUIRED_GAME_RPLS {
        let p = rpls_dir.join(name);
        if read_regular_file_prefix::<4>(&p, 4).is_some_and(|magic| &magic == b"\x7fELF") {
            if let Some(len) = regular_file_len(&p) {
                reusable = reusable.saturating_add(len);
            }
        }
    }

    // 2. Verified shaders
    if has_cached_shaders_pak(work_dir) {
        let shaders_dir = work_dir.join("shaders");
        for name in ["wiiu_shaders.pak", "wiiu_shader_cb1.bin"] {
            if let Some(len) = regular_file_len(&shaders_dir.join(name)) {
                reusable = reusable.saturating_add(len);
            }
        }
    }

    // 3. Verified RomFS paks + index + BIMA
    if has_cached_romfs_pak(work_dir) {
        let romfs_dir = work_dir.join("romfs_pak");
        if let Some(hdr) = read_regular_file_prefix::<48>(&romfs_dir.join("romfs_index.bin"), 48 + 0x200) {
            let npaks = u32::from_be_bytes([hdr[36], hdr[37], hdr[38], hdr[39]]);
            for name in ["romfs_index.bin", "wiiu_bars_ima.bin"] {
                if let Some(len) = regular_file_len(&romfs_dir.join(name)) {
                    reusable = reusable.saturating_add(len);
                }
            }
            for pid in 0..npaks {
                if let Some(len) = regular_file_len(&romfs_dir.join(format!("romfs_{pid}.pak"))) {
                    reusable = reusable.saturating_add(len);
                }
            }
        }
    }

    // 4. Verified meta binaries
    if has_cached_meta_binaries(work_dir) {
        let meta_dir = work_dir.join("meta");
        for name in REQUIRED_META_BINARIES {
            if let Some(len) = regular_file_len(&meta_dir.join(name)) {
                reusable = reusable.saturating_add(len);
            }
        }
    }

    // 5. Verified ExeFS cache
    let exefs_dir = work_dir.join("exefs");
    if REQUIRED_EXEFS_FILES
        .iter()
        .all(|name| regular_file_len(&exefs_dir.join(name)).is_some_and(|len| len > 0))
    {
        for name in REQUIRED_EXEFS_FILES {
            if let Some(len) = regular_file_len(&exefs_dir.join(name)) {
                reusable = reusable.saturating_add(len);
            }
        }
    }

    reusable
}

fn compute_target_required_bytes(existing_dest: u64) -> u64 {
    if existing_dest > 0 {
        MIN_TARGET_FREE_BYTES
            .saturating_sub(existing_dest)
            .max(MIN_TARGET_OVERWRITE_FLOOR_BYTES)
    } else {
        MIN_TARGET_FREE_BYTES
    }
}

fn check_free_disk_space(
    workspace_root: &Path,
    target_root: &Path,
    final_dest_path: &Path,
    target_mode: &str,
    runtime_only_update: bool,
    has_kit: bool,
    reusable_switch_dump_bytes: u64,
) -> Result<(), String> {
    let work_dir = workspace_root.join("work");
    let reusable_work = verified_reusable_work_bytes(&work_dir, reusable_switch_dump_bytes);
    let base_ws_required = if runtime_only_update {
        if target_mode == "sd_auto" {
            MIN_SD_STAGE_WORKSPACE_FREE_BYTES
        } else {
            MIN_RUNTIME_ONLY_WORKSPACE_FREE_BYTES
        }
    } else {
        let base = MIN_FULL_WORKSPACE_FREE_BYTES
            .saturating_sub(reusable_work)
            .max(2 * GIB);
        if target_mode == "sd_auto" {
            base.max(MIN_SD_STAGE_WORKSPACE_FREE_BYTES)
        } else {
            base
        }
    };
    let ws_required = if has_kit {
        base_ws_required
    } else {
        base_ws_required.saturating_add(KIT_DOWNLOAD_RESERVE_BYTES)
    };

    let existing_dest = if final_dest_path.exists() {
        dir_size_bytes(final_dest_path)
    } else {
        0
    };
    let target_required = compute_target_required_bytes(existing_dest);

    if paths_on_same_volume(workspace_root, target_root) {
        let combined_required = ws_required.saturating_add(target_required);
        if let Some(free) = available_space_for_path(workspace_root)
            .or_else(|| available_space_for_path(target_root))
        {
            if free < combined_required {
                return Err(format!(
                    "Недостаточно свободного места на диске '{}' (рабочая папка и цель на одном томе): доступно {:.2} ГБ, требуется не менее {:.1} ГБ.",
                    target_root.display(),
                    free as f64 / GIB as f64,
                    combined_required as f64 / GIB as f64
                ));
            }
        }
        return Ok(());
    }

    if let Some(ws_free) = available_space_for_path(workspace_root) {
        if ws_free < ws_required {
            return Err(format!(
                "Недостаточно свободного места на диске рабочей папки '{}': доступно {:.2} ГБ, требуется не менее {:.1} ГБ.",
                workspace_root.display(),
                ws_free as f64 / GIB as f64,
                ws_required as f64 / GIB as f64
            ));
        }
    }

    if let Some(target_free) = available_space_for_path(target_root) {
        if target_free < target_required {
            return Err(format!(
                "Недостаточно свободного места на целевом диске / SD-карте '{}': доступно {:.2} ГБ, требуется не менее {:.2} ГБ.",
                target_root.display(),
                target_free as f64 / GIB as f64,
                target_required as f64 / GIB as f64
            ));
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Atomic `work/switch_dump/.source_manifest.json` Reuse / Pre-Clean Helpers
// ---------------------------------------------------------------------------

fn source_file_fingerprint(source_path: &Path) -> Option<(String, u64, u128)> {
    let meta = fs::metadata(source_path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let canon = absolutize_path(source_path).to_string_lossy().into_owned();
    let mtime_nanos = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((canon, meta.len(), mtime_nanos))
}

fn sha256_file_cancelable(path: &Path, cancel: &AtomicBool) -> Result<String, String> {
    let mut f = wup_pack::retry_transient_io(Some(cancel), || File::open(path))
        .map_err(|e| format!("Не удалось открыть '{}': {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Сборка отменена пользователем (cancelled)".to_string());
        }
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения '{}': {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn count_regular_files_and_bytes(root: &Path, cancel: Option<&AtomicBool>) -> Result<(usize, u64), String> {
    let meta = fs::symlink_metadata(root)
        .map_err(|e| format!("Не удалось проверить '{}': {e}", root.display()))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(format!("Ожидался каталог: {}", root.display()));
    }
    let mut count = 0usize;
    let mut total_bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err("Сборка отменена пользователем (cancelled)".to_string());
        }
        let rd = fs::read_dir(&dir)
            .map_err(|e| format!("Не удалось прочитать каталог '{}': {e}", dir.display()))?;
        for entry_res in rd {
            let entry = entry_res.map_err(|e| format!("Ошибка чтения записи каталога: {e}"))?;
            let path = entry.path();
            let em = fs::symlink_metadata(&path)
                .map_err(|e| format!("Ошибка stat '{}': {e}", path.display()))?;
            if em.file_type().is_symlink() {
                continue;
            }
            if em.is_file() {
                count = count.saturating_add(1);
                total_bytes = total_bytes.saturating_add(em.len());
            } else if em.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok((count, total_bytes))
}

fn read_matching_switch_dump_manifest(
    source_path: &Path,
    dump_dir: &Path,
    expected_main_sha: &str,
    expected_sdk_sha: &str,
) -> Option<SwitchDumpSourceManifest> {
    let (cur_canon, cur_len, cur_mtime) = source_file_fingerprint(source_path)?;
    let raw = fs::read_to_string(dump_dir.join(SWITCH_DUMP_MANIFEST_FILE)).ok()?;
    let manifest: SwitchDumpSourceManifest = serde_json::from_str(&raw).ok()?;
    if manifest.canonical_path != cur_canon
        || manifest.source_len != cur_len
        || manifest.source_mtime_nanos != cur_mtime
        || !manifest.main_sha256.eq_ignore_ascii_case(expected_main_sha)
        || !manifest.sdk_sha256.eq_ignore_ascii_case(expected_sdk_sha)
        || manifest.romfs_file_count == 0
        || manifest.romfs_total_bytes == 0
    {
        return None;
    }
    Some(manifest)
}

fn estimate_reusable_switch_dump_bytes(
    source_path: &Path,
    dump_dir: &Path,
    expected_main_sha: &str,
    expected_sdk_sha: &str,
) -> u64 {
    let Some(manifest) = read_matching_switch_dump_manifest(
        source_path,
        dump_dir,
        expected_main_sha,
        expected_sdk_sha,
    ) else {
        return 0;
    };
    let rstb = dump_dir
        .join("romfs")
        .join("System")
        .join("Resource")
        .join("ResourceSizeTable.srsizetable");
    if regular_file_len(&dump_dir.join("exefs").join("main")).is_some_and(|l| l > 0)
        && regular_file_len(&dump_dir.join("exefs").join("sdk")).is_some_and(|l| l > 0)
        && regular_file_len(&dump_dir.join("exefs").join("main.npdm")).is_some_and(|l| l > 0)
        && regular_file_len(&rstb).is_some_and(|l| l > 0)
    {
        manifest.romfs_total_bytes
    } else {
        0
    }
}

fn try_reuse_cached_switch_dump(
    source_path: &Path,
    dump_dir: &Path,
    expected_main_sha: &str,
    expected_sdk_sha: &str,
    cancel: &AtomicBool,
) -> Result<Option<ExtractedSwitchDump>, String> {
    let Some(manifest) = read_matching_switch_dump_manifest(
        source_path,
        dump_dir,
        expected_main_sha,
        expected_sdk_sha,
    ) else {
        return Ok(None);
    };

    let exefs_dir = dump_dir.join("exefs");
    let romfs_dir = dump_dir.join("romfs");
    let exefs_ok = fs::symlink_metadata(&exefs_dir)
        .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    let romfs_ok = fs::symlink_metadata(&romfs_dir)
        .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    if !exefs_ok || !romfs_ok {
        return Ok(None);
    }

    let main_path = exefs_dir.join("main");
    let sdk_path = exefs_dir.join("sdk");
    let npdm_path = exefs_dir.join("main.npdm");
    let rstb_path = romfs_dir
        .join("System")
        .join("Resource")
        .join("ResourceSizeTable.srsizetable");

    if regular_file_len(&main_path).is_none_or(|l| l == 0)
        || regular_file_len(&sdk_path).is_none_or(|l| l == 0)
        || regular_file_len(&npdm_path).is_none_or(|l| l == 0)
        || regular_file_len(&rstb_path).is_none_or(|l| l == 0)
    {
        return Ok(None);
    }

    let control_icon_path = match manifest.control_icon_rel.as_deref() {
        Some(rel) => {
            if rel.contains("..") || rel.starts_with('/') || rel.starts_with('\\') {
                return Ok(None);
            }
            let p = dump_dir.join(rel);
            if regular_file_len(&p).is_none_or(|l| l == 0) {
                return Ok(None);
            }
            Some(p)
        }
        None => None,
    };

    // Re-verify `exefs/main` & `exefs/sdk` SHA-256 on disk against golden v1.0.0 hashes.
    let actual_main = sha256_file_cancelable(&main_path, cancel)?;
    if !actual_main.eq_ignore_ascii_case(expected_main_sha) {
        return Ok(None);
    }
    let actual_sdk = sha256_file_cancelable(&sdk_path, cancel)?;
    if !actual_sdk.eq_ignore_ascii_case(expected_sdk_sha) {
        return Ok(None);
    }

    // Verify romfs file count & total bytes match manifest.
    let (romfs_count, romfs_bytes) = match count_regular_files_and_bytes(&romfs_dir, Some(cancel)) {
        Ok(pair) => pair,
        Err(e) if e.to_ascii_lowercase().contains("(cancelled)") => return Err(e),
        Err(_) => return Ok(None),
    };
    if romfs_count != manifest.romfs_file_count || romfs_bytes != manifest.romfs_total_bytes {
        return Ok(None);
    }

    Ok(Some(ExtractedSwitchDump {
        exefs_dir,
        romfs_dir,
        control_icon_path,
        main_sha256: actual_main,
        sdk_sha256: actual_sdk,
    }))
}

fn write_switch_dump_manifest_atomic(
    source_path: &Path,
    dump_dir: &Path,
    dump: &ExtractedSwitchDump,
) -> Result<(), String> {
    let Some((canonical_path, source_len, source_mtime_nanos)) =
        source_file_fingerprint(source_path)
    else {
        return Ok(());
    };

    let (romfs_file_count, romfs_total_bytes) =
        count_regular_files_and_bytes(&dump.romfs_dir, None)?;
    let control_icon_rel = dump
        .control_icon_path
        .as_ref()
        .and_then(|p| p.strip_prefix(dump_dir).ok())
        .map(|rel| rel.to_string_lossy().replace('\\', "/"));

    let manifest = SwitchDumpSourceManifest {
        canonical_path,
        source_len,
        source_mtime_nanos,
        main_sha256: dump.main_sha256.to_ascii_lowercase(),
        sdk_sha256: dump.sdk_sha256.to_ascii_lowercase(),
        romfs_file_count,
        romfs_total_bytes,
        control_icon_rel,
    };

    let payload = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("Ошибка сериализации манифеста дампа Switch: {e}"))?;
    let final_path = dump_dir.join(SWITCH_DUMP_MANIFEST_FILE);
    let tmp_path = dump_dir.join(format!(
        "{SWITCH_DUMP_MANIFEST_FILE}.tmp-{}",
        std::process::id()
    ));

    let mut f = wup_pack::retry_transient_io(None, || File::create(&tmp_path))
        .map_err(|e| format!("Не удалось создать '{}': {e}", tmp_path.display()))?;
    f.write_all(&payload)
        .map_err(|e| format!("Ошибка записи '{}': {e}", tmp_path.display()))?;
    f.sync_all()
        .map_err(|e| format!("Ошибка синхронизации '{}': {e}", tmp_path.display()))?;
    drop(f);

    if final_path.exists() {
        let _ = wup_pack::retry_transient_io(None, || fs::remove_file(&final_path));
    }
    wup_pack::retry_transient_io(None, || fs::rename(&tmp_path, &final_path))
        .map_err(|e| format!("Не удалось атомарно сохранить '{}': {e}", final_path.display()))?;
    Ok(())
}

fn regular_file_len(path: &Path) -> Option<u64> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    Some(meta.len())
}

fn read_regular_file_prefix<const N: usize>(path: &Path, min_len: u64) -> Option<[u8; N]> {
    let len = regular_file_len(path)?;
    if len < min_len || len < N as u64 {
        return None;
    }
    let mut f = File::open(path).ok()?;
    let mut buf = [0u8; N];
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn count_cached_game_rpls(work_dir: &Path) -> usize {
    let rpls_dir = work_dir.join("rpls");
    REQUIRED_GAME_RPLS
        .iter()
        .filter(|name| {
            let p = rpls_dir.join(name);
            read_regular_file_prefix::<4>(&p, 4)
                .is_some_and(|magic| &magic == b"\x7fELF")
        })
        .count()
}

fn has_cached_shaders_pak(work_dir: &Path) -> bool {
    let shaders_dir = work_dir.join("shaders");
    let pak_ok = read_regular_file_prefix::<4>(&shaders_dir.join("wiiu_shaders.pak"), 32)
        .is_some_and(|magic| &magic == b"WSPK");
    let cb1_ok = read_regular_file_prefix::<4>(&shaders_dir.join("wiiu_shader_cb1.bin"), 16)
        .is_some_and(|magic| &magic == b"WCB1");
    pak_ok && cb1_ok
}

fn has_cached_romfs_pak(work_dir: &Path) -> bool {
    let romfs_dir = work_dir.join("romfs_pak");
    let idx_path = romfs_dir.join("romfs_index.bin");
    let bima_path = romfs_dir.join("wiiu_bars_ima.bin");

    // WRFX v2 48-byte header (big-endian `>4sIIQQQIQ`):
    // 0..4 magic ("WRFX"), 4..8 ver (2), 8..12 nfiles (>0),
    // 12..20 tables_off, 20..28 tables_size, 28..36 total_size,
    // 36..40 npaks (1..16), 40..48 pad. Minimum file size: 48 + 0x200.
    let Some(hdr) = read_regular_file_prefix::<48>(&idx_path, 48 + 0x200) else {
        return false;
    };
    if &hdr[0..4] != b"WRFX" {
        return false;
    }
    let ver = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
    let nfiles = u32::from_be_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]);
    let tsz = u64::from_be_bytes([
        hdr[20], hdr[21], hdr[22], hdr[23], hdr[24], hdr[25], hdr[26], hdr[27],
    ]);
    let totsz = u64::from_be_bytes([
        hdr[28], hdr[29], hdr[30], hdr[31], hdr[32], hdr[33], hdr[34], hdr[35],
    ]);
    let npaks = u32::from_be_bytes([hdr[36], hdr[37], hdr[38], hdr[39]]);
    if ver != 2 || nfiles == 0 || !(1..16).contains(&npaks) {
        return false;
    }

    // BIMA v1 32-byte header (big-endian `>4sIIIQQ`):
    // 0..4 magic ("BIMA"), 4..8 ver (1), 8..12 bcnt, 12..16 bn (== nfiles),
    // 16..24 btsz (== tsz), 24..32 btotsz (== totsz).
    let Some(bhdr) = read_regular_file_prefix::<32>(&bima_path, 32) else {
        return false;
    };
    if &bhdr[0..4] != b"BIMA" {
        return false;
    }
    let b_ver = u32::from_be_bytes([bhdr[4], bhdr[5], bhdr[6], bhdr[7]]);
    let bn = u32::from_be_bytes([bhdr[12], bhdr[13], bhdr[14], bhdr[15]]);
    let btsz = u64::from_be_bytes([
        bhdr[16], bhdr[17], bhdr[18], bhdr[19], bhdr[20], bhdr[21], bhdr[22], bhdr[23],
    ]);
    let btotsz = u64::from_be_bytes([
        bhdr[24], bhdr[25], bhdr[26], bhdr[27], bhdr[28], bhdr[29], bhdr[30], bhdr[31],
    ]);
    if b_ver != 1 || bn != nfiles || btsz != tsz || btotsz != totsz {
        return false;
    }

    for pid in 0..npaks {
        let pak_path = romfs_dir.join(format!("romfs_{pid}.pak"));
        let Some(len) = regular_file_len(&pak_path) else {
            return false;
        };
        if len == 0 || len >= LIMIT_32BIT_PAK_BYTES {
            return false;
        }
    }
    true
}

fn has_cached_meta_binaries(work_dir: &Path) -> bool {
    let meta_dir = work_dir.join("meta");
    REQUIRED_META_BINARIES
        .iter()
        .all(|name| regular_file_len(&meta_dir.join(name)).is_some_and(|len| len > 0))
}

fn has_cached_exefs_files(work_dir: &Path) -> bool {
    let candidates = [
        work_dir.join("exefs"),
        work_dir.join("title").join("content").join("exefs"),
    ];
    candidates.iter().any(|dir| {
        REQUIRED_EXEFS_FILES
            .iter()
            .all(|name| regular_file_len(&dir.join(name)).is_some_and(|len| len > 0))
    })
}

#[cfg(target_os = "windows")]
fn windows_file_identity(path: &Path) -> Option<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    #[repr(C)]
    struct ByHandleFileInformation {
        dw_file_attributes: u32,
        ft_creation_time: FileTime,
        ft_last_access_time: FileTime,
        ft_last_write_time: FileTime,
        dw_volume_serial_number: u32,
        n_file_size_high: u32,
        n_file_size_low: u32,
        n_number_of_links: u32,
        n_file_index_high: u32,
        n_file_index_low: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(
            h_file: *mut std::ffi::c_void,
            lp_file_information: *mut ByHandleFileInformation,
        ) -> i32;
    }

    let file = File::open(path).ok()?;
    let mut info = std::mem::MaybeUninit::<ByHandleFileInformation>::zeroed();
    // SAFETY: `file` holds a valid OS handle and `info` points to properly aligned writable memory.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) };
    if ok == 0 {
        return None;
    }
    let info = unsafe { info.assume_init() };
    Some((
        info.dw_volume_serial_number,
        info.n_file_index_high,
        info.n_file_index_low,
    ))
}

fn dir_size_bytes(root: &Path) -> u64 {
    if !root.exists() {
        return 0;
    }
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    #[cfg(unix)]
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();
    #[cfg(target_os = "windows")]
    let mut seen_win_files: HashSet<(u32, u32, u32)> = HashSet::new();

    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                #[cfg(unix)]
                {
                    if !seen_inodes.insert((meta.dev(), meta.ino())) {
                        continue;
                    }
                }
                #[cfg(target_os = "windows")]
                {
                    if let Some(id) = windows_file_identity(&path) {
                        if !seen_win_files.insert(id) {
                            continue;
                        }
                    }
                }
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                stack.push(path);
            }
        }
    }
    total
}

fn count_files_in_dir(root: &Path) -> usize {
    if !root.exists() {
        return 0;
    }
    let mut count = 0usize;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_file() {
                count += 1;
            } else if meta.is_dir() {
                stack.push(path);
            }
        }
    }
    count
}

fn remove_path_if_exists(path: &Path) -> Result<(), String> {
    if !path.exists() && !path.is_symlink() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| {
        format!(
            "Не удалось получить метаданные '{}': {e}",
            path.display()
        )
    })?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        wup_pack::clear_readonly_tree(path);
        wup_pack::retry_transient_io(None, || {
            wup_pack::clear_readonly_tree(path);
            fs::remove_dir_all(path)
        })
        .map_err(|e| format!("Не удалось удалить каталог '{}': {e}", path.display()))?;
    } else {
        if !meta.file_type().is_symlink() {
            wup_pack::clear_readonly_tree(path);
        }
        wup_pack::retry_transient_io(None, || {
            if !meta.file_type().is_symlink() {
                wup_pack::clear_readonly_tree(path);
            }
            fs::remove_file(path)
        })
        .map_err(|e| format!("Не удалось удалить файл '{}': {e}", path.display()))?;
    }
    Ok(())
}

/// Prepares a sibling `.tmp-<pid>` staging directory next to `final_dest_path` so
/// existing output remains intact on error/cancel when free space allows.
fn prepare_atomic_dest_staging(
    parent_root: &Path,
    final_dest_path: &Path,
    needed_side_by_side_bytes: u64,
) -> Result<(PathBuf, DirCleanupGuard), String> {
    if final_dest_path == parent_root || final_dest_path.file_name().is_none() {
        return Err(format!(
            "Отказ подготовки небезопасного пути назначения: {}",
            final_dest_path.display()
        ));
    }

    let base_name = final_dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");

    // Reclaim stale `.{base}.tmp-*` / `.{base}.old-*` sibling directories left by
    // any previously crashed/interrupted runs BEFORE evaluating available free space.
    if let Some(parent_dir) = final_dest_path.parent() {
        let tmp_prefix = format!(".{base_name}.tmp-");
        let old_prefix = format!(".{base_name}.old-");
        if let Ok(entries) = fs::read_dir(parent_dir) {
            for entry in entries.filter_map(Result::ok) {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with(&tmp_prefix) || name_str.starts_with(&old_prefix) {
                    let _ = remove_path_if_exists(&entry.path());
                }
            }
        }
    }

    // If an old output already exists and free space does not allow side-by-side staging,
    // remove the old copy upfront; otherwise preserve it until atomic swap succeeds.
    if final_dest_path.exists() {
        if let Some(free) = available_space_for_path(parent_root) {
            if free < needed_side_by_side_bytes {
                remove_output_subdir_if_exists(parent_root, final_dest_path)?;
            }
        }
    }

    let tmp_dir = final_dest_path.with_file_name(format!(".{base_name}.tmp-{}", std::process::id()));
    remove_path_if_exists(&tmp_dir)?;
    fs::create_dir_all(&tmp_dir).map_err(|e| {
        format!(
            "Не удалось создать временный каталог назначения '{}': {e}",
            tmp_dir.display()
        )
    })?;
    let guard = DirCleanupGuard::new(tmp_dir.clone());
    Ok((tmp_dir, guard))
}

/// Atomically swaps `tmp_dir` into `final_dest_path`, rolling back the previous output
/// if the rename fails and removing the backup after success.
fn atomic_swap_dir(tmp_dir: &Path, final_dest_path: &Path) -> Result<(), String> {
    let base_name = final_dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let backup_dir =
        final_dest_path.with_file_name(format!(".{base_name}.old-{}", std::process::id()));
    let _ = remove_path_if_exists(&backup_dir);

    let had_existing = final_dest_path.exists() || final_dest_path.is_symlink();
    if had_existing {
        wup_pack::retry_transient_io(None, || fs::rename(final_dest_path, &backup_dir)).map_err(
            |e| {
                format!(
                    "Не удалось переместить старый каталог '{}': {e}",
                    final_dest_path.display()
                )
            },
        )?;
    }

    if let Err(err) = wup_pack::retry_transient_io(None, || fs::rename(tmp_dir, final_dest_path)) {
        if had_existing && (backup_dir.exists() || backup_dir.is_symlink()) {
            let _ = wup_pack::retry_transient_io(None, || fs::rename(&backup_dir, final_dest_path));
        }
        return Err(format!(
            "Не удалось атомарно установить результат в '{}': {err}",
            final_dest_path.display()
        ));
    }

    if had_existing && (backup_dir.exists() || backup_dir.is_symlink()) {
        let _ = remove_path_if_exists(&backup_dir);
    }

    Ok(())
}

/// Safely removes an existing output subdirectory before replacing it, ensuring
/// we never remove `parent_root` itself.
fn remove_output_subdir_if_exists(parent_root: &Path, subdir: &Path) -> Result<(), String> {
    if subdir == parent_root || subdir.file_name().is_none() {
        return Err(format!(
            "Отказ очистки небезопасного пути назначения: {}",
            subdir.display()
        ));
    }
    remove_path_if_exists(subdir)
}

fn push_bounded_line(buf: &mut VecDeque<String>, line: String, cap: usize) {
    if buf.len() >= cap {
        buf.pop_front();
    }
    if line.len() > MAX_DIAG_LINE_LEN {
        let mut end = MAX_DIAG_LINE_LEN;
        while end > 0 && !line.is_char_boundary(end) {
            end -= 1;
        }
        buf.push_back(format!("{}...", &line[..end]));
    } else {
        buf.push_back(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_valid_wrfx_and_bima(romfs_dir: &Path, npaks: u32) {
        fs::create_dir_all(romfs_dir).unwrap();
        let nfiles: u32 = 42;
        let toff: u64 = 0x200;
        let tsz: u64 = 1024;
        let totsz: u64 = 4096;

        let mut idx = vec![0u8; 48 + 0x200];
        idx[0..4].copy_from_slice(b"WRFX");
        idx[4..8].copy_from_slice(&2u32.to_be_bytes());
        idx[8..12].copy_from_slice(&nfiles.to_be_bytes());
        idx[12..20].copy_from_slice(&toff.to_be_bytes());
        idx[20..28].copy_from_slice(&tsz.to_be_bytes());
        idx[28..36].copy_from_slice(&totsz.to_be_bytes());
        idx[36..40].copy_from_slice(&npaks.to_be_bytes());
        fs::write(romfs_dir.join("romfs_index.bin"), &idx).unwrap();

        let mut bima = vec![0u8; 32];
        bima[0..4].copy_from_slice(b"BIMA");
        bima[4..8].copy_from_slice(&1u32.to_be_bytes());
        bima[8..12].copy_from_slice(&5u32.to_be_bytes());
        bima[12..16].copy_from_slice(&nfiles.to_be_bytes());
        bima[16..24].copy_from_slice(&tsz.to_be_bytes());
        bima[24..32].copy_from_slice(&totsz.to_be_bytes());
        fs::write(romfs_dir.join("wiiu_bars_ima.bin"), &bima).unwrap();

        for pid in 0..npaks {
            fs::write(romfs_dir.join(format!("romfs_{pid}.pak")), vec![2u8; 256]).unwrap();
        }
    }

    fn write_valid_shaders(shaders_dir: &Path) {
        fs::create_dir_all(shaders_dir).unwrap();
        let mut pak = vec![0u8; 64];
        pak[0..4].copy_from_slice(b"WSPK");
        fs::write(shaders_dir.join("wiiu_shaders.pak"), &pak).unwrap();

        let mut cb1 = vec![0u8; 32];
        cb1[0..4].copy_from_slice(b"WCB1");
        fs::write(shaders_dir.join("wiiu_shader_cb1.bin"), &cb1).unwrap();
    }

    fn sample_valid_boot_movie(total_len: usize) -> Vec<u8> {
        let mut buf = vec![0x42u8; total_len.max(5)];
        buf[..5].copy_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x67]);
        buf
    }

    fn write_valid_meta(meta_dir: &Path) {
        fs::create_dir_all(meta_dir).unwrap();
        for name in REQUIRED_META_BINARIES {
            if name == "bootMovie.h264" {
                fs::write(meta_dir.join(name), sample_valid_boot_movie(64)).unwrap();
            } else {
                fs::write(meta_dir.join(name), vec![1u8; 64]).unwrap();
            }
        }
    }

    fn write_valid_exefs(exefs_dir: &Path) {
        fs::create_dir_all(exefs_dir).unwrap();
        for name in REQUIRED_EXEFS_FILES {
            fs::write(exefs_dir.join(name), vec![3u8; 64]).unwrap();
        }
    }

    #[test]
    fn parses_pipeline_json_progress_lines_and_ignores_noise() {
        // Standard snake_case JSON line
        let line1 = r#"{"stage":"compiling_rpls","stage_current":4,"stage_total":11,"detail":"acnh_main_3.rpl"}"#;
        let ev1 = parse_pipeline_progress_line(line1).expect("should parse snake_case JSON");
        assert_eq!(ev1.stage, "compiling_rpls");
        assert_eq!(ev1.stage_current, 4);
        assert_eq!(ev1.stage_total, 11);
        assert_eq!(ev1.detail, "acnh_main_3.rpl");

        let pct1 = map_pipeline_percent("compiling_rpls", &ev1, false);
        assert!(pct1 > 39.0 && pct1 < 41.0, "unexpected pct1={pct1}");

        // Alias / camelCase JSON line with PROGRESS: prefix
        let line2 = r#"PROGRESS: {"phase":"shaders","current":50,"total":100,"speed":1048576,"message":"Compiling GX2 shaders"}"#;
        let ev2 = parse_pipeline_progress_line(line2).expect("should parse prefixed alias JSON");
        assert_eq!(normalize_pipeline_stage(&ev2.stage), "compiling_shaders");
        assert_eq!(ev2.speed_bytes_per_sec, 1_048_576);
        let pct2 = map_pipeline_percent("compiling_shaders", &ev2, false);
        assert!((pct2 - 65.0).abs() < 0.01, "unexpected pct2={pct2}");

        // Percentage-only JSON line (no stage_total)
        let line3 = r#"{"stage":"staging_title","percent":50.0,"detail":"Updating cos.xml"}"#;
        let ev3 = parse_pipeline_progress_line(line3).expect("should parse percent-only JSON");
        let pct3 = map_pipeline_percent("staging_title", &ev3, true);
        assert!((pct3 - 35.0).abs() < 0.01, "unexpected pct3={pct3}");

        // acnh_build_pipeline.py exact stage names & monotonic mapping
        assert_eq!(normalize_pipeline_stage("verify_inputs"), "inspecting");
        assert_eq!(normalize_pipeline_stage("lift_code"), "lifting_code");
        assert_eq!(normalize_pipeline_stage("build_shaders"), "compiling_shaders");
        assert_eq!(normalize_pipeline_stage("verify"), "staging_title");
        assert_eq!(normalize_pipeline_stage("complete"), "staging_title");

        let ev_verify = parse_pipeline_progress_line(
            r#"{"event":"progress","stage":"verify","percent":99,"current":2,"total":4,"detail":"Verifying"}"#,
        )
        .unwrap();
        assert!((map_pipeline_percent("staging_title", &ev_verify, false) - 87.0).abs() < 0.01);
        assert!((map_pipeline_percent("staging_title", &ev_verify, true) - 42.5).abs() < 0.01);

        let ev_complete = parse_pipeline_progress_line(
            r#"{"event":"complete","stage":"complete","percent":100}"#,
        )
        .unwrap();
        assert!((map_pipeline_percent("staging_title", &ev_complete, false) - 88.0).abs() < 0.01);
        assert!((map_pipeline_percent("staging_title", &ev_complete, true) - 45.0).abs() < 0.01);

        let ev_err = parse_pipeline_progress_line(
            r#"{"event":"error","stage":"compile_rpls","detail":"gcc failed"}"#,
        )
        .unwrap();
        assert_eq!(ev_err.event.as_deref(), Some("error"));
        assert_eq!(ev_err.detail, "gcc failed");

        // Non-JSON log output and malformed JSON are ignored cleanly
        assert!(parse_pipeline_progress_line("=== Staged Cafe OS Code Modules ===").is_none());
        assert!(parse_pipeline_progress_line("").is_none());
        assert!(parse_pipeline_progress_line("{not valid json}").is_none());
        assert!(parse_pipeline_progress_line(r#"{"stage":""}"#).is_none());
    }

    #[test]
    fn inspects_and_clears_cache_status_accurately() {
        let tmp = TempDir::new().unwrap();
        let ws = tmp.path();

        // 1. Empty workspace
        let empty = inspect_cache_status_at(ws);
        assert!(!empty.has_cached_game_build);
        assert_eq!(empty.cached_rpls_count, 0);
        assert!(!empty.has_cached_shaders);
        assert!(!empty.has_cached_romfs);
        assert!(!empty.can_fast_update_runtime);
        assert_eq!(empty.workspace_bytes, 0);

        // 2. Populate kit + runtime + partial game artifacts (10 RPLs < 11)
        fs::create_dir_all(ws.join("kit/data")).unwrap();
        fs::write(ws.join("kit/pipeline.py"), "print('ok')\n").unwrap();
        fs::write(
            ws.join("kit/kit_info.json"),
            r#"{"kit_version":"2026.12.1","kitVersion":"2026.12.1","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#,
        )
        .unwrap();
        let variants_bytes = b"variant_hash_v151\n";
        fs::write(ws.join("kit/data/shader_variants.txt"), variants_bytes).unwrap();
        let variants_sha = hex::encode(Sha256::digest(variants_bytes));

        fs::create_dir_all(ws.join("runtime/0.9.4")).unwrap();
        fs::write(ws.join("runtime/0.9.4/acnh.rpx"), vec![1u8; 64]).unwrap();
        let rt_def_bytes = b"LIBRARY acnh_rt\nEXPORTS\n  rt_init\n";
        fs::write(ws.join("runtime/0.9.4/acnh_rt.def"), rt_def_bytes).unwrap();
        let rt_def_sha = hex::encode(Sha256::digest(rt_def_bytes));
        fs::write(
            ws.join("runtime/0.9.4/runtime_manifest.json"),
            r#"{"runtime_version":"0.9.4"}"#,
        )
        .unwrap();

        let write_checkpoint = |variants: Option<&str>,
                                movie_ok: Option<bool>,
                                boot_256: Option<bool>,
                                rt_def: Option<&str>| {
            let mut stages = serde_json::Map::new();
            let mut compile_obj = serde_json::Map::new();
            if let Some(s) = rt_def {
                compile_obj.insert("rt_def_sha256".into(), serde_json::json!(s));
            }
            stages.insert("compile_rpls".into(), serde_json::Value::Object(compile_obj));

            let mut shader_obj = serde_json::Map::new();
            if let Some(s) = variants {
                shader_obj.insert("variants_sha256".into(), serde_json::json!(s));
            }
            stages.insert("build_shaders".into(), serde_json::Value::Object(shader_obj));

            let mut romfs_obj = serde_json::Map::new();
            if let Some(b) = movie_ok {
                romfs_obj.insert("movie_transcoded".into(), serde_json::json!(b));
            }
            stages.insert("convert_romfs".into(), serde_json::Value::Object(romfs_obj));

            let mut title_obj = serde_json::Map::new();
            if let Some(b) = boot_256 {
                title_obj.insert("boot_movie_256x128".into(), serde_json::json!(b));
            }
            stages.insert("stage_title".into(), serde_json::Value::Object(title_obj));

            let ckpt = serde_json::json!({
                "schema_version": 1,
                "stages": stages,
            });
            fs::write(
                ws.join("work/checkpoint.json"),
                serde_json::to_string_pretty(&ckpt).unwrap(),
            )
            .unwrap();
        };

        let rpls_dir = ws.join("work/rpls");
        fs::create_dir_all(&rpls_dir).unwrap();
        for i in 0..9 {
            fs::write(rpls_dir.join(format!("acnh_main_{i}.rpl")), vec![0x7f, b'E', b'L', b'F'])
                .unwrap();
        }
        fs::write(rpls_dir.join("acnh_hot_0.rpl"), vec![0x7f, b'E', b'L', b'F']).unwrap();
        // acnh_rt.rpl and bogus extra .rpl files must NOT be counted among the 11 required game RPLs
        fs::write(rpls_dir.join("acnh_rt.rpl"), vec![0x7f, b'E', b'L', b'F']).unwrap();
        fs::write(rpls_dir.join("extra_fake.rpl"), vec![0x7f, b'E', b'L', b'F']).unwrap();

        write_valid_shaders(&ws.join("work/shaders"));
        write_valid_wrfx_and_bima(&ws.join("work/romfs_pak"), 2);
        write_valid_meta(&ws.join("work/meta"));
        write_valid_exefs(&ws.join("work/exefs"));

        let partial = inspect_cache_status_at(ws);
        assert!(partial.has_kit);
        assert_eq!(partial.kit_version.as_deref(), Some("2026.12.1"));
        assert_eq!(partial.runtime_version.as_deref(), Some("0.9.4"));
        assert_eq!(partial.cached_rpls_count, 10);
        assert!(partial.has_cached_shaders);
        assert!(partial.has_cached_romfs);
        assert!(!partial.has_cached_game_build);
        assert!(!partial.can_fast_update_runtime);

        // 3. Add 11th game RPL (`acnh_sdk_0.rpl`): without checkpoint.json, fast update MUST remain false!
        fs::write(rpls_dir.join("acnh_sdk_0.rpl"), vec![0x7f, b'E', b'L', b'F']).unwrap();
        let no_ckpt = inspect_cache_status_at(ws);
        assert_eq!(no_ckpt.cached_rpls_count, 11);
        assert!(no_ckpt.has_cached_game_build);
        assert!(!no_ckpt.can_fast_update_runtime);

        // Adding a matching 1.5.1+ checkpoint enables Fast Runtime Update!
        write_checkpoint(Some(&variants_sha), Some(true), Some(true), Some(&rt_def_sha));
        let ready = inspect_cache_status_at(ws);
        assert_eq!(ready.cached_rpls_count, 11);
        assert!(ready.has_cached_game_build);
        assert!(ready.can_fast_update_runtime);
        assert!(ready.workspace_bytes > 400);

        // 4. Negative strict precondition checks:
        // 4a. Missing, oversized (> 80 KiB / 81_920 B), non-SPS, or AUD-tainted bootMovie.h264 -> false
        let meta_dir = ws.join("work/meta");
        fs::remove_file(meta_dir.join("bootMovie.h264")).unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        fs::write(
            meta_dir.join("bootMovie.h264"),
            sample_valid_boot_movie((MAX_BOOT_MOVIE_H264_BYTES + 1) as usize),
        )
        .unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        fs::write(meta_dir.join("bootMovie.h264"), vec![1u8; 64]).unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        let mut with_aud = sample_valid_boot_movie(64);
        with_aud[20..25].copy_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x09]);
        fs::write(meta_dir.join("bootMovie.h264"), &with_aud).unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        fs::write(meta_dir.join("bootMovie.h264"), sample_valid_boot_movie(64)).unwrap();
        assert!(inspect_cache_status_at(ws).can_fast_update_runtime);

        // 4b. Stale/mismatched checkpoint fields (1.4.1 / 1.5.0 -> 1.5.1 upgrade guards):
        // - Mismatched or missing variants_sha256
        write_checkpoint(Some("deadbeef"), Some(true), Some(true), Some(&rt_def_sha));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        write_checkpoint(None, Some(true), Some(true), Some(&rt_def_sha));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        // - movie_transcoded false or missing
        write_checkpoint(Some(&variants_sha), Some(false), Some(true), Some(&rt_def_sha));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        write_checkpoint(Some(&variants_sha), None, Some(true), Some(&rt_def_sha));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        // - boot_movie_256x128 false or missing
        write_checkpoint(Some(&variants_sha), Some(true), Some(false), Some(&rt_def_sha));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        write_checkpoint(Some(&variants_sha), Some(true), None, Some(&rt_def_sha));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        // - rt_def_sha256 mismatched or missing
        write_checkpoint(Some(&variants_sha), Some(true), Some(true), Some("0000"));
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        write_checkpoint(Some(&variants_sha), Some(true), Some(true), None);
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        // Restore valid checkpoint
        write_checkpoint(Some(&variants_sha), Some(true), Some(true), Some(&rt_def_sha));
        assert!(inspect_cache_status_at(ws).can_fast_update_runtime);

        // 4c. Missing wiiu_shader_cb1.bin -> has_cached_shaders & can_fast_update_runtime MUST be false
        let cb1 = ws.join("work/shaders/wiiu_shader_cb1.bin");
        fs::remove_file(&cb1).unwrap();
        let no_cb1 = inspect_cache_status_at(ws);
        assert!(!no_cb1.has_cached_shaders);
        assert!(!no_cb1.can_fast_update_runtime);
        write_valid_shaders(&ws.join("work/shaders"));

        // 4d. Missing romfs_1.pak when npaks=2 -> has_cached_romfs MUST be false
        fs::remove_file(ws.join("work/romfs_pak/romfs_1.pak")).unwrap();
        let missing_pak = inspect_cache_status_at(ws);
        assert!(!missing_pak.has_cached_romfs);
        assert!(!missing_pak.can_fast_update_runtime);
        fs::write(ws.join("work/romfs_pak/romfs_1.pak"), vec![2u8; 256]).unwrap();

        // 4e. Missing work/exefs/ (and no work/title/content/exefs/) -> false
        fs::remove_dir_all(ws.join("work/exefs")).unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        // Fallback work/title/content/exefs/ restores validity
        write_valid_exefs(&ws.join("work/title/content/exefs"));
        assert!(inspect_cache_status_at(ws).can_fast_update_runtime);

        // 4f. Non-ELF RPL file is rejected
        fs::write(rpls_dir.join("acnh_sdk_0.rpl"), b"NOT_ELF_DATA").unwrap();
        let bad_elf = inspect_cache_status_at(ws);
        assert_eq!(bad_elf.cached_rpls_count, 10);
        assert!(!bad_elf.can_fast_update_runtime);

        // 5. clear_build_cache_at(keep_kit = true) removes work/ and stale staging/old dirs
        // (including inside runtime/) while preserving kit/ & active runtime/0.9.4/
        fs::create_dir_all(ws.join(".kit.old-111")).unwrap();
        fs::create_dir_all(ws.join(".staging-kit-222")).unwrap();
        fs::create_dir_all(ws.join("runtime/.staging-runtime-333")).unwrap();
        fs::create_dir_all(ws.join("runtime/.0.9.3.old-444")).unwrap();
        clear_build_cache_at(ws, true).unwrap();
        assert!(!ws.join(".kit.old-111").exists());
        assert!(!ws.join(".staging-kit-222").exists());
        assert!(!ws.join("runtime/.staging-runtime-333").exists());
        assert!(!ws.join("runtime/.0.9.3.old-444").exists());
        let after_work_clear = inspect_cache_status_at(ws);
        assert!(after_work_clear.has_kit);
        assert_eq!(after_work_clear.runtime_version.as_deref(), Some("0.9.4"));
        assert_eq!(after_work_clear.cached_rpls_count, 0);
        assert!(!after_work_clear.can_fast_update_runtime);

        // 6. clear_build_cache_at(keep_kit = false) removes kit/ & runtime/ too
        clear_build_cache_at(ws, false).unwrap();
        assert!(!ws.join("kit").exists());
        assert!(!ws.join("runtime").exists());

        // 7. Bundled offline `<exe_dir>/acnh-kit/runtime_pack/` is recognized
        let bundled = ws.join("bundled_acnh_kit");
        fs::create_dir_all(bundled.join("runtime_pack")).unwrap();
        fs::write(
            bundled.join("runtime_pack/runtime_manifest.json"),
            r#"{"version":"W.10.4-safe-nolog"}"#,
        )
        .unwrap();
        assert_eq!(
            read_bundled_runtime_version(&bundled).as_deref(),
            Some("W.10.4-safe-nolog")
        );
    }

    #[test]
    fn sanitizes_wup_folder_name_and_deserializes_request() {
        assert_eq!(
            sanitize_wup_folder_name(None).unwrap(),
            "ACNH_WiiU_WUP_NoLog"
        );
        assert_eq!(
            sanitize_wup_folder_name(Some("  ")).unwrap(),
            "ACNH_WiiU_WUP_NoLog"
        );
        assert_eq!(
            sanitize_wup_folder_name(Some("ACNH_Custom")).unwrap(),
            "ACNH_Custom"
        );
        assert!(sanitize_wup_folder_name(Some("../escape")).is_err());
        assert!(sanitize_wup_folder_name(Some("a/b")).is_err());
        assert!(sanitize_wup_folder_name(Some(r"a\b")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH*Bad")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH?Bad")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH\"Bad")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH<Bad>")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH|Bad")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH\nBad")).is_err());
        assert!(sanitize_wup_folder_name(Some("ACNH_Trailing.")).is_err());

        let camel = r#"{
            "sourcePath": "/games/acnh.nsp",
            "targetMode": "sd_auto",
            "targetPath": "/Volumes/WIIU_SD",
            "runtimeOnlyUpdate": true,
            "jobs": 8
        }"#;
        let req: AcnhBuildRequest = serde_json::from_str(camel).expect("camelCase request");
        assert_eq!(req.source_path, "/games/acnh.nsp");
        assert_eq!(req.target_mode, "sd_auto");
        assert!(req.runtime_only_update);
        assert_eq!(req.jobs, Some(8));
    }

    #[test]
    fn dir_size_deduplicates_hardlinks_and_atomic_swap_preserves_old_on_abort() {
        let tmp = TempDir::new().unwrap();

        #[cfg(unix)]
        {
            let hl_dir = tmp.path().join("hl_test");
            fs::create_dir_all(&hl_dir).unwrap();
            let a = hl_dir.join("a.bin");
            let b = hl_dir.join("b.bin");
            fs::write(&a, vec![7u8; 4096]).unwrap();
            fs::hard_link(&a, &b).unwrap();
            assert_eq!(dir_size_bytes(&hl_dir), 4096);
        }

        // Atomic staging keeps old copy intact when guard drops on error/cancel
        let out_parent = tmp.path().join("out");
        let final_dest = out_parent.join("ACNH_WiiU_WUP_NoLog");
        fs::create_dir_all(&final_dest).unwrap();
        fs::write(final_dest.join("marker.txt"), "old_working_copy").unwrap();

        let staged_path = {
            let (tmp_dir, _guard) =
                prepare_atomic_dest_staging(&out_parent, &final_dest, 1024).unwrap();
            fs::write(tmp_dir.join("marker.txt"), "partial_new").unwrap();
            tmp_dir
        }; // _guard drops without disarm -> tmp_dir cleaned up, old copy intact!
        assert!(!staged_path.exists());
        assert_eq!(
            fs::read_to_string(final_dest.join("marker.txt")).unwrap(),
            "old_working_copy"
        );

        // Successful swap replaces old copy atomically and cleans up backup
        let (tmp_dir, mut guard) =
            prepare_atomic_dest_staging(&out_parent, &final_dest, 1024).unwrap();
        fs::write(tmp_dir.join("marker.txt"), "new_verified_copy").unwrap();
        atomic_swap_dir(&tmp_dir, &final_dest).unwrap();
        guard.disarm();
        assert_eq!(
            fs::read_to_string(final_dest.join("marker.txt")).unwrap(),
            "new_verified_copy"
        );
        assert!(!tmp_dir.exists());
    }

    #[tokio::test]
    async fn python_pipeline_streams_json_progress_and_honors_cancel() {
        let Ok(python_bin) = kit::locate_python_bin(Path::new(".")) else {
            // Skip gracefully if test host lacks Python
            return;
        };

        let tmp = TempDir::new().unwrap();
        let kit_dir = tmp.path().join("kit");
        let rt_dir = tmp.path().join("runtime");
        let work_dir = tmp.path().join("work");
        let out_title_dir = work_dir.join("title");
        fs::create_dir_all(&kit_dir).unwrap();
        fs::create_dir_all(&rt_dir).unwrap();
        fs::create_dir_all(&work_dir).unwrap();

        // 1. Streaming JSON progress test (including non-UTF-8 bytes & exact pipeline stages)
        let script = kit_dir.join("pipeline.py");
        fs::write(
            &script,
            r#"import json, sys, pathlib
sys.stdout.buffer.write(b"raw non-utf8 stdout \xff\xfe\n")
sys.stderr.buffer.write(b"raw non-utf8 stderr \x80\xff\n")
sys.stdout.flush()
sys.stderr.flush()
print(json.dumps({"event": "progress", "stage": "verify_inputs", "current": 4, "total": 4, "detail": "OK"}))
print(json.dumps({"event": "progress", "stage": "lift_code", "current": 1, "total": 2, "detail": "Lifting main"}))
print(json.dumps({"event": "progress", "stage": "compile_rpls", "current": 11, "total": 11, "detail": "All 11 RPLs"}))
print(json.dumps({"event": "progress", "stage": "build_shaders", "current": 4, "total": 4, "detail": "Shaders OK"}))
print(json.dumps({"event": "progress", "stage": "stage_title", "current": 3, "total": 4, "detail": "Staged title"}))
print(json.dumps({"event": "progress", "stage": "verify", "current": 4, "total": 4, "detail": "Verified"}))
print(json.dumps({"event": "complete", "stage": "complete", "percent": 100}))
out = pathlib.Path(sys.argv[sys.argv.index("--out-title-dir") + 1])
for d in ("code", "content", "meta"):
    (out / d).mkdir(parents=True, exist_ok=True)
"#,
        )
        .unwrap();

        let resolved = ResolvedKit {
            kit_dir: kit_dir.clone(),
            runtime_dir: rt_dir.clone(),
            python_bin: python_bin.clone(),
            pipeline_script: script.clone(),
            kit_version: "test".into(),
            runtime_version: "0.1.0".into(),
        };

        let events: Arc<Mutex<Vec<AcnhBuildProgress>>> = Arc::new(Mutex::new(Vec::new()));
        let events_capture = Arc::clone(&events);
        let emitter = ProgressEmitter::new(
            move |ev| {
                events_capture.lock().unwrap().push(ev);
            },
            Instant::now(),
            out_title_dir.to_string_lossy().to_string(),
        );

        let cancel = Arc::new(AtomicBool::new(false));
        run_python_pipeline(
            &resolved,
            &work_dir,
            &out_title_dir,
            false,
            None,
            Some(2),
            Arc::clone(&cancel),
            &emitter,
        )
        .await
        .expect("pipeline should succeed");

        {
            let recorded = events.lock().unwrap();
            let stages: Vec<&str> = recorded.iter().map(|e| e.stage.as_str()).collect();
            assert!(stages.contains(&"inspecting"), "stages={stages:?}");
            assert!(stages.contains(&"lifting_code"), "stages={stages:?}");
            assert!(stages.contains(&"compiling_rpls"), "stages={stages:?}");
            assert!(stages.contains(&"compiling_shaders"), "stages={stages:?}");
            assert!(stages.contains(&"staging_title"), "stages={stages:?}");
            // Verify strict monotonic percent progression
            for w in recorded.windows(2) {
                assert!(
                    w[1].percent >= w[0].percent,
                    "progress jumped backwards: {} -> {}",
                    w[0].percent,
                    w[1].percent
                );
            }
            assert!((recorded.last().unwrap().percent - 88.0).abs() < 0.01);
        }
        assert!(out_title_dir.join("code").is_dir());

        // 2. Structured error event preserves monotonic percent and records diagnostic
        let err_script = kit_dir.join("err_pipeline.py");
        fs::write(
            &err_script,
            r#"import json, sys
print(json.dumps({"event": "progress", "stage": "compile_rpls", "current": 6, "total": 11, "detail": "Halfway"}))
print(json.dumps({"event": "error", "stage": "compile_rpls", "detail": "devkitPPC crash"}))
sys.exit(1)
"#,
        )
        .unwrap();
        let resolved_err = ResolvedKit {
            pipeline_script: err_script,
            ..resolved.clone()
        };
        let err_events: Arc<Mutex<Vec<AcnhBuildProgress>>> = Arc::new(Mutex::new(Vec::new()));
        let err_events_cap = Arc::clone(&err_events);
        let err_emitter = ProgressEmitter::new(
            move |ev| err_events_cap.lock().unwrap().push(ev),
            Instant::now(),
            out_title_dir.to_string_lossy().to_string(),
        );
        let err_res = run_python_pipeline(
            &resolved_err,
            &work_dir,
            &out_title_dir,
            false,
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            &err_emitter,
        )
        .await;
        assert!(err_res.is_err());
        assert!(err_res.unwrap_err().contains("devkitPPC crash"));
        {
            let recorded = err_events.lock().unwrap();
            for w in recorded.windows(2) {
                assert!(
                    w[1].percent >= w[0].percent,
                    "error event reset percent backwards: {} -> {}",
                    w[0].percent,
                    w[1].percent
                );
            }
            assert_eq!(recorded.last().unwrap().stage, "error");
        }

        // 3. Cancellation test (kills long-running process within ~200-500ms)
        let sleep_script = kit_dir.join("sleep_pipeline.py");
        fs::write(&sleep_script, "import time\ntime.sleep(30)\n").unwrap();
        let resolved_sleep = ResolvedKit {
            pipeline_script: sleep_script,
            ..resolved
        };

        let cancel2 = Arc::new(AtomicBool::new(false));
        let cancel_trigger = Arc::clone(&cancel2);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(150)).await;
            cancel_trigger.store(true, Ordering::SeqCst);
        });

        let t0 = Instant::now();
        let res = run_python_pipeline(
            &resolved_sleep,
            &work_dir,
            &out_title_dir,
            true,
            None,
            None,
            cancel2,
            &emitter,
        )
        .await;
        let elapsed = t0.elapsed();
        assert!(res.is_err(), "cancelled pipeline must return Err");
        assert!(
            res.unwrap_err().contains("(cancelled)"),
            "error must report cancellation"
        );
        assert!(
            elapsed < Duration::from_secs(3),
            "cancellation took too long: {elapsed:?}"
        );

        // 4. Structured pipeline_error_detail is preferred over noisy stderr warnings,
        // and Python env isolation (PYTHONNOUSERSITE=1, TMP/TEMP/TMPDIR=work/tmp, cwd=work_dir,
        // stripped PYTHONPATH/VIRTUAL_ENV) is strictly enforced.
        let iso_script = kit_dir.join("iso_pipeline.py");
        fs::write(
            &iso_script,
            r#"import json, os, pathlib, sys
assert os.environ.get("PYTHONNOUSERSITE") == "1"
assert os.environ.get("PYTHONDONTWRITEBYTECODE") == "1"
assert "PYTHONPATH" not in os.environ
assert "VIRTUAL_ENV" not in os.environ
work = pathlib.Path(sys.argv[sys.argv.index("--work-dir") + 1]).resolve()
assert pathlib.Path.cwd().resolve() == work
tmp = (work / "tmp").resolve()
assert pathlib.Path(os.environ["TMPDIR"]).resolve() == tmp
sys.stderr.write("noisy compiler warning: unused variable x\n" * 5)
sys.stderr.flush()
print(json.dumps({"event": "error", "stage": "compile_rpls", "detail": "exact structured root cause"}))
sys.exit(1)
"#,
        )
        .unwrap();
        let resolved_iso = ResolvedKit {
            pipeline_script: iso_script,
            ..resolved_sleep
        };
        let iso_events: Arc<Mutex<Vec<AcnhBuildProgress>>> = Arc::new(Mutex::new(Vec::new()));
        let iso_events_cap = Arc::clone(&iso_events);
        let iso_emitter = ProgressEmitter::new(
            move |ev| iso_events_cap.lock().unwrap().push(ev),
            Instant::now(),
            out_title_dir.to_string_lossy().to_string(),
        );
        let iso_err = run_python_pipeline(
            &resolved_iso,
            &work_dir,
            &out_title_dir,
            false,
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            &iso_emitter,
        )
        .await
        .unwrap_err();
        assert!(
            iso_err.contains("exact structured root cause"),
            "expected structured error over noisy stderr, got: {iso_err}"
        );
        assert!(
            !iso_err.contains("noisy compiler warning"),
            "noisy stderr should not mask structured pipeline error: {iso_err}"
        );

        // Calling emit_terminal_once after run_python_pipeline already emitted "error"
        // must NOT duplicate the error event or reset percent to 0.0%.
        iso_emitter.emit_terminal_once("error", iso_err);
        let recorded_iso = iso_events.lock().unwrap();
        let err_count = recorded_iso.iter().filter(|e| e.stage == "error").count();
        assert_eq!(err_count, 1, "must not double-emit error event");
        assert!(
            recorded_iso.last().unwrap().percent >= 20.0,
            "error percent must not drop to 0.0%"
        );
    }

    #[test]
    fn output_folder_unification_workspace_lock_stale_siblings_and_switch_dump_manifest() {
        // 1. Unified decrypt folder default & explicit override + FAT32 / ASCII / leading-dot guards
        assert_eq!(
            sanitize_output_folder_name(None, "decrypt").unwrap(),
            "ACNH_WiiU"
        );
        assert_eq!(
            sanitize_output_folder_name(Some("My_ACNH"), "decrypt").unwrap(),
            "My_ACNH"
        );
        assert_eq!(
            compute_destination_path("decrypt", Path::new("/out"), "ACNH_WiiU"),
            PathBuf::from("/out/ACNH_WiiU")
        );
        assert_eq!(
            compute_destination_path("decrypt", Path::new("/out"), "CustomDec"),
            PathBuf::from("/out/CustomDec")
        );
        assert!(sanitize_wup_folder_name(Some(".hidden")).is_err());
        assert!(sanitize_wup_folder_name(Some("CON")).is_err());
        assert!(sanitize_wup_folder_name(Some("NUL.txt")).is_err());
        assert!(sanitize_wup_folder_name(Some("Кириллица")).is_err());
        assert!(sanitize_wup_folder_name(Some(&"A".repeat(129))).is_err());

        // 2. Windows volume path normalization strips \\?\ and compares case-insensitively
        assert_eq!(
            normalize_windows_volume_path(r"\\?\c:\Users\Test"),
            r"C:\USERS\TEST"
        );
        assert!(windows_path_starts_with_mount(r"C:\USERS\TEST", r"C:\"));
        assert!(!windows_path_starts_with_mount(r"C:\USERS2", r"C:\USERS"));

        // 3. Cross-process workspace lock blocks concurrent acquire & recovers stale dead PID
        let tmp = TempDir::new().unwrap();
        let ws = tmp.path().join("ws");
        fs::create_dir_all(&ws).unwrap();
        {
            let _lock1 = WorkspaceLockGuard::acquire(&ws).expect("first lock succeeds");
            assert!(
                WorkspaceLockGuard::acquire(&ws).is_err(),
                "second concurrent lock must fail"
            );
        }
        // After drop, lock file is removed and re-acquire succeeds.
        assert!(!ws.join(WORKSPACE_LOCK_FILE).exists());
        // Simulate stale lock from a dead PID (999_999_999).
        fs::write(ws.join(WORKSPACE_LOCK_FILE), "pid=999999999\ntimestamp=1\n").unwrap();
        {
            let _recovered =
                WorkspaceLockGuard::acquire(&ws).expect("stale lock from dead PID must recover");
            assert!(ws.join(WORKSPACE_LOCK_FILE).is_file());
        }

        // 4. prepare_atomic_dest_staging cleans stale .{base}.tmp-* and .{base}.old-* siblings
        let out_parent = tmp.path().join("dest_parent");
        let final_dest = out_parent.join("ACNH_WiiU");
        fs::create_dir_all(out_parent.join(".ACNH_WiiU.tmp-12345")).unwrap();
        fs::create_dir_all(out_parent.join(".ACNH_WiiU.old-54321")).unwrap();
        fs::create_dir_all(&final_dest).unwrap();
        let (_staged, _guard) =
            prepare_atomic_dest_staging(&out_parent, &final_dest, 1024).unwrap();
        assert!(!out_parent.join(".ACNH_WiiU.tmp-12345").exists());
        assert!(!out_parent.join(".ACNH_WiiU.old-54321").exists());

        // 5. Switch dump .source_manifest.json hit/miss verification
        let src_file = tmp.path().join("acnh_v100.nsp");
        fs::write(&src_file, b"fake-nsp-payload").unwrap();
        let dump_dir = tmp.path().join("switch_dump");
        let exefs_dir = dump_dir.join("exefs");
        let romfs_dir = dump_dir.join("romfs");
        let rstb_dir = romfs_dir.join("System").join("Resource");
        fs::create_dir_all(&exefs_dir).unwrap();
        fs::create_dir_all(&rstb_dir).unwrap();

        let main_bytes = b"main-binary-bytes";
        let sdk_bytes = b"sdk-binary-bytes";
        fs::write(exefs_dir.join("main"), main_bytes).unwrap();
        fs::write(exefs_dir.join("sdk"), sdk_bytes).unwrap();
        fs::write(exefs_dir.join("main.npdm"), b"META").unwrap();
        fs::write(rstb_dir.join("ResourceSizeTable.srsizetable"), b"RSTBdata").unwrap();
        let icon_path = dump_dir.join("icon.jpg");
        fs::write(&icon_path, b"\xFF\xD8\xFF\xE0").unwrap();

        let main_sha = hex::encode(Sha256::digest(main_bytes));
        let sdk_sha = hex::encode(Sha256::digest(sdk_bytes));
        let extracted = ExtractedSwitchDump {
            exefs_dir: exefs_dir.clone(),
            romfs_dir: romfs_dir.clone(),
            control_icon_path: Some(icon_path.clone()),
            main_sha256: main_sha.clone(),
            sdk_sha256: sdk_sha.clone(),
        };
        write_switch_dump_manifest_atomic(&src_file, &dump_dir, &extracted).unwrap();

        let cancel = AtomicBool::new(false);
        let reused = try_reuse_cached_switch_dump(&src_file, &dump_dir, &main_sha, &sdk_sha, &cancel)
            .unwrap()
            .expect("matching manifest + files must hit cache");
        assert_eq!(reused.control_icon_path.as_deref(), Some(icon_path.as_path()));

        // Tampering with romfs file count invalidates cached dump.
        fs::write(romfs_dir.join("extra.bin"), b"extra").unwrap();
        assert!(
            try_reuse_cached_switch_dump(&src_file, &dump_dir, &main_sha, &sdk_sha, &cancel)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn transfer_speed_tracker_computes_moving_window_and_throttles() {
        let t0 = Instant::now();
        let mut tracker = TransferSpeedTracker::new(t0);
        let total = 200 * 1024 * 1024u64;

        // Micro-burst (< 50ms) avoids noisy fake speed spikes, while first callback still emits.
        assert_eq!(tracker.sample_at(t0 + Duration::from_millis(10), 2 * 1024 * 1024), 0);
        assert!(tracker.should_emit_at(t0 + Duration::from_millis(10), 2 * 1024 * 1024, total));

        // Within throttle interval (< 120ms since first emit) -> suppressed.
        assert!(!tracker.should_emit_at(t0 + Duration::from_millis(80), 4 * 1024 * 1024, total));

        // Steady 20 MiB/s transfer over 1 second -> ~20 MiB/s and allowed after 120ms.
        let bps_1s = tracker.sample_at(t0 + Duration::from_secs(1), 20 * 1024 * 1024);
        assert!(
            (19 * 1024 * 1024..=21 * 1024 * 1024).contains(&bps_1s),
            "expected ~20 MiB/s, got {bps_1s}"
        );
        assert!(tracker.should_emit_at(t0 + Duration::from_secs(1), 20 * 1024 * 1024, total));

        // Simulate throughput drop to 5 MiB/s across subsequent seconds so the 3s moving window adapts.
        let mut bytes = 20 * 1024 * 1024u64;
        let mut last_bps = bps_1s;
        for sec in 2..=6u64 {
            bytes += 5 * 1024 * 1024;
            last_bps = tracker.sample_at(t0 + Duration::from_secs(sec), bytes);
        }
        assert!(
            (4 * 1024 * 1024..=6 * 1024 * 1024).contains(&last_bps),
            "moving window should adapt to ~5 MiB/s, got {last_bps}"
        );

        // Final completion (cur >= total) always emits even immediately after a previous emit.
        let t_done = t0 + Duration::from_secs(6) + Duration::from_millis(10);
        assert!(tracker.should_emit_at(t0 + Duration::from_secs(6), bytes, total));
        assert!(tracker.should_emit_at(t_done, total, total));
    }

    #[test]
    fn two_pass_wup_and_copy_progress_mappers_are_monotonic_and_1x() {
        let total = 3_800_000_000u64;

        let (p1, f1, d1) = map_wup_pack_progress(0, total, "hash:00000014.h3");
        let (p2, f2, d2) = map_wup_pack_progress(total / 2, total, "hash:00000014.h3");
        let (p3, f3, d3) = map_wup_pack_progress(total, total, "hash:done");
        let (p4, f4, d4) = map_wup_pack_progress(0, total, "pack:00000014.app");
        let (p5, f5, d5) = map_wup_pack_progress(total / 2, total, "pack:00000014.app");
        let (p6, f6, d6) = map_wup_pack_progress(total, total, "pack:title.tmd");

        assert_eq!((p1, p2, p3, p4, p5, p6), (1, 1, 1, 2, 2, 2));
        assert!((f1 - 0.0).abs() < 1e-9);
        assert!((f2 - 0.25).abs() < 1e-6);
        assert!((f3 - 0.5).abs() < 1e-9);
        assert!((f4 - 0.5).abs() < 1e-9);
        assert!((f5 - 0.75).abs() < 1e-6);
        assert!((f6 - 1.0).abs() < 1e-9);
        assert!(d1.contains("Подготовка файлов WUP"));
        assert!(d2.contains("00000014.h3"));
        assert_eq!(d3, "Подготовка файлов WUP...");
        assert!(d4.contains("Упаковка WUP"));
        assert!(d5.contains("00000014.app"));
        assert_eq!(d6, "Упаковка WUP...");

        let (c1, cf1, cd1) = map_verified_copy_progress(total / 2, total, "copy:00000014.app", true);
        let (c2, cf2, cd2) = map_verified_copy_progress(total, total, "copy:done", true);
        let (c3, cf3, cd3) =
            map_verified_copy_progress(total / 2, total, "verify:00000014.app", true);
        let (c4, cf4, cd4) = map_verified_copy_progress(total, total, "verified", true);
        assert_eq!((c1, c2, c3, c4), (1, 1, 2, 3));
        assert!((cf1 - 0.25).abs() < 1e-6);
        assert!((cf2 - 0.5).abs() < 1e-9);
        assert!((cf3 - 0.75).abs() < 1e-6);
        assert!((cf4 - 1.0).abs() < 1e-9);
        assert!(cd1.starts_with("Запись на SD:"));
        assert_eq!(cd2, "Запись на SD...");
        assert!(cd3.starts_with("Проверка на SD:"));
        assert!(cd4.contains("Проверка на SD"));
    }

    #[test]
    fn validate_boot_movie_h264_enforces_cafe_os_size_sps_and_no_aud() {
        let tmp = TempDir::new().unwrap();
        let movie = tmp.path().join("bootMovie.h264");

        // Exact Cafe OS 80 KiB (81_920 B) cap with SPS start and zero AUD NALs passes.
        assert_eq!(MAX_BOOT_MOVIE_H264_BYTES, 81_920);
        fs::write(&movie, sample_valid_boot_movie(81_920)).unwrap();
        assert!(validate_boot_movie_h264(&movie).is_ok());

        // 1 byte over 80 KiB fails.
        fs::write(&movie, sample_valid_boot_movie(81_921)).unwrap();
        assert!(validate_boot_movie_h264(&movie).is_err());

        // Starting with AUD (00 00 00 01 09) instead of SPS (00 00 00 01 67) fails.
        let mut aud_first = vec![0x42u8; 64];
        aud_first[..5].copy_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x09]);
        fs::write(&movie, &aud_first).unwrap();
        assert!(validate_boot_movie_h264(&movie).is_err());

        // Embedded 4-byte AUD NAL (00 00 00 01 09) fails.
        let mut aud4 = sample_valid_boot_movie(64);
        aud4[30..35].copy_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x09]);
        fs::write(&movie, &aud4).unwrap();
        assert!(validate_boot_movie_h264(&movie).is_err());

        // Embedded 3-byte AUD NAL (00 00 01 09) fails.
        let mut aud3 = sample_valid_boot_movie(64);
        aud3[30..34].copy_from_slice(&[0x00, 0x00, 0x01, 0x09]);
        fs::write(&movie, &aud3).unwrap();
        assert!(validate_boot_movie_h264(&movie).is_err());
    }

    #[test]
    fn target_free_space_threshold_fits_8gb_sd_cards() {
        // Fresh 8 GB SD card (~7.46 GiB total) needs 4 GiB for the ~3.54 GiB ACNH WUP.
        assert_eq!(compute_target_required_bytes(0), 4 * GIB);
        // Tight 8 GB SD card with 3.54 GiB existing ACNH + 600 MiB free must be accepted
        // (600 MiB + 3.54 GiB >= 4 GiB and 600 MiB >= 128 MiB safety floor before in-place delete).
        let existing_wup = 3_802_930_672u64;
        let required_overwrite = compute_target_required_bytes(existing_wup);
        assert_eq!(required_overwrite, MIN_TARGET_FREE_BYTES - existing_wup);
        assert!(600 * MIB >= required_overwrite);
        assert!(400 * MIB < required_overwrite);
        // Full 4 GiB existing folder still enforces the 128 MiB safety floor.
        assert_eq!(compute_target_required_bytes(4 * GIB), 128 * MIB);
        assert!(128 * MIB >= compute_target_required_bytes(4 * GIB));
        assert!(64 * MIB < compute_target_required_bytes(4 * GIB));
        // Partial previous folder (2 GiB) requires the remaining 2 GiB.
        assert_eq!(compute_target_required_bytes(2 * GIB), 2 * GIB);
    }
}
