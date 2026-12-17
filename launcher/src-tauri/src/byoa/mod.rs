pub mod games;
pub mod inputs;
pub mod patch;
pub mod wuhb;
pub mod wup_pack;

use crate::drives::available_space_for_path;
use anyhow::{anyhow, bail, Context, Result};
use inputs::{open_virtual_source, parse_user_keys, InputKind, OpenOptions, UserKeys, VirtualSource};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Instant;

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
    pub wiiu_common_key_hex: Option<String>,
    #[serde(default)]
    pub keys_path: Option<String>,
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

fn build_open_options(
    wiiu_common_key_hex: Option<&str>,
    keys_path: Option<&str>,
) -> Result<OpenOptions> {
    let wiiu_common_key = match wiiu_common_key_hex.map(str::trim).filter(|s| !s.is_empty()) {
        Some(hex_str) => {
            let raw = hex::decode(hex_str.trim_start_matches("0x"))
                .context("Wii U Common Key must be a valid 32-character hex string")?;
            if raw.len() != 16 {
                bail!(
                    "Wii U Common Key must be exactly 16 bytes (32 hex chars), got {} bytes",
                    raw.len()
                );
            }
            let mut key = [0u8; 16];
            key.copy_from_slice(&raw);
            Some(key)
        }
        None => None,
    };

    let keys_path = keys_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    Ok(OpenOptions {
        wiiu_common_key,
        disc_key: None,
        keys_path,
    })
}

/// Resolve the exact final destination file or folder path for a BYOA build output.
pub fn resolve_byoa_destination(
    info: &ByoaGameInfo,
    format: OutputFormat,
    target_mode: &str,
    target_root: &Path,
) -> Result<PathBuf> {
    let clean_wuhb = info
        .default_wuhb_filename
        .clone()
        .unwrap_or_else(|| format!("{}.wuhb", info.slug));
    let clean_wup = info
        .default_wup_folder_name
        .clone()
        .unwrap_or_else(|| format!("{}_WiiU", info.slug));
    let clean_dec = info
        .default_decrypted_folder_name
        .clone()
        .unwrap_or_else(|| format!("{}_WiiU-Decrypted", info.slug));

    match (target_mode, format) {
        ("sd_auto", OutputFormat::Wuhb) => Ok(target_root.join("wiiu").join("apps").join(clean_wuhb)),
        ("sd_auto", OutputFormat::Wup) => Ok(target_root.join("install").join(clean_wup)),
        ("sd_auto", OutputFormat::Decrypted) => Ok(target_root.join(clean_dec)),
        ("folder", OutputFormat::Wuhb) => Ok(target_root.join(clean_wuhb)),
        ("folder", OutputFormat::Wup) => Ok(target_root.join(clean_wup)),
        ("folder", OutputFormat::Decrypted) => Ok(target_root.join(clean_dec)),
        ("decrypt", OutputFormat::Decrypted) => Ok(target_root.join(clean_dec)),
        ("decrypt", OutputFormat::Wup) => Ok(target_root.join(clean_wup)),
        ("decrypt", OutputFormat::Wuhb) => Ok(target_root.join(clean_wuhb)),
        _ => bail!(
            "Unsupported target_mode '{}' for format '{}'",
            target_mode,
            format.as_str()
        ),
    }
}

