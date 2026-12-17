use crate::acnh_builder::kit::{self, ResolvedKit};
use crate::acnh_builder::switch_ingest::{self, ExtractedSwitchDump};
use crate::acnh_builder::wup_pack;
use crate::drives::available_space_for_path;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const DEFAULT_WUP_FOLDER_NAME: &str = "ACNH_WiiU_WUP_NoLog";
const DECRYPTED_FOLDER_NAME: &str = "ACNH_WiiU_Decrypted";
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
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(200);
const STDERR_TAIL_MAX_LINES: usize = 80;
const STDOUT_TAIL_MAX_LINES: usize = 30;
const MAX_DIAG_LINE_LEN: usize = 512;

const GIB: u64 = 1024 * 1024 * 1024;
const MIN_FULL_WORKSPACE_FREE_BYTES: u64 = 16 * GIB;
const MIN_RUNTIME_ONLY_WORKSPACE_FREE_BYTES: u64 = 1 * GIB;
const MIN_SD_STAGE_WORKSPACE_FREE_BYTES: u64 = 8 * GIB;
const MIN_TARGET_FREE_BYTES: u64 = 8 * GIB;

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

struct ProgressEmitter<F> {
    callback: Arc<Mutex<F>>,
    started_at: Instant,
    destination_path: String,
}

