//! Shared CLI & Drag-and-Drop runner for Parhelio BYOA standalone binaries.
//! Supports:
//!   - Dragging a game file/folder onto the executable (1 positional arg)
//!   - Interactive terminal prompt when double-clicked with no arguments
//!   - Full scriptable CLI flags (`--game`, `--input`, `--extra`, `--format`, `--output`, `--sd`, `--patch-pack`, `--common-key`, `--keys`, `--inspect-only`)

use parhelio_launcher_lib::byoa::{
    self, BuildRequest, InspectRequest, InspectionStatus, OutputFormat,
};
use parhelio_launcher_lib::drives;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub fn run_standalone_cli(locked_game_id: Option<&str>, app_title: &str) {
    if let Err(err) = run_inner(locked_game_id, app_title) {
        eprintln!("\n[ERROR] {err:#}");
        std::process::exit(1);
    }
}

fn prompt_line(prompt: &str) -> io::Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let trimmed = line.trim();
    // Strip surrounding quotes added when dragging paths onto macOS/Windows terminals
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| trimmed.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(trimmed);
    Ok(unquoted.to_string())
}

fn parse_format(s: &str) -> Option<OutputFormat> {
    match s.trim().to_ascii_lowercase().as_str() {
        "wuhb" | ".wuhb" | "aroma" => Some(OutputFormat::Wuhb),
        "wup" | "gx2" => Some(OutputFormat::Wup),
        "decrypted" | "decrypt" | "loadiine" | "cemu" => Some(OutputFormat::Decrypted),
        _ => None,
    }
}

fn print_usage(app_title: &str, locked_game_id: Option<&str>) {
    println!("{app_title} (Parhelio BYOA Pure-Rust Builder)");
    println!();
    println!("Usage:");
    println!("  <binary> <path-to-your-legal-game-copy> [options]");
    println!("  <binary> --list-games");
    println!();
    println!("Options:");
    if locked_game_id.is_none() {
        println!("  --game <id>             Force game id (minecraft-wiiu, buckshot-roulette, slime-rancher)");
    }
    println!("  --input <path>          Primary legal copy path (folder, .zip, .wua, .pck, .exe, .app, WUP)");
    println!("  --extra <path>          Secondary input (e.g. Minecraft Update v688, repeatable)");
    println!("  --format <fmt>          Output format: wuhb | wup | decrypted");
    println!("  --output <dir>          Destination folder (default: current directory or detected Wii U SD)");
    println!("  --sd                    Auto-install onto detected Wii U SD card");
    println!("  --patch-pack <path>     Local .ppack override (otherwise fetched & SHA-256 verified from Parhelio CDN)");
    println!("  --common-key <hex>      Optional user-supplied Wii U Common Key (32 hex chars, for WUP ticket/decrypt)");
    println!("  --keys <path>           Optional user-supplied Cemu keys.txt or console otp.bin");
    println!("  --inspect-only          Only inspect/verify input and print JSON result");
    println!("  -h, --help              Show this help");
}