/// Inspect any user-dropped file or directory and auto-detect which BYOA game it belongs to.
pub fn inspect_input(req: &InspectRequest) -> Result<InputInspection> {
    let input_path = PathBuf::from(req.input_path.trim());
    if !input_path.exists() {
        bail!("Input path does not exist: {}", input_path.display());
    }

    let open_opts = build_open_options(
        req.wiiu_common_key_hex.as_deref(),
        req.keys_path.as_deref(),
    )?;
    let user_keys = parse_user_keys(&open_opts)?;

    // Special friendly diagnostic if encrypted WUD/WUX or encrypted retail WUP lacks keys
    let source = match open_virtual_source(&input_path, &open_opts) {
        Ok(src) => src,
        Err(err) => {
            let msg = format!("{err:#}");
            if msg.contains("NEEDS_WIIU_COMMON_KEY") || msg.contains("NEEDS_DISC_KEY") {
                let kind = inputs::detect_input_kind(&input_path);
                let clean_msg = msg
                    .strip_prefix("NEEDS_WIIU_COMMON_KEY:")
                    .or_else(|| msg.strip_prefix("NEEDS_DISC_KEY:"))
                    .map(str::trim)
                    .unwrap_or(&msg)
                    .to_string();
                return Ok(InputInspection {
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
                });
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
        if pb.exists() {
            if let Ok(src) = open_virtual_source(&pb, &open_opts) {
                extra_sources.push(src);
            }
            extra_paths.push(pb);
        }
    }

    let ctx = InspectContext {
        extra_sources: &extra_sources,
        extra_paths: &extra_paths,
        user_keys: &user_keys,
    };

    let mut builders = all_builders();
    if let Some(pref) = req.preferred_game_id.as_deref() {
        builders.sort_by_key(|b| {
            let info = b.info();
            if info.id.eq_ignore_ascii_case(pref) || info.slug.eq_ignore_ascii_case(pref) {
                0
            } else {
                1
            }
        });
    }

    let mut best_fallback: Option<InputInspection> = None;
    for builder in builders {
        match builder.inspect(Arc::clone(&source), &ctx) {
            Ok(Some(insp)) => {
                if insp.status == InspectionStatus::Ready {
                    return Ok(insp);
                }
                if best_fallback.is_none() {
                    best_fallback = Some(insp);
                }
            }
            Ok(None) => continue,
            Err(_) => continue,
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
        message: format!(
            "Could not match this input ({} files) to a supported game.",
            entry_count
        ),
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

/// Orchestrates a complete local game build + install onto SD card or folder.
pub fn build_and_install(
    req: &BuildRequest,
    cancel: Arc<AtomicBool>,
    on_progress: &(dyn Fn(BuildProgress) + Send + Sync),
) -> Result<BuildResult> {
    let started = Instant::now();
    if cancel.load(Ordering::Relaxed) {
        bail!("Build cancelled by user (cancelled)");
    }

    let builder = find_builder(&req.game_id)
        .ok_or_else(|| anyhow!("Unsupported game: {}", req.game_id))?;
    let info = builder.info();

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
    if !input_path.exists() {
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

    let run_build = || -> Result<BuiltArtifact> {
        let open_opts = build_open_options(
            req.wiiu_common_key_hex.as_deref(),
            req.keys_path.as_deref(),
        )?;
        let user_keys = parse_user_keys(&open_opts)?;
        let source = open_virtual_source(&input_path, &open_opts).map_err(|err| {
            let msg = format!("{err:#}");
            if let Some(clean) = msg
                .strip_prefix("NEEDS_WIIU_COMMON_KEY:")
                .or_else(|| msg.strip_prefix("NEEDS_DISC_KEY:"))
            {
                anyhow!("{}", clean.trim())
            } else {
                err
            }
        })?;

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
            if let Ok(src) = open_virtual_source(&pb, &open_opts) {
                extra_sources.push(src);
            }
            extra_paths.push(pb);
        }

        let inspect_ctx = InspectContext {
            extra_sources: &extra_sources,
            extra_paths: &extra_paths,
            user_keys: &user_keys,
        };

        if let Some(insp) = builder.inspect(Arc::clone(&source), &inspect_ctx)? {
            if let Some(est) = insp.estimated_output_bytes {
                if let Some(free) = available_space_for_path(&target_root) {
                    let needed = est.saturating_add(32 * 1024 * 1024);
                    if free < needed {
                        bail!(
                            "Not enough free space on destination drive: need {} MiB, available {} MiB",
                            needed / (1024 * 1024),
                            free / (1024 * 1024)
                        );
                    }
                }
            }
        }

        let destination =
            resolve_byoa_destination(&info, req.output_format, &req.target_mode, &target_root)?;
        if req.output_format == OutputFormat::Wuhb && destination.is_dir() {
            bail!(
                "Destination path '{}' is an existing directory and cannot be overwritten with a .wuhb file",
                destination.display()
            );
        }
        if matches!(req.output_format, OutputFormat::Wup | OutputFormat::Decrypted)
            && destination.is_file()
        {
            bail!(
                "Destination path '{}' is an existing file and cannot be overwritten with a folder",
                destination.display()
            );
        }

        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create destination parent {}", parent.display())
            })?;
        }

        let work_temp = tempfile::Builder::new()
            .prefix("parhelio-byoa-")
            .tempdir()
            .context("Failed to create temporary build workspace")?;

        let patch_pack_override = req
            .patch_pack_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        let build_ctx = BuildContext {
            work_dir: work_temp.path(),
            destination_path: &destination,
            extra_sources: &extra_sources,
            extra_paths: &extra_paths,
            patch_pack_override: patch_pack_override.as_deref(),
            user_keys: &user_keys,
            cancel: Arc::clone(&cancel),
            progress: on_progress,
        };

        builder.build(source, req.output_format, &build_ctx)
    };

    let artifact = match run_build() {
        Ok(art) => art,
        Err(err) => {
            let phase = if cancel.load(Ordering::Relaxed) {
                "cancelled"
            } else {
                "error"
            };
            on_progress(BuildProgress {
                game_id: info.id.clone(),
                phase: phase.to_string(),
                percent: 0.0,
                current_step: 0,
                total_steps: 0,
                bytes_done: 0,
                bytes_total: 0,
                current_file: String::new(),
                message: format!("{err:#}"),
            });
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

    #[test]
    fn external_builder_registration_inspect_and_build_flow() -> Result<()> {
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
            wiiu_common_key_hex: None,
            keys_path: None,
        })?;
        assert_eq!(insp.matched_game_id.as_deref(), Some("test-external-game"));
        assert_eq!(insp.status, InspectionStatus::Ready);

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

        // Encrypted WUP folder lacking ticket/key should return NeedsCommonKey without internal prefix
        let tmp = tempfile::tempdir()?;
        let wup_dir = tmp.path().join("enc_wup");
        std::fs::create_dir_all(&wup_dir)?;
        let mut tmd = vec![0u8; 0xB04 + 48];
        tmd[0x1DE..0x1E0].copy_from_slice(&1u16.to_be_bytes());
        std::fs::write(wup_dir.join("title.tmd"), &tmd)?;
        std::fs::write(wup_dir.join("00000000.app"), vec![0xAAu8; 32])?;
        let insp = inspect_input(&InspectRequest {
            input_path: wup_dir.to_string_lossy().to_string(),
            extra_input_paths: vec![],
            preferred_game_id: None,
            wiiu_common_key_hex: None,
            keys_path: None,
        })?;
        assert_eq!(insp.status, InspectionStatus::NeedsCommonKey);
        assert!(!insp.message.starts_with("NEEDS_WIIU_COMMON_KEY:"));
        Ok(())
    }
}
