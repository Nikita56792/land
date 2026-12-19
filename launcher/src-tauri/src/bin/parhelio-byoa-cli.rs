//! Shared CLI & Drag-and-Drop runner for Parhelio BYOA standalone binaries.
//! Supports:
//!   - Dragging a game file/folder onto the executable (1 positional arg)
//!   - Interactive terminal prompt when double-clicked with no arguments
//!   - Optional `inspect` / `build` leading subcommand words
//!   - Full scriptable CLI flags (`--game`, `--input`, `--extra`, `--format`, `--output`, `--sd`,
//!     `--patch-pack`, `--common-key`, `--keys`, `--inspect-only`, `--list-games`, `--list-drives`,
//!     `-V`/`--version`, `-h`/`--help`, `--flag=value`, and `--` end-of-options)

use anyhow::Context;
use parhelio_launcher_lib::byoa::{
    self, BuildProgress, BuildRequest, InputInspection, InspectRequest, InspectionStatus,
    OutputFormat,
};
use parhelio_launcher_lib::drives::{self, DriveInfo};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_INTERACTIVE_RETRIES: usize = 4;

enum CliOutcome {
    Success,
    Cancelled(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subcommand {
    Inspect,
    Build,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedOptions {
    game_id: Option<String>,
    input_path: Option<String>,
    extra_inputs: Vec<String>,
    format: Option<OutputFormat>,
    output_dir: Option<String>,
    use_sd: bool,
    patch_pack_path: Option<String>,
    common_key_hex: Option<String>,
    keys_path: Option<String>,
    allow_zero_key: bool,
    inspect_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliAction {
    Help,
    Version,
    ListGames,
    ListDrives,
    Run(ParsedOptions),
}

pub fn run_standalone_cli(locked_game_id: Option<&str>, app_title: &str) {
    let bin_name = default_bin_name(locked_game_id);
    match run_inner(locked_game_id, bin_name, app_title) {
        Ok(CliOutcome::Success) => {}
        Ok(CliOutcome::Cancelled(msg)) => {
            eprintln!("\n[CANCELLED] {msg}");
            std::process::exit(130);
        }
        Err(err) => {
            eprintln!("\n[ERROR] {err:#}");
            std::process::exit(1);
        }
    }
}

fn default_bin_name(locked_game_id: Option<&str>) -> &'static str {
    match locked_game_id {
        Some("minecraft-wiiu") => "parhelio-minecraft-builder",
        Some("buckshot-roulette") => "parhelio-buckshot-builder",
        Some("slime-rancher") => "parhelio-slime-builder",
        _ => option_env!("CARGO_BIN_NAME").unwrap_or("parhelio-byoa-cli"),
    }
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

fn format_outputs_list(outputs: &[OutputFormat]) -> String {
    outputs
        .iter()
        .map(|f| f.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn unescape_unix_shell_escapes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            } else {
                out.push('\\');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn trim_trailing_unescaped_whitespace(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        let mut backslashes = 0usize;
        let mut j = end - 1;
        while j > 0 && bytes[j - 1] == b'\\' {
            backslashes += 1;
            j -= 1;
        }
        if backslashes % 2 == 1 {
            break;
        }
        end -= 1;
    }
    &s[..end]
}

fn unescape_dragged_path_with_unix(raw: &str, unix_backslash_unescape: bool) -> String {
    let no_eol = raw.trim_end_matches(['\r', '\n']);
    let leading_trimmed = no_eol.trim_start();
    if leading_trimmed.is_empty() {
        return String::new();
    }

    // Handle Windows PowerShell drag-and-drop prefix: `& 'C:\path\file'` or `& "C:\path\file"`
    let (from_powershell, candidate) = if let Some(rest) = leading_trimmed.strip_prefix('&') {
        let after_amp = rest.trim_start();
        if after_amp.starts_with('\'') || after_amp.starts_with('"') {
            (true, after_amp.trim_end())
        } else {
            (false, leading_trimmed)
        }
    } else {
        (false, leading_trimmed)
    };

    let trimmed_end = candidate.trim_end();

    if let Some(inner) = trimmed_end
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
    {
        return inner.to_string();
    }

    if let Some(inner) = trimmed_end
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        if from_powershell {
            return inner.replace("''", "'");
        }
        return inner.to_string();
    }

    if unix_backslash_unescape {
        let cleaned = trim_trailing_unescaped_whitespace(candidate);
        unescape_unix_shell_escapes(cleaned)
    } else {
        trimmed_end.to_string()
    }
}

fn unescape_dragged_path(raw: &str) -> String {
    unescape_dragged_path_with_unix(raw, cfg!(unix))
}

fn prompt_line_on(prompt: &str, to_stderr: bool) -> io::Result<String> {
    if to_stderr {
        eprint!("{prompt}");
        io::stderr().flush()?;
    } else {
        print!("{prompt}");
        io::stdout().flush()?;
    }
    let mut line = String::new();
    let n = io::stdin().read_line(&mut line)?;
    if n == 0 {
        return Ok(String::new());
    }
    Ok(unescape_dragged_path(&line))
}

fn parse_format(s: &str) -> Option<OutputFormat> {
    match s.trim().to_ascii_lowercase().as_str() {
        "wuhb" | ".wuhb" | "aroma" => Some(OutputFormat::Wuhb),
        "wup" | "gx2" => Some(OutputFormat::Wup),
        "decrypted" | "decrypt" | "loadiine" | "cemu" => Some(OutputFormat::Decrypted),
        _ => None,
    }
}

fn split_flag_opt(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((k, v)) => (k, Some(v)),
        None => (arg, None),
    }
}

fn is_known_option(arg: &str) -> bool {
    if arg == "--" {
        return true;
    }
    let (flag, _) = split_flag_opt(arg);
    matches!(
        flag,
        "-h" | "--help"
            | "-V"
            | "--version"
            | "--list-games"
            | "--list-drives"
            | "--game"
            | "--input"
            | "--extra"
            | "--format"
            | "--output"
            | "--sd"
            | "--patch-pack"
            | "--common-key"
            | "--keys"
            | "--allow-zero-key"
            | "--inspect-only"
    )
}

fn reject_inline(flag: &str, inline: Option<&str>) -> anyhow::Result<()> {
    if inline.is_some() {
        anyhow::bail!("Option '{flag}' does not take a value");
    }
    Ok(())
}

fn take_value(
    flag: &str,
    inline: Option<&str>,
    args: &[String],
    idx: &mut usize,
) -> anyhow::Result<String> {
    if let Some(val) = inline {
        if val.trim().is_empty() {
            anyhow::bail!("Option '{flag}' requires a non-empty value");
        }
        return Ok(val.to_string());
    }
    let next_idx = *idx + 1;
    let Some(val) = args.get(next_idx) else {
        anyhow::bail!("Option '{flag}' requires a value");
    };
    if val.trim().is_empty() {
        anyhow::bail!("Option '{flag}' requires a non-empty value");
    }
    if is_known_option(val) {
        anyhow::bail!(
            "Option '{flag}' requires a value (got option '{val}'; pass '{flag}={val}' if that is literally the value)"
        );
    }
    *idx = next_idx;
    Ok(val.clone())
}

fn resolve_canonical_game_id(raw: &str) -> anyhow::Result<String> {
    if let Some(builder) = byoa::find_builder(raw.trim()) {
        return Ok(builder.info().id);
    }
    let supported = byoa::list_games()
        .into_iter()
        .map(|g| g.id)
        .collect::<Vec<_>>()
        .join(", ");
    anyhow::bail!("Unknown game id '{raw}'. Supported games: {supported}");
}

fn push_positional(
    raw: &str,
    input_path: &mut Option<String>,
    extra_inputs: &mut Vec<String>,
) -> anyhow::Result<()> {
    if raw.trim().is_empty() {
        anyhow::bail!("Positional path argument must not be empty");
    }
    if input_path.is_none() {
        *input_path = Some(raw.to_string());
    } else {
        extra_inputs.push(raw.to_string());
    }
    Ok(())
}

fn parse_args(
    args: &[String],
    locked_game_id: Option<&str>,
    bin_name: &str,
) -> anyhow::Result<CliAction> {
    let mut game_id: Option<String> = locked_game_id.map(ToString::to_string);
    let mut input_path: Option<String> = None;
    let mut explicit_input_set = false;
    let mut extra_inputs: Vec<String> = Vec::new();
    let mut format: Option<OutputFormat> = None;
    let mut output_dir: Option<String> = None;
    let mut use_sd = false;
    let mut patch_pack_path: Option<String> = None;
    let mut common_key_hex: Option<String> = None;
    let mut keys_path: Option<String> = None;
    let mut allow_zero_key = false;
    let mut inspect_only = false;
    let mut subcommand: Option<Subcommand> = None;

    let mut i = 0;
    if let Some(first) = args.first().map(String::as_str) {
        match first {
            "inspect" => {
                subcommand = Some(Subcommand::Inspect);
                inspect_only = true;
                i = 1;
            }
            "build" => {
                subcommand = Some(Subcommand::Build);
                i = 1;
            }
            _ => {}
        }
    }

    let mut end_of_options = false;
    while i < args.len() {
        let raw = &args[i];
        if end_of_options {
            push_positional(raw, &mut input_path, &mut extra_inputs)?;
            i += 1;
            continue;
        }
        if raw == "--" {
            end_of_options = true;
            i += 1;
            continue;
        }
        if !raw.starts_with('-') {
            push_positional(raw, &mut input_path, &mut extra_inputs)?;
            i += 1;
            continue;
        }

        let (flag, inline) = split_flag_opt(raw);
        match flag {
            "-h" | "--help" => {
                reject_inline(flag, inline)?;
                return Ok(CliAction::Help);
            }
            "-V" | "--version" => {
                reject_inline(flag, inline)?;
                return Ok(CliAction::Version);
            }
            "--list-games" => {
                reject_inline(flag, inline)?;
                return Ok(CliAction::ListGames);
            }
            "--list-drives" => {
                reject_inline(flag, inline)?;
                return Ok(CliAction::ListDrives);
            }
            "--game" => {
                let val = take_value(flag, inline, args, &mut i)?;
                if let Some(locked) = locked_game_id {
                    let locked_canonical =
                        resolve_canonical_game_id(locked).unwrap_or_else(|_| locked.to_string());
                    let matches_locked = resolve_canonical_game_id(&val)
                        .map(|c| c.eq_ignore_ascii_case(&locked_canonical))
                        .unwrap_or(false);
                    if !matches_locked {
                        anyhow::bail!(
                            "This binary ({bin_name}) is locked to '{locked_canonical}' and cannot be overridden with --game '{val}'"
                        );
                    }
                    game_id = Some(locked_canonical);
                } else {
                    game_id = Some(resolve_canonical_game_id(&val)?);
                }
            }
            "--input" => {
                let val = take_value(flag, inline, args, &mut i)?;
                if explicit_input_set {
                    anyhow::bail!(
                        "Duplicate --input specified (use --extra for secondary inputs)"
                    );
                }
                if let Some(prev) = input_path.replace(val) {
                    extra_inputs.insert(0, prev);
                }
                explicit_input_set = true;
            }
            "--extra" => {
                let val = take_value(flag, inline, args, &mut i)?;
                extra_inputs.push(val);
            }
            "--format" => {
                let val = take_value(flag, inline, args, &mut i)?;
                let parsed = parse_format(&val).ok_or_else(|| {
                    if let Some(expected) = locked_game_id
                        .or(game_id.as_deref())
                        .and_then(byoa::find_builder)
                        .map(|b| b.info().supported_outputs)
                        .filter(|outputs| !outputs.is_empty())
                    {
                        anyhow::anyhow!(
                            "Invalid --format '{val}' (expected: {})",
                            format_outputs_list(&expected)
                        )
                    } else {
                        anyhow::anyhow!(
                            "Invalid --format '{val}' (expected: wuhb, wup, or decrypted)"
                        )
                    }
                })?;
                format = Some(parsed);
            }
            "--output" => {
                let val = take_value(flag, inline, args, &mut i)?;
                output_dir = Some(val);
            }
            "--sd" => {
                reject_inline(flag, inline)?;
                use_sd = true;
            }
            "--patch-pack" => {
                let val = take_value(flag, inline, args, &mut i)?;
                patch_pack_path = Some(val);
            }
            "--common-key" => {
                let val = take_value(flag, inline, args, &mut i)?;
                common_key_hex = Some(val);
            }
            "--keys" => {
                let val = take_value(flag, inline, args, &mut i)?;
                keys_path = Some(val);
            }
            "--allow-zero-key" => {
                reject_inline(flag, inline)?;
                allow_zero_key = true;
            }
            "--inspect-only" => {
                reject_inline(flag, inline)?;
                if subcommand == Some(Subcommand::Build) {
                    anyhow::bail!("Cannot combine 'build' subcommand with --inspect-only");
                }
                inspect_only = true;
            }
            other => {
                anyhow::bail!("Unknown argument: {other} (run `{bin_name} --help` for usage)");
            }
        }
        i += 1;
    }

    if let (Some(gid), Some(fmt)) = (game_id.as_deref(), format) {
        if let Some(builder) = byoa::find_builder(gid) {
            let info = builder.info();
            if !info.supported_outputs.is_empty() && !info.supported_outputs.contains(&fmt) {
                anyhow::bail!(
                    "Output format '{}' is not supported by {} (supported: {})",
                    fmt.as_str(),
                    info.title,
                    format_outputs_list(&info.supported_outputs)
                );
            }
        }
    }

    Ok(CliAction::Run(ParsedOptions {
        game_id,
        input_path,
        extra_inputs,
        format,
        output_dir,
        use_sd,
        patch_pack_path,
        common_key_hex,
        keys_path,
        allow_zero_key,
        inspect_only,
    }))
}

fn format_usage(bin_name: &str, app_title: &str, locked_game_id: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!("{bin_name} {VERSION} — {app_title}\n\n"));
    out.push_str("Usage:\n");
    out.push_str(&format!(
        "  {bin_name} [inspect | build] <path-to-your-legal-game-copy> [options]\n"
    ));
    out.push_str(&format!("  {bin_name} --list-drives\n"));
    if locked_game_id.is_none() {
        out.push_str(&format!("  {bin_name} --list-games\n"));
    }
    out.push_str("\nOptions:\n");

    match locked_game_id {
        Some("minecraft-wiiu") => {
            out.push_str("  --input <path>          Minecraft: Wii U Edition copy (.wua, WUP folder, unpacked folder, or .zip)\n");
            out.push_str("  --extra <path>          Secondary input (e.g. Minecraft Update v688, repeatable)\n");
            out.push_str("  --format <fmt>          Output format: wuhb | wup | decrypted (default: wuhb)\n");
        }
        Some("buckshot-roulette") => {
            out.push_str("  --input <path>          Buckshot Roulette PC copy (folder, .pck, .exe, .x86_64, .app, .zip, or .7z)\n");
            out.push_str("  --format <fmt>          Output format: wuhb | wup | decrypted (default: wuhb)\n");
        }
        Some("slime-rancher") => {
            out.push_str("  --input <path>          Slime Rancher PC copy (folder, .zip, .7z, macOS .app, or PC/GOG .exe)\n");
            out.push_str("  --format <fmt>          Output format: wup | decrypted (default: wup)\n");
        }
        _ => {
            out.push_str("  --game <id>             Force game id (minecraft-wiiu, buckshot-roulette, slime-rancher)\n");
            out.push_str("  --input <path>          Primary legal copy path (folder, .zip, .7z, .wua, .pck, .exe, .app, WUP)\n");
            out.push_str("  --extra <path>          Secondary input (e.g. Minecraft Update v688, repeatable)\n");
            out.push_str("  --format <fmt>          Output format: wuhb | wup | decrypted\n");
        }
    }

    out.push_str("  --output <dir>          Destination folder (or SD mount root when combined with --sd)\n");
    out.push_str("  --sd                    Auto-install onto detected Wii U SD card (use with --output <mount> to pick a mount)\n");
    out.push_str("  --patch-pack <path>     Local archive/.ppack override (otherwise fetched & SHA-256 verified from Parhelio mirrors)\n");
    match locked_game_id {
        Some("slime-rancher") => {
            out.push_str("  --common-key <hex>      Optional Wii U Common Key (not required for Slime Rancher)\n");
            out.push_str("  --keys <path>           Optional keys.txt or console otp.bin (not required for Slime Rancher)\n");
        }
        Some("buckshot-roulette") => {
            out.push_str("  --common-key <hex>      Optional Wii U Common Key (not required for Buckshot Roulette)\n");
            out.push_str("  --keys <path>           Optional keys.txt or console otp.bin (not required for Buckshot Roulette)\n");
        }
        _ => {
            out.push_str("  --common-key <hex>      Optional user-supplied Wii U Common Key (32 hex chars, for WUP ticket/decrypt)\n");
            out.push_str("  --keys <path>           Optional user-supplied keys.txt or console otp.bin\n");
            out.push_str("  --allow-zero-key        Allow zero-key test WUP output when no Wii U Common Key is supplied (not installable on console)\n");
        }
    }
    out.push_str("  --inspect-only          Only inspect/verify input and print JSON result (same as 'inspect' subcommand)\n");
    if locked_game_id.is_none() {
        out.push_str("  --list-games            List supported BYOA games and exit\n");
    }
    out.push_str("  --list-drives           List detected removable Wii U SD/USB drives and exit\n");
    out.push_str("  -V, --version           Show version information\n");
    out.push_str("  -h, --help              Show this help\n");
    out.push_str("  --                      Treat all following arguments as positional file paths\n");
    match locked_game_id {
        Some("slime-rancher") => {
            out.push_str("\nNote: No Wii U Common Key is required for Slime Rancher.\n");
        }
        Some("buckshot-roulette") => {
            out.push_str("\nNote: No Wii U Common Key is required for Buckshot Roulette.\n");
        }
        _ => {}
    }
    out
}

fn write_stdout_clean(text: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

fn format_drives(list: &[DriveInfo]) -> String {
    if list.is_empty() {
        return "No removable SD/USB drives detected.\n".to_string();
    }
    let mut out = String::new();
    for d in list {
        let tag = if d.has_wiiu_apps || d.has_install_dir {
            " [Wii U SD]"
        } else if d.is_likely_wiiu_sd {
            " [SD/FAT]"
        } else {
            ""
        };
        let fs = if d.fs_type.is_empty() {
            "unknown"
        } else {
            d.fs_type.as_str()
        };
        out.push_str(&format!(
            "- {} ({}){} | FS: {} | Free: {} / {}\n",
            d.mount_path,
            d.name,
            tag,
            fs,
            format_bytes(d.free_bytes),
            format_bytes(d.total_bytes),
        ));
    }
    out
}

fn print_inspection_summary(insp: &InputInspection) {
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
    for warning in &insp.warnings {
        println!("Warning:  {warning}");
    }
    for blocker in &insp.legal_blockers {
        println!("Blocker:  {blocker}");
    }
}

fn validate_game_match(expected_game_id: &str, insp: &InputInspection) -> anyhow::Result<()> {
    if insp.matched_game_id.as_deref() == Some(expected_game_id) {
        return Ok(());
    }
    match insp.matched_game_id.as_deref() {
        Some(actual) => {
            let actual_title = insp.matched_game_title.as_deref().unwrap_or(actual);
            anyhow::bail!(
                "Game mismatch: expected '{}', but input matched '{}' ({})",
                expected_game_id,
                actual,
                actual_title
            );
        }
        None => {
            anyhow::bail!(
                "Game mismatch: input is not a valid '{}' copy ({})",
                expected_game_id,
                insp.message
            );
        }
    }
}

fn is_hex_common_key(s: &str) -> bool {
    let candidate = s
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    candidate.len() == 32 && candidate.bytes().all(|b| b.is_ascii_hexdigit())
}

fn looks_like_sd_subdir(path: &Path) -> bool {
    let comps: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    if comps.last().map(String::as_str) == Some("install") {
        return true;
    }
    if comps.len() >= 2
        && comps[comps.len() - 2] == "wiiu"
        && comps[comps.len() - 1] == "apps"
    {
        return true;
    }
    false
}

fn select_auto_sd_drive(detected: &[DriveInfo]) -> anyhow::Result<&DriveInfo> {
    if detected.is_empty() {
        anyhow::bail!(
            "No removable Wii U SD card detected. Insert your SD card, pass --sd --output <mount>, or use --output <dir>."
        );
    }
    if detected.len() == 1 {
        return Ok(&detected[0]);
    }

    let wiiu_marked: Vec<&DriveInfo> = detected
        .iter()
        .filter(|d| d.has_wiiu_apps || d.has_install_dir)
        .collect();
    if wiiu_marked.len() == 1 {
        return Ok(wiiu_marked[0]);
    }

    if wiiu_marked.is_empty() {
        let likely_sd: Vec<&DriveInfo> = detected.iter().filter(|d| d.is_likely_wiiu_sd).collect();
        if likely_sd.len() == 1 {
            return Ok(likely_sd[0]);
        }
    }

    let listing = detected
        .iter()
        .map(|d| format!("  - {} ({})", d.mount_path, d.name))
        .collect::<Vec<_>>()
        .join("\n");
    anyhow::bail!(
        "Multiple removable drives detected; cannot auto-select SD card unambiguously.\nRe-run with --sd --output <mount_path> (or run --list-drives):\n{listing}"
    );
}

fn resolve_target(
    use_sd: bool,
    output_dir: Option<&str>,
    detected_drives: &[DriveInfo],
) -> anyhow::Result<(String, String, Option<String>)> {
    match (use_sd, output_dir) {
        (true, Some(mount)) => {
            let mount_path = Path::new(mount);
            if mount_path.is_file() {
                anyhow::bail!(
                    "Conflicting --sd and --output '{}': path is a file, expected a mounted SD card root directory",
                    mount
                );
            }
            if !mount_path.exists() {
                anyhow::bail!(
                    "Cannot use --sd with --output '{}': mount directory does not exist (mount the SD card first, or omit --sd to create a local output folder)",
                    mount
                );
            }
            if looks_like_sd_subdir(mount_path) {
                anyhow::bail!(
                    "Conflicting --sd and --output '{}': pass the SD card root mount path (e.g. '/Volumes/WIIU'), not a '/wiiu/apps' or '/install' subdirectory",
                    mount
                );
            }
            Ok((
                "sd_auto".to_string(),
                mount.to_string(),
                Some(format!("Target SD: {mount} (sd_auto)")),
            ))
        }
        (true, None) => {
            let sd = select_auto_sd_drive(detected_drives)?;
            Ok((
                "sd_auto".to_string(),
                sd.mount_path.clone(),
                Some(format!("Target SD: {} ({})", sd.name, sd.mount_path)),
            ))
        }
        (false, Some(out)) => {
            let out_path = Path::new(out);
            if out_path.is_file() {
                anyhow::bail!(
                    "Output path '{}' is an existing file, expected a directory",
                    out
                );
            }
            if !out_path.exists() {
                std::fs::create_dir_all(out_path).with_context(|| {
                    format!("Failed to create output directory '{}'", out_path.display())
                })?;
            }
            Ok(("folder".to_string(), out.to_string(), None))
        }
        (false, None) => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            Ok((
                "folder".to_string(),
                cwd.to_string_lossy().to_string(),
                None,
            ))
        }
    }
}

struct ProgressRenderer {
    is_tty: bool,
    last_width: usize,
    line_open: bool,
    last_phase: String,
    last_message: String,
    last_file: String,
    last_printed_pct: i32,
}

impl ProgressRenderer {
    fn new(is_tty: bool) -> Self {
        Self {
            is_tty,
            last_width: 0,
            line_open: false,
            last_phase: String::new(),
            last_message: String::new(),
            last_file: String::new(),
            last_printed_pct: -1,
        }
    }

    fn format_line(p: &BuildProgress) -> String {
        let clean_file = p.current_file.replace(['\r', '\n'], " ");
        let clean_msg = p.message.replace(['\r', '\n'], " ");
        if clean_file.is_empty() {
            format!("[{:5.1}%] {:<16} {}", p.percent, p.phase, clean_msg)
        } else {
            format!(
                "[{:5.1}%] {:<16} {} ({})",
                p.percent, p.phase, clean_file, clean_msg
            )
        }
    }

    fn render_to<W: Write>(&mut self, p: &BuildProgress, writer: &mut W) {
        let line = Self::format_line(p);
        if self.is_tty {
            let width = line.chars().count();
            let pad = self.last_width.saturating_sub(width);
            let _ = write!(writer, "\r{line}{}", " ".repeat(pad));
            let _ = writer.flush();
            self.last_width = width;
            self.line_open = true;
        } else {
            let pct_int = p.percent.floor() as i32;
            let should_print = self.last_phase != p.phase
                || self.last_message != p.message
                || self.last_file != p.current_file
                || pct_int != self.last_printed_pct
                || matches!(p.phase.as_str(), "done" | "error" | "cancelled");
            if should_print {
                let _ = writeln!(writer, "{line}");
                let _ = writer.flush();
                self.last_phase = p.phase.clone();
                self.last_message = p.message.clone();
                self.last_file = p.current_file.clone();
                self.last_printed_pct = pct_int;
            }
        }
    }

    fn finish_to<W: Write>(&mut self, writer: &mut W) {
        if self.line_open {
            let _ = writeln!(writer);
            let _ = writer.flush();
            self.line_open = false;
            self.last_width = 0;
        }
    }
}

struct CtrlCGuard {
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Drop for CtrlCGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn install_ctrlc_handler(cancel: Arc<AtomicBool>) -> Option<CtrlCGuard> {
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();

    let handle = std::thread::Builder::new()
        .name("parhelio-byoa-ctrlc".to_string())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                let _ = ready_tx.send(false);
                return;
            };
            rt.block_on(async move {
                let cancel_bg = Arc::clone(&cancel);
                let task = tokio::spawn(async move {
                    let mut presses: u32 = 0;
                    while tokio::signal::ctrl_c().await.is_ok() {
                        presses += 1;
                        cancel_bg.store(true, Ordering::SeqCst);
                        if presses == 1 {
                            eprintln!(
                                "\nCtrl-C received — cancelling build and cleaning up (press Ctrl-C again to force exit)..."
                            );
                        } else {
                            eprintln!("\nSecond Ctrl-C received — exiting immediately.");
                            std::process::exit(130);
                        }
                    }
                });
                tokio::task::yield_now().await;
                let _ = ready_tx.send(true);
                let _ = shutdown_rx.await;
                task.abort();
            });
        })
        .ok()?;