fn run_inner(locked_game_id: Option<&str>, app_title: &str) -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let mut game_id: Option<String> = locked_game_id.map(ToString::to_string);
    let mut input_path: Option<String> = None;
    let mut extra_inputs: Vec<String> = Vec::new();
    let mut format: Option<OutputFormat> = None;
    let mut output_dir: Option<String> = None;
    let mut use_sd = false;
    let mut patch_pack_path: Option<String> = None;
    let mut common_key_hex: Option<String> = None;
    let mut keys_path: Option<String> = None;
    let mut inspect_only = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage(app_title, locked_game_id);
                return Ok(());
            }
            "--list-games" => {
                for g in byoa::list_games() {
                    println!(
                        "- {} ({}) [build_available={}] outputs={:?}",
                        g.id, g.title, g.build_available, g.supported_outputs
                    );
                }
                return Ok(());
            }
            "--game" => {
                i += 1;
                if locked_game_id.is_none() {
                    game_id = args.get(i).cloned();
                }
            }
            "--input" => {
                i += 1;
                input_path = args.get(i).cloned();
            }
            "--extra" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    extra_inputs.push(p.clone());
                }
            }
            "--format" => {
                i += 1;
                if let Some(f) = args.get(i).and_then(|s| parse_format(s)) {
                    format = Some(f);
                } else {
                    anyhow::bail!("Invalid --format (use wuhb, wup, or decrypted)");
                }
            }
            "--output" => {
                i += 1;
                output_dir = args.get(i).cloned();
            }
            "--sd" => {
                use_sd = true;
            }
            "--patch-pack" => {
                i += 1;
                patch_pack_path = args.get(i).cloned();
            }
            "--common-key" => {
                i += 1;
                common_key_hex = args.get(i).cloned();
            }
            "--keys" => {
                i += 1;
                keys_path = args.get(i).cloned();
            }
            "--inspect-only" => {
                inspect_only = true;
            }
            positional if !positional.starts_with('-') => {
                if input_path.is_none() {
                    input_path = Some(positional.to_string());
                } else {
                    extra_inputs.push(positional.to_string());
                }
            }
            other => anyhow::bail!("Unknown argument: {other} (run with --help)"),
        }
        i += 1;
    }

    println!("=== {app_title} ===");

    let input_path = match input_path {
        Some(p) => p,
        None => {
            let p = prompt_line("Drag & drop your legal game file/folder here and press Enter: ")?;
            if p.is_empty() {
                anyhow::bail!("No input path provided");
            }
            p
        }
    };

    let insp = byoa::inspect_input(&InspectRequest {
        input_path: input_path.clone(),
        extra_input_paths: extra_inputs.clone(),
        preferred_game_id: game_id.clone(),
        wiiu_common_key_hex: common_key_hex.clone(),
        keys_path: keys_path.clone(),
    })?;

    if inspect_only {
        println!("{}", serde_json::to_string_pretty(&insp)?);
        return Ok(());
    }

    println!(
        "Detected: {} ({:?}) -> status={:?}",
        insp.matched_game_title.as_deref().unwrap_or("Unknown"),
        insp.input_kind,
        insp.status
    );
    println!("Details:  {}", insp.message);
    if let Some(ref hint) = insp.fix_hint {
        println!("Hint:     {hint}");
    }
    for blocker in &insp.legal_blockers {
        println!("Blocker:  {blocker}");
    }

    if insp.status != InspectionStatus::Ready {
        anyhow::bail!("Input is not ready for automated build (status: {:?})", insp.status);
    }

    let resolved_game_id = game_id
        .or(insp.matched_game_id.clone())
        .ok_or_else(|| anyhow::anyhow!("Could not determine target game id"))?;

    let resolved_format = format
        .or_else(|| insp.supported_outputs.first().copied())
        .unwrap_or(OutputFormat::Wuhb);

    let (target_mode, target_path) = if use_sd {
        let detected = drives::list_drives();
        let sd = detected
            .iter()
            .find(|d| d.is_likely_wiiu_sd)
            .or_else(|| detected.first())
            .ok_or_else(|| anyhow::anyhow!("No removable Wii U SD card detected"))?;
        println!("Target SD: {} ({})", sd.name, sd.mount_path);
        ("sd_auto".to_string(), sd.mount_path.clone())
    } else if let Some(out) = output_dir {
        ("folder".to_string(), out)
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        ("folder".to_string(), cwd.to_string_lossy().to_string())
    };

    let cancel = Arc::new(AtomicBool::new(false));
    let res = byoa::build_and_install(
        &BuildRequest {
            game_id: resolved_game_id,
            input_path,
            extra_input_paths: extra_inputs,
            output_format: resolved_format,
            target_mode,
            target_path,
            patch_pack_path,
            wiiu_common_key_hex: common_key_hex,
            keys_path,
        },
        cancel,
        &|p| {
            eprint!(
                "\r[{:5.1}%] {:16} {} ({})          ",
                p.percent, p.phase, p.current_file, p.message
            );
            let _ = io::stderr().flush();
        },
    )?;

    eprintln!();
    println!(
        "DONE in {:.1}s -> {} ({} files, {} bytes)",
        res.elapsed_ms as f64 / 1000.0,
        res.destination_path,
        res.files_written,
        res.bytes_written
    );
    if let Some(sha) = res.verified_sha256 {
        println!("SHA-256: {sha}");
    }
    Ok(())
}

fn main() {
    run_standalone_cli(None, "Parhelio BYOA Builder");
}
