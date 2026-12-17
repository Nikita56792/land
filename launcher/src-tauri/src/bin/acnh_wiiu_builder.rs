use parhelio_launcher_lib::acnh_builder::{
    self, AcnhBuildProgress, AcnhBuildRequest, AcnhBuildResult, AcnhCacheStatus,
    SwitchSourceInspection,
};
use parhelio_launcher_lib::drives::{self, DriveInfo};
use serde::Serialize;
use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const BIN_NAME: &str = "acnh-wiiu-builder";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_WUP_FOLDER: &str = "ACNH_WiiU_WUP_NoLog";
const DEFAULT_DECRYPT_FOLDER: &str = "ACNH_WiiU";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Help {
        topic: Option<String>,
    },
    Version,
    Inspect {
        source: String,
        prod_keys: Option<String>,
        json: bool,
    },
    Build {
        source: String,
        target: String,
        mode: String,
        prod_keys: Option<String>,
        otp: Option<String>,
        wup_folder: Option<String>,
        runtime_only: bool,
        local_kit: Option<String>,
        jobs: Option<usize>,
        kit_manifest: Option<String>,
        json: bool,
    },
    UpdateRuntime {
        target: String,
        mode: String,
        otp: Option<String>,
        wup_folder: Option<String>,
        local_kit: Option<String>,
        jobs: Option<usize>,
        kit_manifest: Option<String>,
        json: bool,
    },
    CacheStatus {
        json: bool,
    },
    ClearCache {
        all: bool,
        json: bool,
    },
    Drives {
        json: bool,
    },
    Eject {
        mount_path: String,
        json: bool,
    },
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum NdjsonEvent<'a> {
    Progress(&'a AcnhBuildProgress),
    Result(&'a AcnhBuildResult),
    Error { message: &'a str, cancelled: bool },
}

fn print_main_help() {
    println!(
        "\
{BIN_NAME} {VERSION}
Clean-room Animal Crossing: New Horizons (Switch v1.0.0 -> Wii U) local builder CLI.

USAGE:
    {BIN_NAME} <COMMAND> [OPTIONS]

COMMANDS:
    inspect <source>        Inspect a Switch v1.0.0 dump (XCI/NSP/NSZ/XCZ/NCA/folder/ZIP/7z)
    build                   Build ACNH for Wii U from your local Switch v1.0.0 copy
    update-runtime          Fast ~10s runtime-only update using cached game build
    cache-status            Show local clean-room kit, runtime, and game cache status
    clear-cache             Clear cached build artifacts (use --all to remove kit & runtime too)
    drives                  List detected removable Wii U SD/USB drives
    eject <mount_path>      Safely eject a mounted SD/USB drive
    help [command]          Show help for a command

GLOBAL OPTIONS:
    -h, --help              Print help information
    -V, --version           Print version information

EXAMPLES:
    {BIN_NAME} inspect /path/to/acnh_v100.xci --json
    {BIN_NAME} drives
    {BIN_NAME} build --source /path/to/acnh.nsp --target /Volumes/WIIU --mode sd_auto --otp /Volumes/WIIU/otp.bin
    {BIN_NAME} build --source /path/to/acnh_folder --target ./out --mode decrypt
    {BIN_NAME} update-runtime --target /Volumes/WIIU --mode sd_auto --otp /Volumes/WIIU/otp.bin
    {BIN_NAME} cache-status --json
    {BIN_NAME} clear-cache --all"
    );
}

fn print_subcommand_help(topic: &str) -> Result<(), String> {
    match topic {
        "inspect" => println!(
            "\
USAGE:
    {BIN_NAME} inspect <source> [--prod-keys <path>] [--json]

ARGS:
    <source>                Path to Switch v1.0.0 XCI/NSP/NSZ/XCZ/NCA/folder/ZIP/7z

OPTIONS:
    --prod-keys <path>      Optional path to prod.keys (auto-discovered if omitted)
    --json                  Output inspection result as JSON
    -h, --help              Print help"
        ),
        "build" => println!(
            "\
USAGE:
    {BIN_NAME} build --source <path> --target <path> [OPTIONS]
    {BIN_NAME} build --runtime-only --target <path> [OPTIONS]

REQUIRED:
    --source <path>         Path to local ACNH Switch v1.0.0 dump (required unless --runtime-only)
    --target <path>         Destination SD card mount path or output directory

OPTIONS:
    --mode <mode>           Output mode: sd_auto | folder | decrypt [default: sd_auto]
    --runtime-only          Fast ~10s runtime-only update using cached game build
    --prod-keys <path>      Optional path to Switch prod.keys (auto-discovered if omitted)
    --otp <otp.bin|hex>     Wii U otp.bin file path or 32-hex Common Key (required for sd_auto/folder)
    --wup-folder <name>     Output folder name [default: {DEFAULT_WUP_FOLDER}, or {DEFAULT_DECRYPT_FOLDER} for decrypt]
    --local-kit <dir>       Use a local clean-room kit directory instead of downloading
    --jobs <N>              Parallel worker count for compilation/conversion
    --kit-manifest <file>   Override kit manifest filename
    --json                  Emit NDJSON progress and result lines
    -h, --help              Print help"
        ),
        "update-runtime" => println!(
            "\
USAGE:
    {BIN_NAME} update-runtime --target <path> [OPTIONS]

REQUIRED:
    --target <path>         Destination SD card mount path or output directory

OPTIONS:
    --mode <mode>           Output mode: sd_auto | folder | decrypt [default: sd_auto]
    --otp <otp.bin|hex>     Wii U otp.bin file path or 32-hex Common Key (required for sd_auto/folder)
    --wup-folder <name>     Output folder name [default: {DEFAULT_WUP_FOLDER}, or {DEFAULT_DECRYPT_FOLDER} for decrypt]
    --local-kit <dir>       Use a local clean-room kit directory instead of downloading
    --jobs <N>              Parallel worker count
    --kit-manifest <file>   Override kit manifest filename
    --json                  Emit NDJSON progress and result lines
    -h, --help              Print help"
        ),
        "cache-status" => println!(
            "\
USAGE:
    {BIN_NAME} cache-status [--json]

OPTIONS:
    --json                  Output cache status as JSON
    -h, --help              Print help"
        ),
        "clear-cache" => println!(
            "\
USAGE:
    {BIN_NAME} clear-cache [--all] [--json]

OPTIONS:
    --all                   Also delete downloaded clean-room kit and runtime packs
    --json                  Output result as JSON
    -h, --help              Print help"
        ),
        "drives" => println!(
            "\
USAGE:
    {BIN_NAME} drives [--json]

OPTIONS:
    --json                  Output detected drives as JSON
    -h, --help              Print help"
        ),
        "eject" => println!(
            "\
USAGE:
    {BIN_NAME} eject <mount_path> [--json]

ARGS:
    <mount_path>            Mount point of the SD/USB drive to safely eject

OPTIONS:
    --json                  Output result as JSON
    -h, --help              Print help"
        ),
        other => return Err(format!("Unknown command '{other}'. Run `{BIN_NAME} --help`.")),
    }
    Ok(())
}

fn split_flag_opt(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((k, v)) => (k, Some(v)),
        None => (arg, None),
    }
}

fn take_value<'a>(
    flag: &str,
    inline: Option<&'a str>,
    args: &'a [String],
    idx: &mut usize,
) -> Result<String, String> {
    if let Some(val) = inline {
        if val.is_empty() {
            return Err(format!("Option '{flag}' requires a non-empty value."));
        }
        return Ok(val.to_string());
    }
    *idx += 1;
    match args.get(*idx) {
        Some(val) if !val.is_empty() => Ok(val.clone()),
        _ => Err(format!("Option '{flag}' requires a value.")),
    }
}