    if ready_rx.recv().unwrap_or(false) {
        Some(CtrlCGuard {
            shutdown_tx: Some(shutdown_tx),
            handle: Some(handle),
        })
    } else {
        let _ = handle.join();
        None
    }
}

fn resolve_default_format(resolved_game_id: &str, insp_outputs: &[OutputFormat]) -> OutputFormat {
    insp_outputs
        .first()
        .copied()
        .or_else(|| {
            byoa::find_builder(resolved_game_id)
                .and_then(|b| b.info().supported_outputs.first().copied())
        })
        .unwrap_or(OutputFormat::Wuhb)
}

#[allow(clippy::too_many_arguments)]
fn resolve_wup_common_key_guard<F, P>(
    resolved_game_id: &str,
    game_title: &str,
    resolved_format: OutputFormat,
    common_key_hex: &mut Option<String>,
    keys_path: &mut Option<String>,
    allow_zero_key: bool,
    interactive: bool,
    discover_fn: F,
    mut prompt_fn: P,
) -> anyhow::Result<Option<String>>
where
    F: FnOnce() -> Option<PathBuf>,
    P: FnMut(usize) -> io::Result<String>,
{
    let needs_key = byoa::find_builder(resolved_game_id)
        .is_some_and(|b| b.requires_wiiu_common_key(resolved_format));
    if !needs_key {
        return Ok(None);
    }

    let mut has_key =
        byoa::resolve_has_wiiu_common_key(common_key_hex.as_deref(), keys_path.as_deref())?;
    let mut auto_detected_notice: Option<String> = None;

    if !has_key {
        if let Some(found) = discover_fn() {
            let found_str = found.to_string_lossy().into_owned();
            if byoa::resolve_has_wiiu_common_key(None, Some(&found_str)).unwrap_or(false) {
                *keys_path = Some(found_str.clone());
                has_key = true;
                auto_detected_notice = Some(format!("Auto-detected Wii U key: {found_str}"));
            }
        }
    }

    if !has_key && !allow_zero_key && interactive {
        eprintln!(
            "NeedsCommonKey: Building {game_title} as WUP requires your Wii U Common Key (keys.txt or console otp.bin) for WUP Installer GX2."
        );
        let mut attempts = 0usize;
        while !has_key && attempts < MAX_INTERACTIVE_RETRIES {
            attempts += 1;
            let answer = prompt_fn(attempts)?;
            if answer.is_empty() {
                break;
            }
            if Path::new(&answer).is_file() {
                match byoa::resolve_has_wiiu_common_key(None, Some(&answer)) {
                    Ok(true) => {
                        *keys_path = Some(answer);
                        has_key = true;
                    }
                    Ok(false) => {
                        eprintln!(
                            "File '{answer}' does not contain a Wii U Common Key (expected 1024-byte console otp.bin or keys.txt with Common Key)."
                        );
                    }
                    Err(err) => {
                        eprintln!("Failed to load supplied key: {err:#}");
                    }
                }
            } else if is_hex_common_key(&answer) {
                match byoa::resolve_has_wiiu_common_key(Some(&answer), None) {
                    Ok(true) => {
                        *common_key_hex = Some(answer);
                        has_key = true;
                    }
                    Ok(false) => {
                        eprintln!("Invalid Wii U Common Key: {answer}");
                    }
                    Err(err) => {
                        eprintln!("Failed to validate supplied key: {err:#}");
                    }
                }
            } else {
                eprintln!(
                    "Not an existing file or valid 32-hex Wii U Common Key: {answer}"
                );
            }
        }
    }

    if !has_key && !allow_zero_key {
        anyhow::bail!(
            "NeedsCommonKey: Building {game_title} as WUP requires your Wii U Common Key (console otp.bin or keys.txt) for WUP Installer GX2.\nPass --keys <otp.bin|keys.txt> or --common-key <32-hex>, use --format wuhb (no key needed), or pass --allow-zero-key for test output."
        );
    }

    Ok(auto_detected_notice)
}