impl<F> Clone for ProgressEmitter<F> {
    fn clone(&self) -> Self {
        Self {
            callback: Arc::clone(&self.callback),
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
            callback: Arc::new(Mutex::new(callback)),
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
        let elapsed_seconds = (self.started_at.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        let event = AcnhBuildProgress {
            stage: stage.to_string(),
            percent: (clamped * 10.0).round() / 10.0,
            stage_current,
            stage_total,
            speed_bytes_per_sec,
            detail: detail.into(),
            elapsed_seconds,
            destination_path: self.destination_path.clone(),
        };
        if let Ok(mut cb) = self.callback.lock() {
            cb(event);
        }
    }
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
    let can_fast_update_runtime = has_cached_game_build;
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
    let wup_folder = sanitize_wup_folder_name(req.wup_folder_name.as_deref()).unwrap_or_else(|_| {
        DEFAULT_WUP_FOLDER_NAME.to_string()
    });
    let preliminary_dest = compute_destination_path(&mode, &target_root, &wup_folder);
    let emitter = ProgressEmitter::new(
        on_progress,
        started_at,
        preliminary_dest.to_string_lossy().to_string(),
    );

    match run_acnh_build_inner(req, Arc::clone(&cancel), emitter.clone(), started_at).await {
        Ok(result) => Ok(result),
        Err(err) => {
            let is_cancelled = cancel.load(Ordering::Relaxed)
                || err.to_ascii_lowercase().contains("(cancelled)");
            let terminal_stage = if is_cancelled { "cancelled" } else { "error" };
            emitter.emit(terminal_stage, 0.0, 0, 0, 0, err.clone());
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
    if !target_root.exists() || !target_root.is_dir() {
        return Err(format!(
            "Целевой каталог недоступен или SD-карта отключена: {}",
            target_root.display()
        ));
    }

    let wup_folder_name = sanitize_wup_folder_name(req.wup_folder_name.as_deref())?;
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

    // Check either cached game build (runtime-only update) or Switch v1.0.0 source (full build)
    let mut resolved_prod_keys: Option<PathBuf> = None;
    let source_path = PathBuf::from(req.source_path.trim());

    if req.runtime_only_update {
        let cache = inspect_cache_status_at(&workspace_root);
        if !cache.can_fast_update_runtime {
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

    // Free disk space check (workspace + target)
    check_free_disk_space(
        &workspace_root,
        &target_root,
        &final_dest_path,
        &target_mode,
        req.runtime_only_update,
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

    let local_kit_path = req
        .local_kit_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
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

    let extracted_dump: Option<ExtractedSwitchDump> = if !req.runtime_only_update {
        emitter.emit(
            "extracting_switch",
            10.0,
            0,
            0,
            0,
            "Извлечение и проверка SHA-256 дампа Switch v1.0.0...",
        );

        let dump_dir = work_dir.join("switch_dump");
        let src_for_extract = source_path.clone();
        let keys_for_extract = resolved_prod_keys.clone();
        let cancel_for_extract = Arc::clone(&cancel);
        let emitter_extract = emitter.clone();

        let dump = tokio::task::spawn_blocking(move || {
            let mut progress_cb = |cur: u64, total: u64, detail: &str| {
                let frac = if total > 0 {
                    (cur as f64 / total as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pct = 10.0 + frac * 10.0;
                emitter_extract.emit("extracting_switch", pct, cur, total, 0, detail);
            };
            switch_ingest::extract_switch_source(
                &src_for_extract,
                keys_for_extract.as_deref(),
                &dump_dir,
                &cancel_for_extract,
                &mut progress_cb,
            )
        })
        .await
        .map_err(|e| format!("Ошибка потока извлечения дампа Switch: {e}"))??;

        // Defense-in-depth SHA-256 check against v1.0.0 golden hashes
        if !dump
            .main_sha256
            .eq_ignore_ascii_case(switch_ingest::EXPECTED_MAIN_SHA256)
        {
            return Err(format!(
                "SHA-256 исполняемого файла 'main' не соответствует ACNH v1.0.0 (ожидалось {}, получено {})",
                switch_ingest::EXPECTED_MAIN_SHA256,
                dump.main_sha256
            ));
        }
        if !dump
            .sdk_sha256
            .eq_ignore_ascii_case(switch_ingest::EXPECTED_SDK_SHA256)
        {
            return Err(format!(
                "SHA-256 модуля 'sdk' не соответствует ACNH v1.0.0 (ожидалось {}, получено {})",
                switch_ingest::EXPECTED_SDK_SHA256,
                dump.sdk_sha256
            ));
        }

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

    // Verify staged Wii U title layout
    for sub in ["code", "content", "meta"] {
        let p = out_title_dir.join(sub);
        if !p.is_dir() {
            return Err(format!(
                "Скрипт сборки завершился без создания каталога '{}'",
                p.display()
            ));
        }
    }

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
                "Копирование распакованного пакета...",
            );

            let (tmp_dest, mut tmp_guard) = prepare_atomic_dest_staging(
                &target_root,
                &final_dest_path,
                side_by_side_needed,
            )?;

            let src_dir = out_title_dir.clone();
            let dst_dir = tmp_dest.clone();
            let cancel_copy = Arc::clone(&cancel);
            let emitter_copy = emitter.clone();

            let (bytes, files) = tokio::task::spawn_blocking(move || {
                let mut cb = |cur: u64, total: u64, detail: &str| {
                    let frac = if total > 0 {
                        (cur as f64 / total as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let pct = out_start_pct + frac * (100.0 - out_start_pct);
                    emitter_copy.emit("copying_sd", pct, cur, total, 0, detail);
                };
                wup_pack::copy_dir_verified(&src_dir, &dst_dir, &cancel_copy, &mut cb)
            })
            .await
            .map_err(|e| format!("Ошибка потока копирования расшифрованной игры: {e}"))??;

            atomic_swap_dir(&tmp_dest, &final_dest_path)?;
            tmp_guard.disarm();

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
                let mut cb = |cur: u64, total: u64, detail: &str| {
                    let frac = if total > 0 {
                        (cur as f64 / total as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let pct = out_start_pct + frac * (pack_hi - out_start_pct);
                    emitter_pack.emit("packing_wup", pct, cur, total, 0, detail);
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
                let mut cb = |cur: u64, total: u64, detail: &str| {
                    let frac = if total > 0 {
                        (cur as f64 / total as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let pct = out_start_pct + frac * (pack_hi - out_start_pct);
                    emitter_pack.emit("packing_wup", pct, cur, total, 0, detail);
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

            let (copied_bytes, copied_files) = tokio::task::spawn_blocking(move || {
                let mut cb = |cur: u64, total: u64, detail: &str| {
                    let frac = if total > 0 {
                        (cur as f64 / total as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let pct = verify_hi + frac * (100.0 - verify_hi);
                    emitter_copy.emit("copying_sd", pct, cur, total, 0, detail);
                };
                wup_pack::copy_dir_verified(&stage_dir_copy, &sd_dest_copy, &cancel_copy, &mut cb)
            })
            .await
            .map_err(|e| format!("Ошибка потока копирования на SD-карту: {e}"))??;

            atomic_swap_dir(&tmp_sd_dest, &final_dest_path)?;
            tmp_sd_guard.disarm();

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

    let mut cmd = Command::new(&resolved_kit.python_bin);
    cmd.arg("-u")
        .arg(&resolved_kit.pipeline_script)
        .arg("--kit-dir")
        .arg(&resolved_kit.kit_dir)
        .arg("--runtime-dir")
        .arg(&resolved_kit.runtime_dir)
        .arg("--work-dir")
        .arg(work_dir)
        .arg("--out-title-dir")
        .arg(out_title_dir)
        .arg("--json-progress");

    if let Some(j) = jobs.filter(|&n| n > 0) {
        cmd.arg("--jobs").arg(j.to_string());
    }

    if runtime_only {
        cmd.arg("--runtime-only");
    } else if let Some(dump) = extracted_dump {
        cmd.arg("--exefs-dir")
            .arg(&dump.exefs_dir)
            .arg("--romfs-dir")
            .arg(&dump.romfs_dir);
        if let Some(ref icon_path) = dump.control_icon_path {
            cmd.arg("--control-icon").arg(icon_path);
        }
    }

    cmd.env("PYTHONUNBUFFERED", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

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
            resolved_kit.pipeline_script.display(),
            resolved_kit.python_bin.display()
        )
    })?;

    let child_pid = child.id();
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
        let diag = if !stderr_tail.is_empty() {
            stderr_tail
                .iter()
                .rev()
                .take(15)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        } else if let Some(ref structured) = pipeline_error_detail {
            structured.clone()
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
    // On Windows, run `taskkill /T /F` BEFORE sysinfo sweep while `root_pid` is still in
    // the process table so the entire tree (including freshly spawned grandchildren) is killed.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &root_pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    // Walk process tree via sysinfo and kill descendants bottom-up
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

    // OS-level process-group hard kill on Unix to catch any freshly forked workers
    #[cfg(unix)]
    {
        let pgid = format!("-{root_pid}");
        let _ = std::process::Command::new("kill")
            .args(["-9", &pgid])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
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

fn sanitize_wup_folder_name(raw: Option<&str>) -> Result<String, String> {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Ok(DEFAULT_WUP_FOLDER_NAME.to_string());
    }
    if trimmed == "."
        || trimmed == ".."
        || trimmed.ends_with('.')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains('\0')
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(format!("Некорректное имя папки WUP: {trimmed}"));
    }
    Ok(trimmed.to_string())
}

fn compute_destination_path(target_mode: &str, target_root: &Path, wup_folder_name: &str) -> PathBuf {
    match target_mode {
        "decrypt" => target_root.join(DECRYPTED_FOLDER_NAME),
        "folder" => target_root.join(wup_folder_name),
        "sd_auto" => target_root.join("install").join(wup_folder_name),
        _ => target_root.join(wup_folder_name),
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

        let disks = sysinfo::Disks::new_with_refreshed_list();
        let mount_for = |target: &Path| -> Option<String> {
            let mut best: Option<(usize, String)> = None;
            for disk in disks.list() {
                let mp = disk.mount_point();
                let mp_res = fs::canonicalize(mp).unwrap_or_else(|_| mp.to_path_buf());
                if target.starts_with(&mp_res) {
                    let depth = mp_res.as_os_str().len();
                    if best.as_ref().map_or(true, |(d, _)| depth > *d) {
                        best = Some((
                            depth,
                            mp_res
                                .to_string_lossy()
                                .trim_end_matches(['\\', '/'])
                                .to_ascii_uppercase(),
                        ));
                    }
                }
            }
            best.map(|(_, m)| m)
        };

        if let (Some(ma), Some(mb)) = (mount_for(&res_a), mount_for(&res_b)) {
            return ma == mb;
        }

        // Fallback on Windows: compare drive prefix
        if let (
            Some(std::path::Component::Prefix(pa)),
            Some(std::path::Component::Prefix(pb)),
        ) = (res_a.components().next(), res_b.components().next())
        {
            return pa == pb;
        }
        false
    }
}

fn check_free_disk_space(
    workspace_root: &Path,
    target_root: &Path,
    final_dest_path: &Path,
    target_mode: &str,
    runtime_only_update: bool,
) -> Result<(), String> {
    let existing_work = dir_size_bytes(&workspace_root.join("work"));
    let ws_required = if runtime_only_update {
        if target_mode == "sd_auto" {
            MIN_SD_STAGE_WORKSPACE_FREE_BYTES
        } else {
            MIN_RUNTIME_ONLY_WORKSPACE_FREE_BYTES
        }
    } else {
        let base = MIN_FULL_WORKSPACE_FREE_BYTES
            .saturating_sub(existing_work)
            .max(2 * GIB);
        if target_mode == "sd_auto" {
            base.max(MIN_SD_STAGE_WORKSPACE_FREE_BYTES)
        } else {
            base
        }
    };

    let existing_dest = if final_dest_path.exists() {
        dir_size_bytes(final_dest_path)
    } else {
        0
    };
    let target_required = MIN_TARGET_FREE_BYTES
        .saturating_sub(existing_dest)
        .max(GIB);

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
                "Недостаточно свободного места на целевом диске / SD-карте '{}': доступно {:.2} ГБ, требуется не менее {:.1} ГБ.",
                target_root.display(),
                target_free as f64 / GIB as f64,
                target_required as f64 / GIB as f64
            ));
        }
    }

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

fn dir_size_bytes(root: &Path) -> u64 {
    if !root.exists() {
        return 0;
    }
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    #[cfg(unix)]
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();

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
        fs::remove_dir_all(path)
            .map_err(|e| format!("Не удалось удалить каталог '{}': {e}", path.display()))?;
    } else {
        fs::remove_file(path)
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

    // If an old output already exists and free space does not allow side-by-side staging,
    // remove the old copy upfront; otherwise preserve it until atomic swap succeeds.
    if final_dest_path.exists() {
        if let Some(free) = available_space_for_path(parent_root) {
            if free < needed_side_by_side_bytes {
                remove_output_subdir_if_exists(parent_root, final_dest_path)?;
            }
        }
    }

    let base_name = final_dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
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
        fs::rename(final_dest_path, &backup_dir).map_err(|e| {
            format!(
                "Не удалось переместить старый каталог '{}': {e}",
                final_dest_path.display()
            )
        })?;
    }

    if let Err(err) = fs::rename(tmp_dir, final_dest_path) {
        if had_existing && backup_dir.exists() {
            let _ = fs::rename(&backup_dir, final_dest_path);
        }
        return Err(format!(
            "Не удалось атомарно установить результат в '{}': {err}",
            final_dest_path.display()
        ));
    }

    if had_existing && backup_dir.exists() {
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

    fn write_valid_meta(meta_dir: &Path) {
        fs::create_dir_all(meta_dir).unwrap();
        for name in REQUIRED_META_BINARIES {
            fs::write(meta_dir.join(name), vec![1u8; 64]).unwrap();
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
        fs::create_dir_all(ws.join("kit")).unwrap();
        fs::write(ws.join("kit/pipeline.py"), "print('ok')\n").unwrap();
        fs::write(
            ws.join("kit/kit_info.json"),
            r#"{"kit_version":"2026.12.1","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#,
        )
        .unwrap();

        fs::create_dir_all(ws.join("runtime/0.9.4")).unwrap();
        fs::write(ws.join("runtime/0.9.4/acnh.rpx"), vec![1u8; 64]).unwrap();
        fs::write(
            ws.join("runtime/0.9.4/runtime_manifest.json"),
            r#"{"runtime_version":"0.9.4"}"#,
        )
        .unwrap();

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

        // 3. Add 11th game RPL (`acnh_sdk_0.rpl`) -> fast runtime update becomes enabled!
        fs::write(rpls_dir.join("acnh_sdk_0.rpl"), vec![0x7f, b'E', b'L', b'F']).unwrap();
        let ready = inspect_cache_status_at(ws);
        assert_eq!(ready.cached_rpls_count, 11);
        assert!(ready.has_cached_game_build);
        assert!(ready.can_fast_update_runtime);
        assert!(ready.workspace_bytes > 400);

        // 4. Negative strict precondition checks:
        // 4a. Missing work/meta/ -> can_fast_update_runtime MUST be false
        let meta_dir = ws.join("work/meta");
        fs::remove_file(meta_dir.join("bootMovie.h264")).unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        fs::write(meta_dir.join("bootMovie.h264"), vec![1u8; 64]).unwrap();
        assert!(inspect_cache_status_at(ws).can_fast_update_runtime);

        // 4b. Missing wiiu_shader_cb1.bin -> has_cached_shaders & can_fast_update_runtime MUST be false
        let cb1 = ws.join("work/shaders/wiiu_shader_cb1.bin");
        fs::remove_file(&cb1).unwrap();
        let no_cb1 = inspect_cache_status_at(ws);
        assert!(!no_cb1.has_cached_shaders);
        assert!(!no_cb1.can_fast_update_runtime);
        write_valid_shaders(&ws.join("work/shaders"));

        // 4c. Missing romfs_1.pak when npaks=2 -> has_cached_romfs MUST be false
        fs::remove_file(ws.join("work/romfs_pak/romfs_1.pak")).unwrap();
        let missing_pak = inspect_cache_status_at(ws);
        assert!(!missing_pak.has_cached_romfs);
        assert!(!missing_pak.can_fast_update_runtime);
        fs::write(ws.join("work/romfs_pak/romfs_1.pak"), vec![2u8; 256]).unwrap();

        // 4d. Missing work/exefs/ (and no work/title/content/exefs/) -> false
        fs::remove_dir_all(ws.join("work/exefs")).unwrap();
        assert!(!inspect_cache_status_at(ws).can_fast_update_runtime);
        // Fallback work/title/content/exefs/ restores validity
        write_valid_exefs(&ws.join("work/title/content/exefs"));
        assert!(inspect_cache_status_at(ws).can_fast_update_runtime);

        // 4e. Non-ELF RPL file is rejected
        fs::write(rpls_dir.join("acnh_sdk_0.rpl"), b"NOT_ELF_DATA").unwrap();
        let bad_elf = inspect_cache_status_at(ws);
        assert_eq!(bad_elf.cached_rpls_count, 10);
        assert!(!bad_elf.can_fast_update_runtime);

        // 5. clear_build_cache_at(keep_kit = true) removes work/ but preserves kit/ & runtime/
        clear_build_cache_at(ws, true).unwrap();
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
            r#"{"version":"W.10.3-safe-nolog"}"#,
        )
        .unwrap();
        assert_eq!(
            read_bundled_runtime_version(&bundled).as_deref(),
            Some("W.10.3-safe-nolog")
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
    }
}