fn validate_mode(mode: &str) -> Result<String, String> {
    let lower = mode.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "sd_auto" | "folder" | "decrypt") {
        Ok(lower)
    } else {
        Err(format!(
            "Invalid --mode '{mode}'. Expected one of: sd_auto, folder, decrypt."
        ))
    }
}

fn parse_jobs(raw: &str) -> Result<usize, String> {
    let n = raw
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("Invalid --jobs value '{raw}': expected a positive integer."))?;
    if n == 0 {
        return Err("Invalid --jobs value '0': must be at least 1.".to_string());
    }
    Ok(n)
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Ok(Command::Help { topic: None });
    }

    let sub = args[0].as_str();
    let rest = &args[1..];

    match sub {
        "-h" | "--help" => Ok(Command::Help { topic: None }),
        "-V" | "--version" | "version" => Ok(Command::Version),
        "help" => Ok(Command::Help {
            topic: rest.first().cloned(),
        }),
        "inspect" => parse_inspect(rest),
        "build" => parse_build(rest, false),
        "update-runtime" => parse_build(rest, true),
        "cache-status" => parse_cache_status(rest),
        "clear-cache" => parse_clear_cache(rest),
        "drives" => parse_drives(rest),
        "eject" => parse_eject(rest),
        other => Err(format!(
            "Unknown command '{other}'. Run `{BIN_NAME} --help` to see available commands."
        )),
    }
}

fn parse_inspect(args: &[String]) -> Result<Command, String> {
    let mut source: Option<String> = None;
    let mut prod_keys: Option<String> = None;
    let mut json = false;
    let mut idx = 0;

    while idx < args.len() {
        let raw = &args[idx];
        let (flag, inline) = split_flag_opt(raw);
        match flag {
            "-h" | "--help" => {
                return Ok(Command::Help {
                    topic: Some("inspect".to_string()),
                });
            }
            "--json" => json = true,
            "--prod-keys" => {
                prod_keys = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--source" => {
                source = Some(take_value(flag, inline, args, &mut idx)?);
            }
            _ if raw.starts_with('-') => {
                return Err(format!(
                    "Unknown option '{raw}' for `inspect`. Run `{BIN_NAME} inspect --help`."
                ));
            }
            _ => {
                if source.is_some() {
                    return Err(format!("Unexpected extra argument '{raw}' for `inspect`."));
                }
                source = Some(raw.clone());
            }
        }
        idx += 1;
    }

    let source = source
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing <source> path. Usage: {BIN_NAME} inspect <source> [--prod-keys <path>] [--json]"))?;

    Ok(Command::Inspect {
        source,
        prod_keys,
        json,
    })
}