fn run_inner(
    locked_game_id: Option<&str>,
    bin_name: &str,
    app_title: &str,
) -> anyhow::Result<CliOutcome> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let opts = match parse_args(&args, locked_game_id, bin_name)? {
        CliAction::Help => {
            write_stdout_clean(&format_usage(bin_name, app_title, locked_game_id))?;
            return Ok(CliOutcome::Success);
        }
        CliAction::Version => {
            write_stdout_clean(&format!("{bin_name} {VERSION}\n"))?;
            return Ok(CliOutcome::Success);
        }
        CliAction::ListGames => {
            let mut out = String::new();
            for g in byoa::list_games()
                .into_iter()
                .filter(|g| locked_game_id.is_none_or(|locked| g.id.eq_ignore_ascii_case(locked)))
            {
                out.push_str(&format!(
                    "- {} ({}) [build_available={}] outputs={:?}\n",
                    g.id, g.title, g.build_available, g.supported_outputs
                ));
            }
            write_stdout_clean(&out)?;
            return Ok(CliOutcome::Success);
        }
        CliAction::ListDrives => {
            write_stdout_clean(&format_drives(&drives::list_drives()))?;
            return Ok(CliOutcome::Success);
        }
        CliAction::Run(opts) => opts,
    };

    let ParsedOptions {
        game_id,
        input_path,
        mut extra_inputs,
        format,
        output_dir,
        use_sd,
        patch_pack_path,
        mut common_key_hex,
        mut keys_path,
        allow_zero_key,
        inspect_only,
    } = opts;

    if !inspect_only {
        println!("=== {app_title} ===");
    }

    let stdin_is_tty = io::stdin().is_terminal();
    let input_path = match input_path {
        Some(p) => p,
        None => {
            if !stdin_is_tty {
                anyhow::bail!("No input path provided (pass <path> or --input <path>)");
            }
            let p = prompt_line_on(
                "Drag & drop your legal game file/folder here and press Enter: ",
                inspect_only,
            )?;
            if p.is_empty() {
                anyhow::bail!("No input path provided");
            }
            p
        }
    };

    let mut insp = byoa::inspect_input(&InspectRequest {
        input_path: input_path.clone(),
        extra_input_paths: extra_inputs.clone(),
        preferred_game_id: game_id.clone(),
        strict_game_id: game_id.is_some(),
        wiiu_common_key_hex: common_key_hex.clone(),
        keys_path: keys_path.clone(),
        output_format: format,
    })?;

    if !inspect_only
        && insp.status == InspectionStatus::NeedsCommonKey
        && common_key_hex.is_none()
        && keys_path.is_none()
    {
        let priority_dirs: Vec<PathBuf> = output_dir.iter().map(PathBuf::from).collect();
        if let Some(found) = byoa::discover_wiiu_key_candidates(&priority_dirs).into_iter().next() {
            let found_str = found.to_string_lossy().into_owned();
            if let Ok(next) = byoa::inspect_input(&InspectRequest {
                input_path: input_path.clone(),
                extra_input_paths: extra_inputs.clone(),
                preferred_game_id: game_id.clone(),
                strict_game_id: game_id.is_some(),
                wiiu_common_key_hex: None,
                keys_path: Some(found_str.clone()),
                output_format: format,
            }) {
                if next.status != InspectionStatus::NeedsCommonKey {
                    eprintln!("Auto-detected Wii U key: {found_str}");
                    keys_path = Some(found_str);
                    insp = next;
                }
            }
        }
    }

    if let Some(expected) = game_id.as_deref() {
        validate_game_match(expected, &insp)?;
    }

    if inspect_only {
        let json = format!("{}\n", serde_json::to_string_pretty(&insp)?);
        write_stdout_clean(&json)?;
        return Ok(CliOutcome::Success);
    }

    print_inspection_summary(&insp);

    let mut attempts = 0usize;
    while matches!(
        insp.status,
        InspectionStatus::NeedsExtraInput | InspectionStatus::NeedsCommonKey
    ) && stdin_is_tty
        && attempts < MAX_INTERACTIVE_RETRIES
    {
        attempts += 1;
        match insp.status {
            InspectionStatus::NeedsExtraInput => {
                let prompt = format!(
                    "Enter secondary input path (attempt {attempts}/{MAX_INTERACTIVE_RETRIES}, or press Enter to cancel): "
                );
                let answer = prompt_line_on(&prompt, false)?;
                if answer.is_empty() {
                    break;
                }
                if !Path::new(&answer).exists() {
                    eprintln!("Path does not exist: {answer}");
                    continue;
                }
                let pushed = if !extra_inputs.iter().any(|p| p == &answer) {
                    extra_inputs.push(answer);
                    true
                } else {
                    false
                };

                match byoa::inspect_input(&InspectRequest {
                    input_path: input_path.clone(),
                    extra_input_paths: extra_inputs.clone(),
                    preferred_game_id: game_id.clone(),
                    strict_game_id: game_id.is_some(),
                    wiiu_common_key_hex: common_key_hex.clone(),
                    keys_path: keys_path.clone(),
                    output_format: format,
                }) {
                    Ok(next) => {
                        insp = next;
                        if let Some(expected) = game_id.as_deref() {
                            validate_game_match(expected, &insp)?;
                        }
                        print_inspection_summary(&insp);
                        continue;
                    }
                    Err(err) => {
                        if pushed {
                            extra_inputs.pop();
                        }
                        eprintln!("Failed to open secondary input: {err:#}");
                        if attempts >= MAX_INTERACTIVE_RETRIES {
                            return Err(err);
                        }
                        continue;
                    }
                }
            }
            InspectionStatus::NeedsCommonKey => {
                let prompt = format!(
                    "Enter path to keys.txt / console otp.bin, or 32-hex Wii U Common Key (attempt {attempts}/{MAX_INTERACTIVE_RETRIES}, or press Enter to cancel): "
                );
                let answer = prompt_line_on(&prompt, false)?;
                if answer.is_empty() {
                    break;
                }
                let prev_hex = common_key_hex.clone();
                let prev_keys = keys_path.clone();
                if Path::new(&answer).is_file() {
                    keys_path = Some(answer);
                } else if is_hex_common_key(&answer) {
                    common_key_hex = Some(answer);
                } else {
                    eprintln!(
                        "Not an existing file or valid 32-hex Wii U Common Key: {answer}"
                    );
                    continue;
                }

                match byoa::inspect_input(&InspectRequest {
                    input_path: input_path.clone(),
                    extra_input_paths: extra_inputs.clone(),
                    preferred_game_id: game_id.clone(),
                    strict_game_id: game_id.is_some(),
                    wiiu_common_key_hex: common_key_hex.clone(),
                    keys_path: keys_path.clone(),
                    output_format: format,
                }) {
                    Ok(next) => {
                        insp = next;
                        if let Some(expected) = game_id.as_deref() {
                            validate_game_match(expected, &insp)?;
                        }
                        print_inspection_summary(&insp);
                        continue;
                    }
                    Err(err) => {
                        common_key_hex = prev_hex;
                        keys_path = prev_keys;
                        eprintln!("Failed to load supplied key: {err:#}");
                        if attempts >= MAX_INTERACTIVE_RETRIES {
                            return Err(err);
                        }
                        continue;
                    }
                }
            }
            _ => break,
        }
    }

    if insp.status != InspectionStatus::Ready {
        anyhow::bail!(
            "Input is not ready for automated build (status: {:?})",
            insp.status
        );
    }

    let resolved_game_id = match (game_id.as_deref(), insp.matched_game_id.as_deref()) {
        (Some(expected), Some(actual)) if expected == actual => expected.to_string(),
        (Some(expected), _) => {
            validate_game_match(expected, &insp)?;
            expected.to_string()
        }
        (None, Some(actual)) => actual.to_string(),
        (None, None) => anyhow::bail!("Could not determine target game id"),
    };

    let resolved_format = match format {
        Some(f) => {
            if !insp.supported_outputs.is_empty() && !insp.supported_outputs.contains(&f) {
                anyhow::bail!(
                    "Output format '{}' is not supported by {} (supported: {})",
                    f.as_str(),
                    insp.matched_game_title
                        .as_deref()
                        .unwrap_or(&resolved_game_id),
                    format_outputs_list(&insp.supported_outputs)
                );
            }
            f
        }
        None => resolve_default_format(&resolved_game_id, &insp.supported_outputs),
    };

    let detected_drives = if use_sd && output_dir.is_none() {
        drives::list_drives()
    } else {
        Vec::new()
    };
    let (target_mode, target_path, target_banner) =
        resolve_target(use_sd, output_dir.as_deref(), &detected_drives)?;
    if let Some(banner) = target_banner {
        println!("{banner}");
    }

    let game_title = insp
        .matched_game_title
        .as_deref()
        .unwrap_or(&resolved_game_id);
    if let Some(notice) = resolve_wup_common_key_guard(
        &resolved_game_id,
        game_title,
        resolved_format,
        &mut common_key_hex,
        &mut keys_path,
        allow_zero_key,
        stdin_is_tty,
        || {
            byoa::discover_wiiu_key_candidates(&[PathBuf::from(&target_path)])
                .into_iter()
                .next()
        },
        |attempt| {
            let prompt = format!(
                "Enter path to keys.txt / console otp.bin, or 32-hex Wii U Common Key (attempt {attempt}/{MAX_INTERACTIVE_RETRIES}, or press Enter to cancel): "
            );
            prompt_line_on(&prompt, false)
        },
    )? {
        eprintln!("{notice}");
    }
    if allow_zero_key
        && byoa::find_builder(&resolved_game_id)
            .is_some_and(|b| b.requires_wiiu_common_key(resolved_format))
        && !byoa::resolve_has_wiiu_common_key(common_key_hex.as_deref(), keys_path.as_deref())
            .unwrap_or(false)
    {
        eprintln!(
            "Warning: --allow-zero-key enabled; generating a zero-key test WUP (not installable via WUP Installer GX2 on a real console)."
        );
    }

    let cancel = Arc::new(AtomicBool::new(false));
    let _ctrlc_guard = install_ctrlc_handler(Arc::clone(&cancel));
    let renderer = Arc::new(Mutex::new(ProgressRenderer::new(io::stderr().is_terminal())));
    let renderer_cb = Arc::clone(&renderer);

    let build_res = byoa::build_and_install(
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
            allow_zero_common_key: allow_zero_key,
        },
        Arc::clone(&cancel),
        &move |p| {
            if let Ok(mut r) = renderer_cb.lock() {
                let mut stderr = io::stderr();
                r.render_to(&p, &mut stderr);
            }
        },
    );

    if let Ok(mut r) = renderer.lock() {
        let mut stderr = io::stderr();
        r.finish_to(&mut stderr);
    }

    let res = match build_res {
        Ok(res) => res,
        Err(err) => {
            let msg = format!("{err:#}");
            let msg_lower = msg.to_ascii_lowercase();
            let was_cancelled = cancel.load(Ordering::SeqCst)
                || msg_lower.contains("(cancelled)")
                || msg_lower.contains("cancelled by user");
            if was_cancelled {
                return Ok(CliOutcome::Cancelled(msg));
            }
            return Err(err);
        }
    };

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
    for warning in &res.warnings {
        println!("Warning:  {warning}");
    }
    Ok(CliOutcome::Success)
}