fn parse_build(args: &[String], is_update_runtime_cmd: bool) -> Result<Command, String> {
    let cmd_name = if is_update_runtime_cmd {
        "update-runtime"
    } else {
        "build"
    };

    let mut source: Option<String> = None;
    let mut target: Option<String> = None;
    let mut mode = "sd_auto".to_string();
    let mut prod_keys: Option<String> = None;
    let mut otp: Option<String> = None;
    let mut wup_folder: Option<String> = None;
    let mut runtime_only = is_update_runtime_cmd;
    let mut local_kit: Option<String> = None;
    let mut jobs: Option<usize> = None;
    let mut kit_manifest: Option<String> = None;
    let mut json = false;
    let mut idx = 0;

    while idx < args.len() {
        let raw = &args[idx];
        let (flag, inline) = split_flag_opt(raw);
        match flag {
            "-h" | "--help" => {
                return Ok(Command::Help {
                    topic: Some(cmd_name.to_string()),
                });
            }
            "--json" => json = true,
            "--runtime-only" if !is_update_runtime_cmd => {
                if inline.is_some() {
                    return Err("Option '--runtime-only' does not accept a value.".to_string());
                }
                runtime_only = true;
            }
            "--source" if !is_update_runtime_cmd => {
                source = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--target" => {
                target = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--mode" => {
                let val = take_value(flag, inline, args, &mut idx)?;
                mode = validate_mode(&val)?;
            }
            "--prod-keys" if !is_update_runtime_cmd => {
                prod_keys = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--otp" => {
                otp = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--wup-folder" => {
                wup_folder = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--local-kit" => {
                local_kit = Some(take_value(flag, inline, args, &mut idx)?);
            }
            "--jobs" => {
                let val = take_value(flag, inline, args, &mut idx)?;
                jobs = Some(parse_jobs(&val)?);
            }
            "--kit-manifest" => {
                kit_manifest = Some(take_value(flag, inline, args, &mut idx)?);
            }
            _ => {
                return Err(format!(
                    "Unknown argument '{raw}' for `{cmd_name}`. Run `{BIN_NAME} {cmd_name} --help`."
                ));
            }
        }
        idx += 1;
    }

    let target = target
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing required option --target <path> for `{cmd_name}`."))?;

    if is_update_runtime_cmd {
        Ok(Command::UpdateRuntime {
            target,
            mode,
            otp,
            wup_folder,
            local_kit,
            jobs,
            kit_manifest,
            json,
        })
    } else {
        let source = if runtime_only {
            source.unwrap_or_default()
        } else {
            source
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    "Missing required option --source <path> for `build` (or pass --runtime-only)."
                        .to_string()
                })?
        };
        Ok(Command::Build {
            source,
            target,
            mode,
            prod_keys,
            otp,
            wup_folder,
            runtime_only,
            local_kit,
            jobs,
            kit_manifest,
            json,
        })
    }
}

fn parse_cache_status(args: &[String]) -> Result<Command, String> {
    let mut json = false;
    for raw in args {
        match raw.as_str() {
            "-h" | "--help" => {
                return Ok(Command::Help {
                    topic: Some("cache-status".to_string()),
                });
            }
            "--json" => json = true,
            other => {
                return Err(format!(
                    "Unknown argument '{other}' for `cache-status`. Run `{BIN_NAME} cache-status --help`."
                ));
            }
        }
    }
    Ok(Command::CacheStatus { json })
}

fn parse_clear_cache(args: &[String]) -> Result<Command, String> {
    let mut all = false;
    let mut json = false;
    for raw in args {
        match raw.as_str() {
            "-h" | "--help" => {
                return Ok(Command::Help {
                    topic: Some("clear-cache".to_string()),
                });
            }
            "--all" => all = true,
            "--json" => json = true,
            other => {
                return Err(format!(
                    "Unknown argument '{other}' for `clear-cache`. Run `{BIN_NAME} clear-cache --help`."
                ));
            }
        }
    }
    Ok(Command::ClearCache { all, json })
}

fn parse_drives(args: &[String]) -> Result<Command, String> {
    let mut json = false;
    for raw in args {
        match raw.as_str() {
            "-h" | "--help" => {
                return Ok(Command::Help {
                    topic: Some("drives".to_string()),
                });
            }
            "--json" => json = true,
            other => {
                return Err(format!(
                    "Unknown argument '{other}' for `drives`. Run `{BIN_NAME} drives --help`."
                ));
            }
        }
    }
    Ok(Command::Drives { json })
}