fn main() {
    run_standalone_cli(None, "Parhelio BYOA Builder");
}

#[cfg(test)]
mod tests {
    use super::*;
    use parhelio_launcher_lib::byoa::inputs::InputKind;

    fn sv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn make_drive(mount: &str, name: &str, has_wiiu: bool, likely_sd: bool) -> DriveInfo {
        DriveInfo {
            id: mount.to_string(),
            name: name.to_string(),
            mount_path: mount.to_string(),
            fs_type: "FAT32".to_string(),
            total_bytes: 32 * 1024 * 1024 * 1024,
            free_bytes: 16 * 1024 * 1024 * 1024,
            is_removable: true,
            has_wiiu_apps: has_wiiu,
            has_install_dir: false,
            is_likely_wiiu_sd: likely_sd,
            has_existing_acnh_install: false,
            existing_acnh_bytes: 0,
        }
    }

    fn make_inspection(matched: Option<&str>, status: InspectionStatus) -> InputInspection {
        InputInspection {
            input_path: "/tmp/input".to_string(),
            input_kind: InputKind::Directory,
            matched_game_id: matched.map(ToString::to_string),
            matched_game_title: matched.map(ToString::to_string),
            detected_version: None,
            detected_region: None,
            status,
            compatible: status == InspectionStatus::Ready,
            build_available: status == InspectionStatus::Ready,
            verified_sha256: None,
            message: "test message".to_string(),
            fix_hint: None,
            warnings: vec![],
            legal_blockers: vec![],
            supported_outputs: vec![OutputFormat::Wuhb],
            estimated_output_bytes: None,
            needs_patch_pack: false,
            patch_pack_name: None,
            patch_pack_size_bytes: None,
            extra_details: serde_json::json!({}),
        }
    }