fn parse_eject(args: &[String]) -> Result<Command, String> {
    let mut mount_path: Option<String> = None;
    let mut json = false;
    for raw in args {
        match raw.as_str() {
            "-h" | "--help" => {
                return Ok(Command::Help {
                    topic: Some("eject".to_string()),
                });
            }
            "--json" => json = true,
            _ if raw.starts_with('-') => {
                return Err(format!(
                    "Unknown option '{raw}' for `eject`. Run `{BIN_NAME} eject --help`."
                ));
            }
            _ => {
                if mount_path.is_some() {
                    return Err(format!("Unexpected extra argument '{raw}' for `eject`."));
                }
                mount_path = Some(raw.clone());
            }
        }
    }

    let mount_path = mount_path
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing <mount_path>. Usage: {BIN_NAME} eject <mount_path>"))?;

    Ok(Command::Eject { mount_path, json })
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn format_elapsed(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let mins = total / 60;
    let secs = total % 60;
    format!("{mins:02}:{secs:02}")
}

fn render_bar(percent: f64, width: usize) -> String {
    let clamped = percent.clamp(0.0, 100.0);
    let filled = ((clamped / 100.0) * width as f64).round() as usize;
    let filled = filled.min(width);
    let mut bar = String::with_capacity(width);
    for _ in 0..filled {
        bar.push('#');
    }
    for _ in filled..width {
        bar.push('-');
    }
    bar
}

#[derive(Default)]
struct HumanProgressState {
    last_stage: String,
    last_detail: String,
    last_printed_pct: i32,
    line_open: bool,
    last_len: usize,
}

impl HumanProgressState {
    fn format_tty_line(p: &AcnhBuildProgress) -> (String, usize) {
        let speed_part = if p.speed_bytes_per_sec > 0 {
            format!(" ({}/s)", format_bytes(p.speed_bytes_per_sec))
        } else {
            String::new()
        };
        let elapsed = format_elapsed(p.elapsed_seconds);
        let bar = render_bar(p.percent, 24);
        let raw_line = format!(
            "[{bar}] {:5.1}% | {:<18} | {}{} [{}]",
            p.percent, p.stage, p.detail, speed_part, elapsed
        );
        let char_count = raw_line.chars().count();
        if char_count > 140 {
            let mut truncated: String = raw_line.chars().take(137).collect();
            truncated.push_str("...");
            (truncated, 140)
        } else {
            (raw_line, char_count)
        }
    }

    fn render(&mut self, p: &AcnhBuildProgress, is_tty: bool) {
        let speed_part = if p.speed_bytes_per_sec > 0 {
            format!(" ({}/s)", format_bytes(p.speed_bytes_per_sec))
        } else {
            String::new()
        };
        let elapsed = format_elapsed(p.elapsed_seconds);

        if is_tty {
            let stage_changed = !self.last_stage.is_empty() && self.last_stage != p.stage;
            if stage_changed && self.line_open {
                println!();
                self.line_open = false;
                self.last_len = 0;
            }
            let (line, char_len) = Self::format_tty_line(p);
            let pad = self.last_len.saturating_sub(char_len);
            print!("\r{line}{}", " ".repeat(pad));
            let _ = io::stdout().flush();
            self.last_len = char_len;
            self.line_open = true;
            self.last_stage = p.stage.clone();
            self.last_detail = p.detail.clone();
        } else {
            let pct_int = p.percent.floor() as i32;
            let should_print = self.last_stage != p.stage
                || self.last_detail != p.detail
                || (pct_int - self.last_printed_pct).abs() >= 1
                || matches!(p.stage.as_str(), "done" | "error" | "cancelled");
            if should_print {
                println!(
                    "[{:5.1}%] [{}] {:<18} {}{}",
                    p.percent, elapsed, p.stage, p.detail, speed_part
                );
                let _ = io::stdout().flush();
                self.last_stage = p.stage.clone();
                self.last_detail = p.detail.clone();
                self.last_printed_pct = pct_int;
            }
        }
    }

    fn finish_line(&mut self) {
        if self.line_open {
            println!();
            self.line_open = false;
            self.last_len = 0;
        }
    }
}

fn emit_ndjson<T: Serialize>(value: &T) {
    if let Ok(line) = serde_json::to_string(value) {
        println!("{line}");
        let _ = io::stdout().flush();
    }
}

fn format_json_error(message: &str) -> String {
    serde_json::json!({ "error": message }).to_string()
}

fn emit_json_error(message: &str) {
    println!("{}", format_json_error(message));
    let _ = io::stdout().flush();
}

fn print_inspection_human(insp: &SwitchSourceInspection) {
    println!("Source:           {}", insp.source_path);
    println!("Detected format:  {}", insp.detected_format);
    println!(
        "Valid ACNH v1.0.0: {}",
        if insp.is_valid_v100 {
            "YES"
        } else if insp.verification_deferred {
            "DEFERRED (verified on extract)"
        } else {
            "NO"
        }
    );
    if insp.verification_deferred {
        println!("Deferred verify:  yes (full SHA-256 verification will run during extraction)");
    }
    println!(
        "Needs prod.keys:  {}",
        if insp.needs_prod_keys { "yes" } else { "no" }
    );
    if let Some(ref kp) = insp.detected_prod_keys_path {
        println!("prod.keys path:   {kp}");
    }
    println!(
        "Control icon:     {}",
        if insp.has_control_icon { "found" } else { "not found" }
    );
    if let Some(ref sha) = insp.main_sha256 {
        println!("main SHA-256:     {sha}");
    }
    if let Some(ref sha) = insp.sdk_sha256 {
        println!("sdk SHA-256:      {sha}");
    }
    if insp.estimated_romfs_bytes > 0 {
        println!(
            "Estimated RomFS:  {}",
            format_bytes(insp.estimated_romfs_bytes)
        );
    }
    println!("Status:           {}", insp.message);
}

fn print_cache_status_human(status: &AcnhCacheStatus) {
    println!("Workspace dir:           {}", status.workspace_dir);
    println!(
        "Clean-room kit:          {}",
        if status.has_kit {
            status
                .kit_version
                .as_deref()
                .map(|v| format!("installed (v{v})"))
                .unwrap_or_else(|| "installed".to_string())
        } else {
            "not downloaded".to_string()
        }
    );
    println!(
        "Wii U Runtime:           {}",
        status
            .runtime_version
            .as_deref()
            .map(|v| format!("v{v}"))
            .unwrap_or_else(|| "not downloaded".to_string())
    );
    println!(
        "Cached game build:       {}",
        if status.has_cached_game_build {
            "ready"
        } else {
            "not built yet"
        }
    );
    println!("  Cached RPLs:           {}/11", status.cached_rpls_count);
    println!(
        "  Cached shaders pak:    {}",
        if status.has_cached_shaders { "yes" } else { "no" }
    );
    println!(
        "  Cached RomFS pak:      {}",
        if status.has_cached_romfs { "yes" } else { "no" }
    );
    println!(
        "Fast 10s runtime update: {}",
        if status.can_fast_update_runtime {
            "available"
        } else {
            "unavailable (run full build first)"
        }
    );
    println!(
        "Workspace disk usage:    {}",
        format_bytes(status.workspace_bytes)
    );
}

fn print_drives_human(list: &[DriveInfo]) {
    if list.is_empty() {
        println!("No removable SD/USB drives detected.");
        return;
    }
    for d in list {
        let wiiu_tag = if d.has_wiiu_apps || d.has_install_dir {
            " [Wii U SD]"
        } else if d.is_likely_wiiu_sd {
            " [SD/FAT]"
        } else {
            ""
        };
        println!(
            "{}  ({}){}\n    FS: {} | Free: {} / {}",
            d.mount_path,
            d.name,
            wiiu_tag,
            if d.fs_type.is_empty() {
                "unknown"
            } else {
                &d.fs_type
            },
            format_bytes(d.free_bytes),
            format_bytes(d.total_bytes),
        );
    }
}

fn print_build_result_human(res: &AcnhBuildResult) {
    println!("\nBuild complete!");
    println!("  Destination:     {}", res.destination_path);
    println!("  Mode:            {}", res.target_mode);
    println!("  Runtime version: {}", res.runtime_version);
    println!(
        "  Build type:      {}",
        if res.was_runtime_only_update {
            "fast runtime-only update"
        } else {
            "full clean-room build"
        }
    );
    println!("  Files written:   {}", res.files_written);
    println!("  Bytes written:   {}", format_bytes(res.bytes_written));
    println!("  Elapsed:         {}", format_elapsed(res.elapsed_seconds));
    if let Some(ref tmd) = res.tmd_sha256 {
        println!("  title.tmd SHA256: {tmd}");
    }
}

fn discover_target_local_otp(target: &str) -> Option<String> {
    let target_dir = PathBuf::from(target.trim());
    if target_dir.as_os_str().is_empty() {
        return None;
    }
    for dir in [target_dir.clone(), target_dir.join("wiiu")] {
        for name in ["otp.bin", "OTP.BIN"] {
            let cand = dir.join(name);
            let cand_str = cand.to_string_lossy().into_owned();
            if cand.is_file() && acnh_builder::load_common_key(&cand_str).is_ok() {
                return Some(cand_str);
            }
        }
    }
    None
}

async fn resolve_auto_otp(target: &str) -> Option<String> {
    let target_owned = target.to_string();
    tokio::task::spawn_blocking(move || {
        if let Some(local) = discover_target_local_otp(&target_owned) {
            return Some(local);
        }
        acnh_builder::discover_otp_candidates().into_iter().next()
    })
    .await
    .ok()
    .flatten()
}

async fn run_build_command(req: AcnhBuildRequest, json: bool) -> ExitCode {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_ctrlc = Arc::clone(&cancel_flag);
    let ctrlc_handle = tokio::spawn(async move {
        let mut presses: u32 = 0;
        while tokio::signal::ctrl_c().await.is_ok() {
            presses += 1;
            if presses == 1 {
                cancel_ctrlc.store(true, Ordering::SeqCst);
                if !json {
                    eprintln!(
                        "\nCtrl-C received — cancelling build and cleaning up (press Ctrl-C again to force exit)..."
                    );
                }
            } else {
                cancel_ctrlc.store(true, Ordering::SeqCst);
                if !json {
                    eprintln!("\nSecond Ctrl-C received — terminating child process tree and exiting.");
                }
                acnh_builder::runner::force_kill_active_child();
                acnh_builder::runner::release_workspace_lock_if_owned();
                std::process::exit(130);
            }
        }
    });

    let progress_state = Arc::new(Mutex::new(HumanProgressState::default()));
    let progress_state_cb = Arc::clone(&progress_state);
    let is_tty = io::stdout().is_terminal();

    let result = acnh_builder::run_acnh_build(req, Arc::clone(&cancel_flag), move |p| {
        if json {
            emit_ndjson(&NdjsonEvent::Progress(&p));
        } else if let Ok(mut st) = progress_state_cb.lock() {
            st.render(&p, is_tty);
        }
    })
    .await;

    ctrlc_handle.abort();

    if !json {
        if let Ok(mut st) = progress_state.lock() {
            st.finish_line();
        }
    }

    match result {
        Ok(res) => {
            if json {
                emit_ndjson(&NdjsonEvent::Result(&res));
            } else {
                print_build_result_human(&res);
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            let err_lower = err.to_ascii_lowercase();
            let cancelled = cancel_flag.load(Ordering::SeqCst)
                || err_lower.contains("(cancelled)")
                || err_lower.contains("operation cancelled");
            if json {
                emit_ndjson(&NdjsonEvent::Error {
                    message: &err,
                    cancelled,
                });
            } else {
                eprintln!("Error: {err}");
            }
            if cancelled {
                ExitCode::from(130)
            } else {
                ExitCode::from(1)
            }
        }
    }
}

async fn run_cli(cmd: Command) -> ExitCode {
    match cmd {
        Command::Help { topic } => match topic {
            None => {
                print_main_help();
                ExitCode::SUCCESS
            }
            Some(t) => match print_subcommand_help(&t) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Error: {e}");
                    ExitCode::from(2)
                }
            },
        },
        Command::Version => {
            println!("{BIN_NAME} {VERSION}");
            ExitCode::SUCCESS
        }
        Command::Inspect {
            source,
            prod_keys,
            json,
        } => {
            let res = tokio::task::spawn_blocking(move || {
                let src = PathBuf::from(source.trim());
                let keys = prod_keys
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from);
                acnh_builder::inspect_switch_source(&src, keys.as_deref())
            })
            .await;

            match res {
                Ok(Ok(insp)) => {
                    if json {
                        match serde_json::to_string_pretty(&insp) {
                            Ok(s) => println!("{s}"),
                            Err(e) => {
                                emit_json_error(&format!("Error serializing JSON: {e}"));
                                return ExitCode::from(1);
                            }
                        }
                    } else {
                        print_inspection_human(&insp);
                    }
                    ExitCode::SUCCESS
                }
                Ok(Err(e)) => {
                    if json {
                        emit_json_error(&e);
                    } else {
                        eprintln!("Error: {e}");
                    }
                    ExitCode::from(1)
                }
                Err(e) => {
                    let msg = format!("Internal error: {e}");
                    if json {
                        emit_json_error(&msg);
                    } else {
                        eprintln!("{msg}");
                    }
                    ExitCode::from(1)
                }
            }
        }
        Command::Build {
            source,
            target,
            mode,
            prod_keys,
            mut otp,
            wup_folder,
            runtime_only,
            local_kit,
            jobs,
            kit_manifest,
            json,
        } => {
            if mode != "decrypt" && otp.is_none() {
                if let Some(found) = resolve_auto_otp(&target).await {
                    if !json {
                        eprintln!("Auto-detected Wii U otp.bin: {found}");
                    }
                    otp = Some(found);
                }
            }

            let req = AcnhBuildRequest {
                source_path: source,
                prod_keys_path: prod_keys,
                otp_or_common_key: otp,
                target_mode: mode,
                target_path: target,
                wup_folder_name: wup_folder,
                runtime_only_update: runtime_only,
                local_kit_dir: local_kit,
                jobs,
                kit_manifest_file: kit_manifest,
            };
            run_build_command(req, json).await
        }
        Command::UpdateRuntime {
            target,
            mode,
            mut otp,
            wup_folder,
            local_kit,
            jobs,
            kit_manifest,
            json,
        } => {
            if mode != "decrypt" && otp.is_none() {
                if let Some(found) = resolve_auto_otp(&target).await {
                    if !json {
                        eprintln!("Auto-detected Wii U otp.bin: {found}");
                    }
                    otp = Some(found);
                }
            }

            let req = AcnhBuildRequest {
                source_path: String::new(),
                prod_keys_path: None,
                otp_or_common_key: otp,
                target_mode: mode,
                target_path: target,
                wup_folder_name: wup_folder,
                runtime_only_update: true,
                local_kit_dir: local_kit,
                jobs,
                kit_manifest_file: kit_manifest,
            };
            run_build_command(req, json).await
        }
        Command::CacheStatus { json } => {
            match tokio::task::spawn_blocking(acnh_builder::inspect_cache_status).await {
                Ok(status) => {
                    if json {
                        match serde_json::to_string_pretty(&status) {
                            Ok(s) => println!("{s}"),
                            Err(e) => {
                                emit_json_error(&format!("Error serializing JSON: {e}"));
                                return ExitCode::from(1);
                            }
                        }
                    } else {
                        print_cache_status_human(&status);
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    let msg = format!("Internal error: {e}");
                    if json {
                        emit_json_error(&msg);
                    } else {
                        eprintln!("{msg}");
                    }
                    ExitCode::from(1)
                }
            }
        }
        Command::ClearCache { all, json } => {
            let keep_kit = !all;
            match tokio::task::spawn_blocking(move || acnh_builder::clear_build_cache(keep_kit))
                .await
            {
                Ok(Ok(())) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({ "cleared": true, "keepKit": keep_kit })
                        );
                    } else if all {
                        println!("Cleared ACNH build cache, downloaded kit, and runtime packs.");
                    } else {
                        println!(
                            "Cleared ACNH intermediate build cache (kept downloaded kit & runtime)."
                        );
                    }
                    ExitCode::SUCCESS
                }
                Ok(Err(e)) => {
                    if json {
                        emit_json_error(&e);
                    } else {
                        eprintln!("Error: {e}");
                    }
                    ExitCode::from(1)
                }
                Err(e) => {
                    let msg = format!("Internal error: {e}");
                    if json {
                        emit_json_error(&msg);
                    } else {
                        eprintln!("{msg}");
                    }
                    ExitCode::from(1)
                }
            }
        }
        Command::Drives { json } => {
            match tokio::task::spawn_blocking(drives::list_drives).await {
                Ok(list) => {
                    if json {
                        match serde_json::to_string_pretty(&list) {
                            Ok(s) => println!("{s}"),
                            Err(e) => {
                                emit_json_error(&format!("Error serializing JSON: {e}"));
                                return ExitCode::from(1);
                            }
                        }
                    } else {
                        print_drives_human(&list);
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    let msg = format!("Internal error: {e}");
                    if json {
                        emit_json_error(&msg);
                    } else {
                        eprintln!("{msg}");
                    }
                    ExitCode::from(1)
                }
            }
        }
        Command::Eject { mount_path, json } => match drives::eject_drive(mount_path).await {
            Ok(label) => {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({ "ejected": true, "label": label })
                    );
                } else {
                    println!("Safely ejected: {label}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                if json {
                    emit_json_error(&e);
                } else {
                    eprintln!("Error: {e}");
                }
                ExitCode::from(1)
            }
        },
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let wants_json = args.iter().any(|a| a == "--json");
    match parse_args(&args) {
        Ok(cmd) => run_cli(cmd).await,
        Err(msg) => {
            if wants_json {
                emit_json_error(&msg);
            } else {
                eprintln!("Error: {msg}");
            }
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_help_and_version() {
        assert_eq!(parse_args(&[]).unwrap(), Command::Help { topic: None });
        assert_eq!(
            parse_args(&vec_s(&["--help"])).unwrap(),
            Command::Help { topic: None }
        );
        assert_eq!(parse_args(&vec_s(&["--version"])).unwrap(), Command::Version);
        assert_eq!(parse_args(&vec_s(&["-V"])).unwrap(), Command::Version);
    }

    #[test]
    fn parses_inspect_args() {
        let cmd = parse_args(&vec_s(&[
            "inspect",
            "/tmp/acnh.xci",
            "--prod-keys",
            "/tmp/prod.keys",
            "--json",
        ]))
        .unwrap();
        assert_eq!(
            cmd,
            Command::Inspect {
                source: "/tmp/acnh.xci".into(),
                prod_keys: Some("/tmp/prod.keys".into()),
                json: true,
            }
        );
    }

    #[test]
    fn parses_build_and_update_runtime_args() {
        let build = parse_args(&vec_s(&[
            "build",
            "--source=/dump.nsp",
            "--target",
            "/Volumes/SD",
            "--mode",
            "folder",
            "--prod-keys",
            "/keys/prod.keys",
            "--otp",
            "/keys/otp.bin",
            "--wup-folder",
            "ACNH_Custom",
            "--local-kit",
            "/opt/kit",
            "--jobs",
            "8",
            "--json",
        ]))
        .unwrap();
        assert_eq!(
            build,
            Command::Build {
                source: "/dump.nsp".into(),
                target: "/Volumes/SD".into(),
                mode: "folder".into(),
                prod_keys: Some("/keys/prod.keys".into()),
                otp: Some("/keys/otp.bin".into()),
                wup_folder: Some("ACNH_Custom".into()),
                runtime_only: false,
                local_kit: Some("/opt/kit".into()),
                jobs: Some(8),
                kit_manifest: None,
                json: true,
            }
        );

        let build_rt = parse_args(&vec_s(&[
            "build",
            "--runtime-only",
            "--target",
            "/Volumes/SD",
            "--mode",
            "decrypt",
        ]))
        .unwrap();
        assert_eq!(
            build_rt,
            Command::Build {
                source: String::new(),
                target: "/Volumes/SD".into(),
                mode: "decrypt".into(),
                prod_keys: None,
                otp: None,
                wup_folder: None,
                runtime_only: true,
                local_kit: None,
                jobs: None,
                kit_manifest: None,
                json: false,
            }
        );

        let rt = parse_args(&vec_s(&[
            "update-runtime",
            "--target",
            "/Volumes/SD",
            "--mode=decrypt",
        ]))
        .unwrap();
        assert_eq!(
            rt,
            Command::UpdateRuntime {
                target: "/Volumes/SD".into(),
                mode: "decrypt".into(),
                otp: None,
                wup_folder: None,
                local_kit: None,
                jobs: None,
                kit_manifest: None,
                json: false,
            }
        );
    }

    #[test]
    fn parses_cache_drives_and_eject() {
        assert_eq!(
            parse_args(&vec_s(&["cache-status", "--json"])).unwrap(),
            Command::CacheStatus { json: true }
        );
        assert_eq!(
            parse_args(&vec_s(&["clear-cache"])).unwrap(),
            Command::ClearCache {
                all: false,
                json: false
            }
        );
        assert_eq!(
            parse_args(&vec_s(&["clear-cache", "--all"])).unwrap(),
            Command::ClearCache {
                all: true,
                json: false
            }
        );
        assert_eq!(
            parse_args(&vec_s(&["drives", "--json"])).unwrap(),
            Command::Drives { json: true }
        );
        assert_eq!(
            parse_args(&vec_s(&["eject", "/Volumes/WIIU"])).unwrap(),
            Command::Eject {
                mount_path: "/Volumes/WIIU".into(),
                json: false
            }
        );
    }

    #[test]
    fn rejects_invalid_mode_and_zero_jobs() {
        assert!(parse_args(&vec_s(&[
            "build",
            "--source",
            "/a",
            "--target",
            "/b",
            "--mode",
            "invalid",
        ]))
        .is_err());
        assert!(parse_args(&vec_s(&[
            "build",
            "--source",
            "/a",
            "--target",
            "/b",
            "--jobs",
            "0",
        ]))
        .is_err());
    }

    #[test]
    fn renders_long_russian_cyrillic_tty_progress_without_utf8_panic() {
        let mut st = HumanProgressState::default();
        // >140 bytes (and >140 chars) Russian Cyrillic progress line that previously
        // panicked on `line.truncate(137)` at a mid-codepoint byte boundary.
        let p_long = AcnhBuildProgress {
            stage: "compiling_shaders".to_string(),
            percent: 64.5,
            stage_current: 3,
            stage_total: 4,
            speed_bytes_per_sec: 12_582_912,
            detail: "Компиляция шейдеров Latte GX2 и проверка аппаратного аудита R600 для Animal Crossing: New Horizons на Nintendo Wii U (поток обработки архивов и текстур)".to_string(),
            elapsed_seconds: 125.0,
            destination_path: "/Volumes/WIIU/install/ACNH_WiiU_WUP_NoLog".to_string(),
        };
        assert!(p_long.detail.len() > 140);

        let (formatted, char_len) = HumanProgressState::format_tty_line(&p_long);
        assert_eq!(char_len, 140);
        assert_eq!(formatted.chars().count(), 140);
        assert!(formatted.ends_with("..."));

        st.render(&p_long, true);
        assert_eq!(st.last_len, 140);

        // Second shorter Russian line tests char-count padding calculation too
        let p_short = AcnhBuildProgress {
            detail: "Готово!".to_string(),
            ..p_long
        };
        st.render(&p_short, true);
        assert!(st.last_len < 140);
        st.finish_line();
    }

    #[test]
    fn formats_json_error_payload_cleanly() {
        let out = format_json_error("Source not found: /nope");
        let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["error"], "Source not found: /nope");
    }

    #[test]
    fn target_local_otp_checks_root_and_wiiu_subdir_and_filters_sentinels() {
        let tmp = tempfile::tempdir().unwrap();
        let wiiu_dir = tmp.path().join("wiiu");
        std::fs::create_dir_all(&wiiu_dir).unwrap();

        // All-zero sentinel otp.bin in target root must be ignored.
        std::fs::write(tmp.path().join("otp.bin"), vec![0u8; 1024]).unwrap();
        assert!(discover_target_local_otp(tmp.path().to_str().unwrap()).is_none());

        // Valid otp.bin in <target>/wiiu/otp.bin is found.
        let mut valid_otp = vec![0x55u8; 1024];
        valid_otp[0xE0..0xF0].copy_from_slice(&[
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF,
            0xFE, 0xDC, 0xBA, 0x98, 0x76, 0x54, 0x32, 0x10,
        ]);
        let wiiu_otp = wiiu_dir.join("otp.bin");
        std::fs::write(&wiiu_otp, &valid_otp).unwrap();
        assert_eq!(
            discover_target_local_otp(tmp.path().to_str().unwrap()),
            Some(wiiu_otp.to_string_lossy().into_owned())
        );

        // Valid otp.bin in <target>/otp.bin takes priority over <target>/wiiu/otp.bin.
        let root_otp = tmp.path().join("otp.bin");
        std::fs::write(&root_otp, &valid_otp).unwrap();
        assert_eq!(
            discover_target_local_otp(tmp.path().to_str().unwrap()),
            Some(root_otp.to_string_lossy().into_owned())
        );
    }
}