    #[test]
    fn parses_equals_syntax_and_subcommands_and_end_of_options() {
        let act = parse_args(
            &sv(&[
                "inspect",
                "--game=minecraft-wiiu",
                "--input=/tmp/Minecraft.wua",
                "--extra=/tmp/upd",
                "--keys=/tmp/otp.bin",
            ]),
            None,
            "parhelio-byoa-cli",
        )
        .unwrap();
        assert_eq!(
            act,
            CliAction::Run(ParsedOptions {
                game_id: Some("minecraft-wiiu".to_string()),
                input_path: Some("/tmp/Minecraft.wua".to_string()),
                extra_inputs: vec!["/tmp/upd".to_string()],
                format: None,
                output_dir: None,
                use_sd: false,
                patch_pack_path: None,
                common_key_hex: None,
                keys_path: Some("/tmp/otp.bin".to_string()),
                allow_zero_key: false,
                inspect_only: true,
            })
        );

        let act = parse_args(
            &sv(&[
                "build",
                "--format=wuhb",
                "--output=/tmp/out=dir",
                "--sd",
                "--",
                "--weird-file.wua",
                "-extra.zip",
            ]),
            Some("minecraft-wiiu"),
            "parhelio-minecraft-builder",
        )
        .unwrap();
        assert_eq!(
            act,
            CliAction::Run(ParsedOptions {
                game_id: Some("minecraft-wiiu".to_string()),
                input_path: Some("--weird-file.wua".to_string()),
                extra_inputs: vec!["-extra.zip".to_string()],
                format: Some(OutputFormat::Wuhb),
                output_dir: Some("/tmp/out=dir".to_string()),
                use_sd: true,
                patch_pack_path: None,
                common_key_hex: None,
                keys_path: None,
                allow_zero_key: false,
                inspect_only: false,
            })
        );

        // Positional file containing '=' must not be split as a flag
        let act = parse_args(&sv(&["my=game.zip"]), None, "parhelio-byoa-cli").unwrap();
        match act {
            CliAction::Run(o) => assert_eq!(o.input_path.as_deref(), Some("my=game.zip")),
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn rejects_missing_empty_and_conflicting_flags() {
        for bad in [
            sv(&["--output"]),
            sv(&["--output="]),
            sv(&["--output", ""]),
            sv(&["--output", "--sd"]),
            sv(&["--format="]),
            sv(&["--format=bogus"]),
            sv(&["--input"]),
            sv(&["--extra"]),
            sv(&["--sd=true"]),
            sv(&["--inspect-only=1"]),
            sv(&["build", "--inspect-only", "/tmp/x"]),
            sv(&["--input", "/a", "--input", "/b"]),
            sv(&["--game=unknown-game"]),
        ] {
            assert!(
                parse_args(&bad, None, "parhelio-byoa-cli").is_err(),
                "expected error for args: {bad:?}"
            );
        }
    }

    #[test]
    fn locked_binary_rejects_other_game_override() {
        let err = parse_args(
            &sv(&["--game", "buckshot-roulette", "/tmp/a"]),
            Some("minecraft-wiiu"),
            "parhelio-minecraft-builder",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("locked to 'minecraft-wiiu'"), "unexpected: {err}");

        // Matching canonical ID or slug on locked binary is allowed
        let ok = parse_args(
            &sv(&["--game=minecraft", "/tmp/a"]),
            Some("minecraft-wiiu"),
            "parhelio-minecraft-builder",
        )
        .unwrap();
        match ok {
            CliAction::Run(o) => assert_eq!(o.game_id.as_deref(), Some("minecraft-wiiu")),
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn strict_game_matching_rejects_cross_game_inputs() {
        let buckshot_insp = make_inspection(Some("buckshot-roulette"), InspectionStatus::Ready);
        let err = validate_game_match("minecraft-wiiu", &buckshot_insp)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Game mismatch"));
        assert!(err.contains("buckshot-roulette"));

        let none_insp = make_inspection(None, InspectionStatus::Unsupported);
        assert!(validate_game_match("minecraft-wiiu", &none_insp).is_err());

        let mc_insp = make_inspection(Some("minecraft-wiiu"), InspectionStatus::Ready);
        assert!(validate_game_match("minecraft-wiiu", &mc_insp).is_ok());
    }

    #[test]
    fn version_list_drives_and_help_actions() {
        assert_eq!(
            parse_args(&sv(&["-V"]), None, "parhelio-byoa-cli").unwrap(),
            CliAction::Version
        );
        assert_eq!(
            parse_args(&sv(&["--version"]), Some("minecraft-wiiu"), "parhelio-minecraft-builder")
                .unwrap(),
            CliAction::Version
        );
        assert_eq!(
            parse_args(&sv(&["--list-drives"]), None, "parhelio-byoa-cli").unwrap(),
            CliAction::ListDrives
        );

        for (bin, title, locked) in [
            ("parhelio-byoa-cli", "Parhelio BYOA Builder", None),
            (
                "parhelio-minecraft-builder",
                "Minecraft Builder",
                Some("minecraft-wiiu"),
            ),
            (
                "parhelio-buckshot-builder",
                "Buckshot Builder",
                Some("buckshot-roulette"),
            ),
            (
                "parhelio-slime-builder",
                "Slime Rancher Wii U — Parhelio BYOA Builder",
                Some("slime-rancher"),
            ),
        ] {
            let help = format_usage(bin, title, locked);
            assert!(
                !help.to_ascii_lowercase().contains("cemu"),
                "help for {bin} must not mention Cemu"
            );
            assert!(help.contains("keys.txt or console otp.bin"));
            assert!(help.contains(bin));
            assert!(help.contains("--list-drives"));
            assert!(help.contains("-V, --version"));
            if locked.is_some() {
                assert!(!help.contains("--game <id>"));
            } else {
                assert!(help.contains("--game <id>"));
            }
        }
    }

    #[test]
    fn slime_standalone_cli_help_bin_name_locking_and_fail_fast_format() {
        // default_bin_name mapping
        assert_eq!(
            default_bin_name(Some("minecraft-wiiu")),
            "parhelio-minecraft-builder"
        );
        assert_eq!(
            default_bin_name(Some("buckshot-roulette")),
            "parhelio-buckshot-builder"
        );
        assert_eq!(
            default_bin_name(Some("slime-rancher")),
            "parhelio-slime-builder"
        );

        // Standalone Slime Rancher help text
        let help = format_usage(
            "parhelio-slime-builder",
            "Slime Rancher Wii U — Parhelio BYOA Builder",
            Some("slime-rancher"),
        );
        assert!(help.contains("wup | decrypted (default: wup)"));
        assert!(help.contains(".7z"));
        assert!(help.contains("No Wii U Common Key is required for Slime Rancher"));
        assert!(
            !help.to_ascii_lowercase().contains("wuhb"),
            "Slime Rancher help must not mention wuhb:\n{help}"
        );
        assert!(
            !help.contains("--game"),
            "Slime Rancher help must not mention --game:\n{help}"
        );
        assert!(
            !help.to_ascii_lowercase().contains("cemu"),
            "Slime Rancher help must not mention cemu:\n{help}"
        );

        // Locked --game accepts slug `slime` and rejects `minecraft-wiiu`
        let ok_slug = parse_args(
            &sv(&["--game=slime", "/tmp/SlimeRancher"]),
            Some("slime-rancher"),
            "parhelio-slime-builder",
        )
        .unwrap();
        match ok_slug {
            CliAction::Run(o) => assert_eq!(o.game_id.as_deref(), Some("slime-rancher")),
            other => panic!("unexpected action: {other:?}"),
        }

        let err_wrong_game = parse_args(
            &sv(&["--game", "minecraft-wiiu", "/tmp/SlimeRancher"]),
            Some("slime-rancher"),
            "parhelio-slime-builder",
        )
        .unwrap_err()
        .to_string();
        assert!(
            err_wrong_game.contains("locked to 'slime-rancher'"),
            "unexpected error: {err_wrong_game}"
        );

        // Fail-fast --format validation: rejects wuhb & bogus immediately, accepts wup & decrypted
        let err_wuhb = parse_args(
            &sv(&["--format=wuhb", "/tmp/SlimeRancher"]),
            Some("slime-rancher"),
            "parhelio-slime-builder",
        )
        .unwrap_err()
        .to_string();
        assert!(err_wuhb.contains("wuhb"), "unexpected error: {err_wuhb}");
        assert!(
            err_wuhb.contains("wup, decrypted"),
            "unexpected error: {err_wuhb}"
        );

        // Also fails fast on unified CLI regardless of flag ordering
        let err_unified = parse_args(
            &sv(&["--format=wuhb", "--game=slime", "/tmp/SlimeRancher"]),
            None,
            "parhelio-byoa-cli",
        )
        .unwrap_err()
        .to_string();
        assert!(
            err_unified.contains("wup, decrypted"),
            "unexpected error: {err_unified}"
        );

        // Invalid format string on locked Slime binary lists exact supported_outputs
        let err_bogus = parse_args(
            &sv(&["--format=bogus", "/tmp/SlimeRancher"]),
            Some("slime-rancher"),
            "parhelio-slime-builder",
        )
        .unwrap_err()
        .to_string();
        assert!(
            err_bogus.contains("wup, decrypted"),
            "unexpected error: {err_bogus}"
        );
        assert!(
            !err_bogus.to_ascii_lowercase().contains("wuhb"),
            "bogus error for slime must not suggest wuhb: {err_bogus}"
        );

        // Accepts wup and decrypted
        let ok_wup = parse_args(
            &sv(&["--format=wup", "/tmp/SlimeRancher"]),
            Some("slime-rancher"),
            "parhelio-slime-builder",
        )
        .unwrap();
        match ok_wup {
            CliAction::Run(o) => assert_eq!(o.format, Some(OutputFormat::Wup)),
            other => panic!("unexpected action: {other:?}"),
        }

        let ok_dec = parse_args(
            &sv(&["--format=decrypted", "/tmp/SlimeRancher"]),
            Some("slime-rancher"),
            "parhelio-slime-builder",
        )
        .unwrap();
        match ok_dec {
            CliAction::Run(o) => assert_eq!(o.format, Some(OutputFormat::Decrypted)),
            other => panic!("unexpected action: {other:?}"),
        }

        // Default format fallback consults builder.info().supported_outputs before OutputFormat::Wuhb
        assert_eq!(
            resolve_default_format("slime-rancher", &[]),
            OutputFormat::Wup
        );
        assert_eq!(
            resolve_default_format("buckshot-roulette", &[]),
            OutputFormat::Wuhb
        );
        assert_eq!(
            resolve_default_format("minecraft-wiiu", &[]),
            OutputFormat::Wuhb
        );

        // Standalone Buckshot Roulette help text: keyless WUP/Decrypted + WUHB, supports .7z
        let br_help = format_usage(
            "parhelio-buckshot-builder",
            "Buckshot Roulette Wii U — Parhelio BYOA Builder",
            Some("buckshot-roulette"),
        );
        assert!(br_help.contains("wuhb | wup | decrypted (default: wuhb)"));
        assert!(br_help.contains(".7z"));
        assert!(br_help.contains("not required for Buckshot Roulette"));
        assert!(br_help.contains("No Wii U Common Key is required for Buckshot Roulette"));
        assert!(!br_help.contains("--game"));
        assert!(!br_help.to_ascii_lowercase().contains("cemu"));

        // Accepts wuhb, wup, and decrypted without common key
        for (flag, expected) in [
            ("--format=wuhb", OutputFormat::Wuhb),
            ("--format=wup", OutputFormat::Wup),
            ("--format=decrypted", OutputFormat::Decrypted),
        ] {
            let parsed = parse_args(
                &sv(&[flag, "/tmp/BuckshotRoulette"]),
                Some("buckshot-roulette"),
                "parhelio-buckshot-builder",
            )
            .unwrap();
            match parsed {
                CliAction::Run(o) => {
                    assert_eq!(o.format, Some(expected));
                    assert_eq!(o.common_key_hex, None);
                    assert_eq!(o.keys_path, None);
                }
                other => panic!("unexpected action: {other:?}"),
            }
        }
    }

    #[test]
    fn drag_and_drop_path_unescaping_unix_and_windows_powershell() {
        // Unix backslash-escaped spaces & parens + trailing terminal space
        assert_eq!(
            unescape_dragged_path_with_unix(
                r"/Users/me/My\ Game\ \(USA\)/Buckshot\ Roulette.app " ,
                true
            ),
            "/Users/me/My Game (USA)/Buckshot Roulette.app"
        );
        // Preserves escaped trailing space on unix
        assert_eq!(
            unescape_dragged_path_with_unix(r"/Users/me/Trailing\  ", true),
            "/Users/me/Trailing "
        );
        // Quoted paths on Unix do NOT strip backslashes
        assert_eq!(
            unescape_dragged_path_with_unix(r"'/Users/me/My Game.app'", true),
            "/Users/me/My Game.app"
        );
        // Windows PowerShell `& '...'` including doubled single-quote escape
        assert_eq!(
            unescape_dragged_path_with_unix(r"& 'C:\Users\Me\Bob''s Games\Minecraft.wua'", false),
            r"C:\Users\Me\Bob's Games\Minecraft.wua"
        );
        // Windows PowerShell `& "..."`
        assert_eq!(
            unescape_dragged_path_with_unix(r#"& "C:\Users\Me\My Games\Minecraft.wua""#, false),
            r"C:\Users\Me\My Games\Minecraft.wua"
        );
        // Plain unquoted Windows path preserves backslashes
        assert_eq!(
            unescape_dragged_path_with_unix(r"C:\Users\Me\Minecraft.wua", false),
            r"C:\Users\Me\Minecraft.wua"
        );
    }

    #[test]
    fn target_resolution_handles_sd_output_and_folder_creation() {
        let tmp = tempfile::tempdir().unwrap();

        // Folder mode creates missing output directory automatically
        let new_dir = tmp.path().join("nested/out");
        assert!(!new_dir.exists());
        let (mode, path, _) =
            resolve_target(false, Some(new_dir.to_str().unwrap()), &[]).unwrap();
        assert_eq!(mode, "folder");
        assert_eq!(path, new_dir.to_str().unwrap());
        assert!(new_dir.is_dir());

        // --sd + --output <existing mount> uses sd_auto
        let fake_sd = tmp.path().join("WIIU_SD");
        std::fs::create_dir_all(&fake_sd).unwrap();
        let (mode, path, _) =
            resolve_target(true, Some(fake_sd.to_str().unwrap()), &[]).unwrap();
        assert_eq!(mode, "sd_auto");
        assert_eq!(path, fake_sd.to_str().unwrap());

        // --sd + --output <nonexistent> fails cleanly
        let missing_sd = tmp.path().join("NOT_MOUNTED");
        assert!(resolve_target(true, Some(missing_sd.to_str().unwrap()), &[]).is_err());

        // --sd + --output <sd>/wiiu/apps rejects ambiguous subdir
        let apps_sub = fake_sd.join("wiiu/apps");
        std::fs::create_dir_all(&apps_sub).unwrap();
        assert!(resolve_target(true, Some(apps_sub.to_str().unwrap()), &[]).is_err());

        // --sd without --output with two ambiguous SD cards rejects cleanly
        let d1 = make_drive("/Volumes/SD1", "SD1", false, true);
        let d2 = make_drive("/Volumes/SD2", "SD2", false, true);
        assert!(resolve_target(true, None, &[d1.clone(), d2.clone()]).is_err());

        // --sd without --output picks the unique drive with wiiu/apps
        let d_wiiu = make_drive("/Volumes/WIIU", "WIIU", true, true);
        let (mode, path, _) = resolve_target(true, None, &[d1, d_wiiu]).unwrap();
        assert_eq!(mode, "sd_auto");
        assert_eq!(path, "/Volumes/WIIU");
    }

    #[test]
    fn progress_renderer_gates_cr_on_tty_and_pads_shorter_lines() {
        let long_p = BuildProgress {
            game_id: "minecraft-wiiu".into(),
            phase: "patching".into(),
            percent: 25.0,
            current_step: 2,
            total_steps: 4,
            bytes_done: 0,
            bytes_total: 0,
            current_file: "very_long_asset_filename_here.arc".into(),
            message: "Applying patches".into(),
        };
        let short_p = BuildProgress {
            game_id: "minecraft-wiiu".into(),
            phase: "done".into(),
            percent: 100.0,
            current_step: 4,
            total_steps: 4,
            bytes_done: 10,
            bytes_total: 10,
            current_file: String::new(),
            message: "Done".into(),
        };

        // TTY mode uses \r and pads shorter updates to clear previous width
        let mut tty_buf = Vec::new();
        let mut tty = ProgressRenderer::new(true);
        tty.render_to(&long_p, &mut tty_buf);
        let first_w = tty.last_width;
        tty.render_to(&short_p, &mut tty_buf);
        tty.finish_to(&mut tty_buf);
        let tty_str = String::from_utf8(tty_buf).unwrap();
        assert!(tty_str.starts_with('\r'));
        assert!(tty_str.ends_with('\n'));
        assert!(first_w > ProgressRenderer::format_line(&short_p).chars().count());
        assert!(tty_str.contains(&" ".repeat(first_w - ProgressRenderer::format_line(&short_p).chars().count())));

        // Non-TTY mode never emits \r
        let mut pipe_buf = Vec::new();
        let mut pipe = ProgressRenderer::new(false);
        pipe.render_to(&long_p, &mut pipe_buf);
        pipe.render_to(&long_p, &mut pipe_buf); // duplicate suppressed
        pipe.render_to(&short_p, &mut pipe_buf);
        pipe.finish_to(&mut pipe_buf);
        let pipe_str = String::from_utf8(pipe_buf).unwrap();
        assert!(!pipe_str.contains('\r'));
        assert_eq!(pipe_str.lines().count(), 2);
    }

    #[test]
    fn minecraft_wup_common_key_guard_auto_discovers_prompts_and_fails_fast() {
        // 1. --allow-zero-key parses cleanly and rejects inline values
        let parsed = parse_args(
            &sv(&["--format=wup", "--allow-zero-key", "/tmp/Minecraft.wua"]),
            Some("minecraft-wiiu"),
            "parhelio-minecraft-builder",
        )
        .unwrap();
        match parsed {
            CliAction::Run(o) => {
                assert!(o.allow_zero_key);
                assert_eq!(o.format, Some(OutputFormat::Wup));
            }
            other => panic!("unexpected action: {other:?}"),
        }
        assert!(parse_args(
            &sv(&["--allow-zero-key=true", "/tmp/Minecraft.wua"]),
            Some("minecraft-wiiu"),
            "parhelio-minecraft-builder",
        )
        .is_err());

        // 2. Non-interactive Minecraft WUP with no key & no discovered otp.bin fails fast with NeedsCommonKey
        let mut hex_key = None;
        let mut keys_file = None;
        let err = resolve_wup_common_key_guard(
            "minecraft-wiiu",
            "Minecraft: Wii U Edition",
            OutputFormat::Wup,
            &mut hex_key,
            &mut keys_file,
            false,
            false,
            || None,
            |_| unreachable!("non-interactive must not prompt"),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("NeedsCommonKey"), "unexpected error: {err}");
        assert!(err.contains("--allow-zero-key"), "unexpected error: {err}");

        // 3. Auto-discovered valid otp.bin populates keys_path and succeeds
        let tmp = tempfile::tempdir().unwrap();
        let otp_path = tmp.path().join("otp.bin");
        let mut otp_bytes = vec![0u8; 1024];
        otp_bytes[0xE0..0xF0].copy_from_slice(&[0xABu8; 16]);
        std::fs::write(&otp_path, &otp_bytes).unwrap();

        let mut hex_key = None;
        let mut keys_file = None;
        let notice = resolve_wup_common_key_guard(
            "minecraft-wiiu",
            "Minecraft: Wii U Edition",
            OutputFormat::Wup,
            &mut hex_key,
            &mut keys_file,
            false,
            false,
            || Some(otp_path.clone()),
            |_| unreachable!("auto-detected key should skip prompt"),
        )
        .unwrap();
        assert!(notice.as_deref().is_some_and(|n| n.contains("Auto-detected")));
        assert_eq!(keys_file.as_deref(), Some(otp_path.to_str().unwrap()));

        // 4. Interactive prompt accepts valid 32-hex key after rejecting invalid attempt
        let mut hex_key = None;
        let mut keys_file = None;
        let mut answers = vec![
            "not-a-key".to_string(),
            "0123456789ABCDEFFEDCBA9876543210".to_string(),
        ]
        .into_iter();
        resolve_wup_common_key_guard(
            "minecraft-wiiu",
            "Minecraft: Wii U Edition",
            OutputFormat::Wup,
            &mut hex_key,
            &mut keys_file,
            false,
            true,
            || None,
            |_| Ok(answers.next().unwrap_or_default()),
        )
        .unwrap();
        assert_eq!(
            hex_key.as_deref(),
            Some("0123456789ABCDEFFEDCBA9876543210")
        );

        // 5. Explicit --allow-zero-key permits test WUP output without a key
        let mut hex_key = None;
        let mut keys_file = None;
        resolve_wup_common_key_guard(
            "minecraft-wiiu",
            "Minecraft: Wii U Edition",
            OutputFormat::Wup,
            &mut hex_key,
            &mut keys_file,
            true,
            false,
            || None,
            |_| unreachable!(),
        )
        .unwrap();

        // 6. Keyless formats/games (Minecraft WUHB, Buckshot WUP, Slime WUP) never require a key
        for (gid, fmt) in [
            ("minecraft-wiiu", OutputFormat::Wuhb),
            ("minecraft-wiiu", OutputFormat::Decrypted),
            ("buckshot-roulette", OutputFormat::Wup),
            ("slime-rancher", OutputFormat::Wup),
        ] {
            let mut hk = None;
            let mut kp = None;
            resolve_wup_common_key_guard(
                gid,
                gid,
                fmt,
                &mut hk,
                &mut kp,
                false,
                false,
                || unreachable!("keyless build must not scan for otp.bin"),
                |_| unreachable!("keyless build must not prompt"),
            )
            .unwrap();
        }
    }
}
