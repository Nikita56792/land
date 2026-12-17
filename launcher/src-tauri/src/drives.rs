use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use sysinfo::Disks;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub id: String,
    pub name: String,
    pub mount_path: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_removable: bool,
    pub has_wiiu_apps: bool,
    pub has_install_dir: bool,
    pub is_likely_wiiu_sd: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedDriveCandidate {
    pub mount_path: String,
    pub name: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_removable: bool,
    pub is_sd_bus: bool,
}

/// Returns true if a filesystem type/name belongs to a virtual, pseudo, optical, or network FS
/// that must never be treated as a physical SD card or USB drive.
pub(crate) fn is_virtual_or_network_fs(fs: &str) -> bool {
    let lower = fs.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }

    if matches!(
        lower.as_str(),
        "krakenfs"
            | "nfs"
            | "nfs4"
            | "smbfs"
            | "smb"
            | "smb2"
            | "smb3"
            | "cifs"
            | "afpfs"
            | "afp"
            | "webdav"
            | "autofs"
            | "devfs"
            | "nullfs"
            | "fuse"
            | "macfuse"
            | "osxfuse"
            | "iso9660"
            | "udf"
            | "tmpfs"
            | "squashfs"
            | "overlay"
            | "proc"
            | "sysfs"
            | "devtmpfs"
            | "ramfs"
            | "cgroup"
            | "cgroup2"
            | "virtiofs"
            | "sshfs"
            | "rclone"
            | "vboxsf"
            | "vmhgfs"
            | "9p"
    ) {
        return true;
    }

    lower.starts_with("fuse")
        || lower.starts_with("macfuse")
        || lower.starts_with("osxfuse")
        || lower.starts_with("nfs")
        || lower.starts_with("smb")
        || lower.starts_with("cifs")
        || lower.starts_with("kraken")
        || lower.starts_with("webdav")
        || lower.starts_with("afp")
        || lower.contains("fuse")
        || lower.contains("kraken")
}

#[cfg(any(not(target_os = "windows"), test))]
pub(crate) fn is_banned_mount_path(mount_path: &str) -> bool {
    let trimmed = mount_path.trim();
    if trimmed.is_empty()
        || trimmed == "/"
        || trimmed == "[SWAP]"
        || trimmed.starts_with("/System/")
        || trimmed.starts_with("/private/")
        || trimmed.starts_with("/dev")
        || trimmed.starts_with("/proc")
        || trimmed.starts_with("/sys")
        || trimmed == "/boot"
        || trimmed.starts_with("/boot/")
        || matches!(
            trimmed,
            "/home" | "/var" | "/usr" | "/opt" | "/tmp" | "/etc" | "/srv" | "/nix" | "/snap"
        )
        || trimmed.starts_with("/var/")
        || trimmed.starts_with("/usr/")
        || trimmed.starts_with("/nix/")
        || trimmed.starts_with("/snap/")
    {
        return true;
    }

    let lower = trimmed.to_ascii_lowercase();
    lower.contains("timemachine")
        || lower.contains(".timemachine")
        || lower.contains("com.apple.timemachine")
}

#[cfg(any(not(target_os = "windows"), test))]
pub(crate) fn is_sd_bus_protocol(bus_protocol: &str) -> bool {
    let lower = bus_protocol.trim().to_ascii_lowercase();
    lower.contains("secure digital")
        || lower.contains("card reader")
        || lower.contains("mmc")
        || lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| matches!(tok, "sd" | "sdxc" | "sdhc"))
}

fn json_as_bool(val: Option<&Value>) -> Option<bool> {
    match val? {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_u64().map(|v| v != 0),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => Some(true),
            "0" | "false" | "no" | "" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn json_as_u64(val: Option<&Value>) -> Option<u64> {
    match val? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn json_as_nonempty_str(val: Option<&Value>) -> Option<String> {
    val?.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// Extracts candidate partition/volume device identifiers from `diskutil list -plist physical`
/// converted to JSON via `plutil -convert json -o - -`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn extract_macos_candidate_devices(list_json: &Value) -> Vec<String> {
    let mut devices = Vec::new();
    let mut seen = HashSet::new();

    fn push_unique(devices: &mut Vec<String>, seen: &mut HashSet<String>, dev: String) {
        let trimmed = dev.trim().to_string();
        if !trimmed.is_empty() && seen.insert(trimmed.clone()) {
            devices.push(trimmed);
        }
    }

    if let Some(entries) = list_json
        .get("AllDisksAndPartitions")
        .and_then(Value::as_array)
    {
        for disk in entries {
            let mut found_child = false;

            if let Some(parts) = disk.get("Partitions").and_then(Value::as_array) {
                for part in parts {
                    if let Some(id) = json_as_nonempty_str(part.get("DeviceIdentifier")) {
                        found_child = true;
                        push_unique(&mut devices, &mut seen, id);
                    }
                }
            }

            if let Some(vols) = disk.get("APFSVolumes").and_then(Value::as_array) {
                for vol in vols {
                    if let Some(id) = json_as_nonempty_str(vol.get("DeviceIdentifier")) {
                        found_child = true;
                        push_unique(&mut devices, &mut seen, id);
                    }
                }
            }

            let has_direct_mount = json_as_nonempty_str(disk.get("MountPoint")).is_some();
            if !found_child || has_direct_mount {
                if let Some(id) = json_as_nonempty_str(disk.get("DeviceIdentifier")) {
                    push_unique(&mut devices, &mut seen, id);
                }
            }
        }
    }

    if devices.is_empty() {
        if let Some(all_disks) = list_json.get("AllDisks").and_then(Value::as_array) {
            for item in all_disks {
                if let Some(id) = json_as_nonempty_str(Some(item)) {
                    push_unique(&mut devices, &mut seen, id);
                }
            }
        }
    }

    devices
}

/// Evaluates the JSON output of `diskutil info -plist <dev>` (converted by `plutil`) and returns
/// a `ParsedDriveCandidate` only if the volume is a mounted, writable, external device or removable SD card
/// with a non-virtual, non-network filesystem.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn evaluate_macos_diskutil_info(info: &Value) -> Option<ParsedDriveCandidate> {
    let mount_path = json_as_nonempty_str(info.get("MountPoint"))?;
    if is_banned_mount_path(&mount_path) {
        return None;
    }

    // macOS labels cards in the built-in SD slot as Internal. Never
    // extend this exception to a fixed disk, even one formatted FAT32.
    let bus_protocol = json_as_nonempty_str(info.get("BusProtocol")).unwrap_or_default();
    let removable_sd = is_sd_bus_protocol(&bus_protocol)
        && json_as_bool(info.get("RemovableMedia"))
            .or_else(|| json_as_bool(info.get("Removable")))
            .or_else(|| json_as_bool(info.get("Ejectable"))) == Some(true);
    if json_as_bool(info.get("Internal")) != Some(false) && !removable_sd {
        return None;
    }

    if json_as_bool(info.get("OSInternalMedia")) == Some(true)
        || json_as_bool(info.get("SystemImage")) == Some(true)
    {
        return None;
    }

    // Reject Virtual / DiskImage media.
    if let Some(vop) = json_as_nonempty_str(info.get("VirtualOrPhysical")) {
        let vop_lower = vop.to_ascii_lowercase();
        if vop_lower == "virtual"
            || vop_lower == "diskimage"
            || vop_lower.contains("virtual")
            || vop_lower.contains("diskimage")
            || vop_lower.contains("disk image")
        {
            return None;
        }
    }

    // Reject Disk Image / Virtual bus protocols.
    let bus_lower = bus_protocol.to_ascii_lowercase();
    if bus_lower.contains("disk image") || bus_lower.contains("virtual") {
        return None;
    }

    // Reject read-only media / volumes (e.g. mounted .dmg or write-locked SD).
    if json_as_bool(info.get("WritableMedia")) == Some(false)
        || json_as_bool(info.get("WritableVolume")) == Some(false)
    {
        return None;
    }
    if info.get("WritableVolume").is_none() && json_as_bool(info.get("Writable")) == Some(false) {
        return None;
    }

    // Reject virtual / network filesystems across all FS fields.
    let fs_type_raw = json_as_nonempty_str(info.get("FilesystemType")).unwrap_or_default();
    let fs_name_raw = json_as_nonempty_str(info.get("FilesystemName")).unwrap_or_default();
    let fs_vis_raw =
        json_as_nonempty_str(info.get("FilesystemUserVisibleName")).unwrap_or_default();

    if is_virtual_or_network_fs(&fs_type_raw)
        || is_virtual_or_network_fs(&fs_name_raw)
        || is_virtual_or_network_fs(&fs_vis_raw)
    {
        return None;
    }

    let fs_type = if !fs_type_raw.is_empty() {
        fs_type_raw
    } else if !fs_name_raw.is_empty() {
        fs_name_raw
    } else {
        fs_vis_raw
    };

    let total_bytes = [
        info.get("TotalSize"),
        info.get("Size"),
        info.get("VolumeSize"),
        info.get("APFSContainerSize"),
    ]
    .into_iter()
    .find_map(json_as_u64)
    .unwrap_or(0);

    let free_bytes = [
        info.get("FreeSpace"),
        info.get("APFSContainerFree"),
    ]
    .into_iter()
    .find_map(json_as_u64)
    .unwrap_or(0);

    let name = json_as_nonempty_str(info.get("VolumeName"))
        .or_else(|| {
            Path::new(&mount_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
        })
        .or_else(|| json_as_nonempty_str(info.get("DeviceIdentifier")))
        .unwrap_or_else(|| mount_path.clone());

    let is_removable = json_as_bool(info.get("RemovableMediaOrExternalDevice"))
        .or_else(|| json_as_bool(info.get("RemovableMedia")))
        .or_else(|| json_as_bool(info.get("Ejectable")))
        .unwrap_or(true);

    Some(ParsedDriveCandidate {
        mount_path,
        name,
        fs_type,
        total_bytes,
        free_bytes,
        is_removable,
        is_sd_bus: is_sd_bus_protocol(&bus_protocol),
    })
}

/// Parses `lsblk -J -b -o NAME,RM,HOTPLUG,TRAN,TYPE,RO,MOUNTPOINT,FSTYPE,LABEL,MODEL,SIZE` JSON.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_lsblk_json(json_val: &Value) -> Vec<ParsedDriveCandidate> {
    let mut out = Vec::new();
    let Some(devices) = json_val.get("blockdevices").and_then(Value::as_array) else {
        return out;
    };

    for dev in devices {
        let top_name = json_as_nonempty_str(dev.get("name")).unwrap_or_default();
        walk_lsblk_node(dev, &top_name, false, false, None, None, &mut out);
    }

    out
}

#[cfg(any(target_os = "linux", test))]
fn is_excluded_linux_dev_name(name: &str) -> bool {
    name.starts_with("loop")
        || name.starts_with("zram")
        || name.starts_with("sr")
        || name.starts_with("dm-")
        || name.starts_with("ram")
        || name.starts_with("nbd")
        || name.starts_with("fd")
        || (name.starts_with("mmcblk") && (name.contains("boot") || name.contains("rpmb")))
}

#[cfg(any(target_os = "linux", test))]
fn walk_lsblk_node(
    node: &Value,
    top_name: &str,
    parent_rm: bool,
    parent_hotplug: bool,
    parent_tran: Option<&str>,
    parent_model: Option<&str>,
    out: &mut Vec<ParsedDriveCandidate>,
) {
    let name = json_as_nonempty_str(node.get("name")).unwrap_or_default();
    if is_excluded_linux_dev_name(&name) || is_excluded_linux_dev_name(top_name) {
        return;
    }

    let is_ro = json_as_bool(node.get("ro")).unwrap_or(false);
    if is_ro {
        return;
    }

    let effective_rm = json_as_bool(node.get("rm")).unwrap_or(false) || parent_rm;
    let effective_hotplug = json_as_bool(node.get("hotplug")).unwrap_or(false) || parent_hotplug;
    let own_tran = json_as_nonempty_str(node.get("tran"));
    let effective_tran = own_tran.as_deref().or(parent_tran);
    let own_model = json_as_nonempty_str(node.get("model"));
    let effective_model = own_model.as_deref().or(parent_model);

    // Exclude internal NVMe unless explicitly hotplug + removable (e.g. Thunderbolt/USB-NVMe enclosure).
    if (name.starts_with("nvme") || top_name.starts_with("nvme"))
        && !(effective_hotplug && effective_rm)
    {
        return;
    }

    let mount_path = json_as_nonempty_str(node.get("mountpoint")).or_else(|| {
        node.get("mountpoints")
            .and_then(Value::as_array)
            .and_then(|arr| arr.iter().find_map(|v| json_as_nonempty_str(Some(v))))
    });

    if let Some(mp) = mount_path {
        if !is_banned_mount_path(&mp) {
            let fstype = json_as_nonempty_str(node.get("fstype")).unwrap_or_default();
            if !is_virtual_or_network_fs(&fstype) {
                let tran_lower = effective_tran
                    .map(|s| s.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let is_external_tran = matches!(tran_lower.as_str(), "mmc" | "usb" | "sd");
                let is_mmc = top_name.starts_with("mmcblk") || name.starts_with("mmcblk");

                if effective_rm || effective_hotplug || is_external_tran || is_mmc {
                    let display_name = json_as_nonempty_str(node.get("label"))
                        .or_else(|| effective_model.map(ToString::to_string))
                        .or_else(|| {
                            Path::new(&mp)
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .filter(|s| !s.is_empty())
                        })
                        .unwrap_or_else(|| name.clone());

                    let total_bytes = json_as_u64(node.get("size")).unwrap_or(0);
                    let is_sd_bus = matches!(tran_lower.as_str(), "mmc" | "sd") || is_mmc;

                    out.push(ParsedDriveCandidate {
                        mount_path: mp,
                        name: display_name,
                        fs_type: fstype,
                        total_bytes,
                        free_bytes: 0,
                        is_removable: true,
                        is_sd_bus,
                    });
                }
            }
        }
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            walk_lsblk_node(
                child,
                top_name,
                effective_rm,
                effective_hotplug,
                effective_tran,
                effective_model,
                out,
            );
        }
    }
}

/// Parses JSON emitted by the Windows PowerShell physical SD/USB query.
/// Handles both single JSON object and JSON array output from `ConvertTo-Json`.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn parse_windows_drives_json(json_val: &Value) -> Vec<ParsedDriveCandidate> {
    let items: Vec<&Value> = match json_val {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(_) => vec![json_val],
        _ => return Vec::new(),
    };

    let mut out = Vec::new();
    let mut seen_letters = HashSet::new();

    for item in items {
        let Some(raw_letter) = json_as_nonempty_str(item.get("DriveLetter")) else {
            continue;
        };
        let letter_char = match raw_letter.chars().next() {
            Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
            _ => continue,
        };
        if letter_char == 'C' || !seen_letters.insert(letter_char) {
            continue;
        }

        if json_as_bool(item.get("IsReadOnly")) == Some(true) {
            continue;
        }

        let bus_type = json_as_nonempty_str(item.get("BusType")).unwrap_or_default();
        let bus_lower = bus_type.to_ascii_lowercase();
        if bus_lower.contains("virtual") || bus_lower.contains("file backed") {
            continue;
        }

        let drive_type = json_as_u64(item.get("DriveType"));
        let is_system_drive = json_as_bool(item.get("IsSystemDrive")).unwrap_or(false);
        if is_system_drive {
            continue;
        }
        let is_allowed_bus = matches!(bus_lower.as_str(), "sd" | "mmc" | "usb");
        let is_removable_logical = drive_type == Some(2)
            && !matches!(
                bus_lower.as_str(),
                "nvme" | "sata" | "sas" | "ata" | "raid" | "iscsi" | "spaces"
            );

        if !is_allowed_bus && !is_removable_logical {
            continue;
        }

        let fs_type = json_as_nonempty_str(item.get("FileSystem")).unwrap_or_default();
        if is_virtual_or_network_fs(&fs_type) {
            continue;
        }

        let mount_path = format!("{letter_char}:\\");
        let label = json_as_nonempty_str(item.get("Label")).unwrap_or_default();
        let name = if label.is_empty() {
            format!("{letter_char}:")
        } else {
            format!("{label} ({letter_char}:)")
        };

        let total_bytes = json_as_u64(item.get("Size")).unwrap_or(0);
        let free_bytes = json_as_u64(item.get("SizeRemaining")).unwrap_or(0);
        let is_sd_bus = matches!(bus_lower.as_str(), "sd" | "mmc");

        out.push(ParsedDriveCandidate {
            mount_path,
            name,
            fs_type,
            total_bytes,
            free_bytes,
            is_removable: true,
            is_sd_bus,
        });
    }

    out
}

fn normalize_mount_key(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.len() <= 1 {
        return trimmed.to_string();
    }
    #[cfg(target_os = "windows")]
    {
        trimmed.trim_end_matches(['\\', '/']).to_ascii_uppercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        trimmed.trim_end_matches('/').to_string()
    }
}

fn finalize_candidates(candidates: Vec<ParsedDriveCandidate>) -> Vec<DriveInfo> {
    let disks = Disks::new_with_refreshed_list();
    let mut sys_map: HashMap<String, (u64, u64, String)> = HashMap::new();
    for disk in disks.list() {
        let mp = disk.mount_point().to_string_lossy().to_string();
        if mp.is_empty() {
            continue;
        }
        let key = normalize_mount_key(&mp);
        sys_map.insert(
            key,
            (
                disk.total_space(),
                disk.available_space(),
                disk.file_system().to_string_lossy().to_string(),
            ),
        );
    }

    let mut seen_mounts: HashSet<String> = HashSet::new();
    let mut result: Vec<DriveInfo> = Vec::new();

    for cand in candidates {
        let key = normalize_mount_key(&cand.mount_path);
        if key.is_empty() || !seen_mounts.insert(key.clone()) {
            continue;
        }

        let (total_bytes, free_bytes, fs_type) = match sys_map.get(&key) {
            Some((sys_total, sys_free, sys_fs)) => {
                let total = if *sys_total > 0 {
                    *sys_total
                } else {
                    cand.total_bytes
                };
                let free = if *sys_total > 0 {
                    *sys_free
                } else {
                    cand.free_bytes
                };
                let fs = if !cand.fs_type.is_empty() {
                    cand.fs_type.clone()
                } else {
                    sys_fs.clone()
                };
                (total, free, fs)
            }
            None => (cand.total_bytes, cand.free_bytes, cand.fs_type.clone()),
        };

        if total_bytes == 0 || is_virtual_or_network_fs(&fs_type) {
            continue;
        }

        let mount = Path::new(&cand.mount_path);
        let has_wiiu_apps = mount.join("wiiu").join("apps").is_dir() || mount.join("wiiu").is_dir();
        let has_install_dir = mount.join("install").is_dir();
        let fs_lower = fs_type.to_ascii_lowercase();
        let is_fat = fs_lower.contains("fat") || fs_lower.contains("msdos");
        let is_likely_wiiu_sd = has_wiiu_apps || has_install_dir || is_fat || cand.is_sd_bus;

        result.push(DriveInfo {
            id: cand.mount_path.clone(),
            name: cand.name,
            mount_path: cand.mount_path,
            fs_type,
            total_bytes,
            free_bytes,
            is_removable: cand.is_removable,
            has_wiiu_apps,
            has_install_dir,
            is_likely_wiiu_sd,
        });
    }

    result.sort_by(|a, b| {
        let a_has_wiiu = a.has_wiiu_apps || a.has_install_dir;
        let b_has_wiiu = b.has_wiiu_apps || b.has_install_dir;
        b.is_likely_wiiu_sd
            .cmp(&a.is_likely_wiiu_sd)
            .then_with(|| b_has_wiiu.cmp(&a_has_wiiu))
            .then_with(|| b.is_removable.cmp(&a.is_removable))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    result
}

pub fn list_drives() -> Vec<DriveInfo> {
    let candidates = discover_platform_drives();
    finalize_candidates(candidates)
}

#[cfg(target_os = "macos")]
fn plist_bytes_to_json(plist_bytes: &[u8]) -> Option<Value> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new("plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    if let Some(mut stdin) = child.stdin.take() {
        let owned = plist_bytes.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&owned);
        });
    }

    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }

    serde_json::from_slice(&output.stdout).ok()
}

#[cfg(target_os = "macos")]
fn discover_platform_drives() -> Vec<ParsedDriveCandidate> {
    use std::process::Command;

    let Ok(list_out) = Command::new("diskutil")
        .args(["list", "-plist", "physical"])
        .output()
    else {
        return Vec::new();
    };

    if !list_out.status.success() || list_out.stdout.is_empty() {
        return Vec::new();
    }

    let Some(list_json) = plist_bytes_to_json(&list_out.stdout) else {
        return Vec::new();
    };

    let device_ids = extract_macos_candidate_devices(&list_json);
    let mut candidates = Vec::new();

    for dev_id in device_ids {
        let Ok(info_out) = Command::new("diskutil")
            .args(["info", "-plist", &dev_id])
            .output()
        else {
            continue;
        };
        if !info_out.status.success() || info_out.stdout.is_empty() {
            continue;
        }
        let Some(info_json) = plist_bytes_to_json(&info_out.stdout) else {
            continue;
        };
        if let Some(cand) = evaluate_macos_diskutil_info(&info_json) {
            candidates.push(cand);
        }
    }

    candidates
}

#[cfg(target_os = "linux")]
fn discover_platform_drives() -> Vec<ParsedDriveCandidate> {
    use std::process::Command;

    if let Ok(out) = Command::new("lsblk")
        .args([
            "-J",
            "-b",
            "-o",
            "NAME,RM,HOTPLUG,TRAN,TYPE,RO,MOUNTPOINT,FSTYPE,LABEL,MODEL,SIZE",
        ])
        .output()
    {
        if out.status.success() {
            if let Ok(json_val) = serde_json::from_slice::<Value>(&out.stdout) {
                return parse_lsblk_json(&json_val);
            }
        }
    }

    discover_linux_sysfs_fallback()
}

#[cfg(target_os = "linux")]
fn discover_linux_sysfs_fallback() -> Vec<ParsedDriveCandidate> {
    let disks = Disks::new_with_refreshed_list();
    let mut candidates = Vec::new();

    for disk in disks.list() {
        let mount_str = disk.mount_point().to_string_lossy().to_string();
        if is_banned_mount_path(&mount_str) {
            continue;
        }
        let fs_type = disk.file_system().to_string_lossy().to_string();
        if is_virtual_or_network_fs(&fs_type) {
            continue;
        }
        let raw_dev = disk.name().to_string_lossy().to_string();
        let dev_base = Path::new(&raw_dev)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if is_excluded_linux_dev_name(&dev_base) {
            continue;
        }

        let parent_block = linux_parent_block_name(&dev_base);
        let is_mmc = parent_block.starts_with("mmcblk");
        let sysfs_rm = std::fs::read_to_string(format!("/sys/block/{parent_block}/removable"))
            .ok()
            .map(|s| s.trim() == "1")
            .unwrap_or(false);

        if !(disk.is_removable() || sysfs_rm || is_mmc) {
            continue;
        }

        let display_name = disk
            .mount_point()
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| dev_base.clone());

        candidates.push(ParsedDriveCandidate {
            mount_path: mount_str,
            name: display_name,
            fs_type,
            total_bytes: disk.total_space(),
            free_bytes: disk.available_space(),
            is_removable: true,
            is_sd_bus: is_mmc,
        });
    }

    candidates
}

#[cfg(target_os = "linux")]
fn linux_parent_block_name(dev_name: &str) -> String {
    if dev_name.starts_with("mmcblk") || dev_name.starts_with("nvme") {
        if let Some(pos) = dev_name.rfind('p') {
            if dev_name[pos + 1..].chars().all(|c| c.is_ascii_digit()) {
                return dev_name[..pos].to_string();
            }
        }
        return dev_name.to_string();
    }
    dev_name
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .to_string()
}

#[cfg(target_os = "windows")]
fn discover_platform_drives() -> Vec<ParsedDriveCandidate> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script = r#"
$results = @()
$seen = @{}
$sysLetter = if ($env:SystemDrive) { ($env:SystemDrive -replace ':.*$', '').ToUpperInvariant() } else { 'C' }
try {
  Get-Disk | Where-Object { -not $_.IsReadOnly -and $_.BusType -in @('SD','MMC','USB') } | ForEach-Object {
    $disk = $_
    Get-Partition -DiskNumber $disk.Number -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter -and -not $_.IsBoot -and -not $_.IsSystem } | ForEach-Object {
      $part = $_
      $letter = ([string]$part.DriveLetter).Trim([char]0).ToUpperInvariant()
      if ($letter -and $letter -ne 'C' -and $letter -ne $sysLetter) {
        $vol = Get-Volume -Partition $part -ErrorAction SilentlyContinue
        if ($vol -and -not $seen.ContainsKey($letter)) {
          $seen[$letter] = $true
          $results += [PSCustomObject]@{
            DriveLetter   = $letter
            Label         = [string]$vol.FileSystemLabel
            FileSystem    = [string]$vol.FileSystem
            BusType       = [string]$disk.BusType
            Size          = [uint64]$vol.Size
            SizeRemaining = [uint64]$vol.SizeRemaining
            IsReadOnly    = [bool]$disk.IsReadOnly
            IsSystemDrive = $false
            DriveType     = 2
          }
        }
      }
    }
  }
} catch {}
try {
  Get-CimInstance Win32_LogicalDisk -Filter "DriveType=2" -ErrorAction SilentlyContinue | ForEach-Object {
    $ld = $_
    $letter = ([string]$ld.DeviceID).TrimEnd(':').ToUpperInvariant()
    if ($letter -and $letter -ne 'C' -and $letter -ne $sysLetter -and -not $seen.ContainsKey($letter)) {
      $bus = ''
      $ro = $false
      $sysPart = $false
      try {
        $part = Get-Partition -DriveLetter $letter -ErrorAction SilentlyContinue
        if ($part) {
          if ($part.IsBoot -or $part.IsSystem) { $sysPart = $true }
          $d = Get-Disk -Number $part.DiskNumber -ErrorAction SilentlyContinue
          if ($d) {
            $bus = [string]$d.BusType
            $ro = [bool]$d.IsReadOnly
          }
        }
      } catch {}
      if (-not $sysPart -and -not $ro -and $bus -notmatch 'Virtual|File Backed') {
        $seen[$letter] = $true
        $results += [PSCustomObject]@{
          DriveLetter   = $letter
          Label         = [string]$ld.VolumeName
          FileSystem    = [string]$ld.FileSystem
          BusType       = $bus
          Size          = [uint64]$ld.Size
          SizeRemaining = [uint64]$ld.FreeSpace
          IsReadOnly    = $ro
          IsSystemDrive = $false
          DriveType     = 2
        }
      }
    }
  }
} catch {}
if ($results.Count -eq 0) { '[]' } else { @($results) | ConvertTo-Json -Compress }
"#;

    if let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            let stdout_str = String::from_utf8_lossy(&out.stdout);
            let trimmed = stdout_str.trim();
            if !trimmed.is_empty() {
                if let Ok(json_val) = serde_json::from_str::<Value>(trimmed) {
                    return parse_windows_drives_json(&json_val);
                }
            }
        }
    }

    // Strict fallback to sysinfo removable non-C drives if PowerShell is unavailable
    let disks = Disks::new_with_refreshed_list();
    let mut candidates = Vec::new();
    for disk in disks.list() {
        if !disk.is_removable() {
            continue;
        }
        let mount_str = disk.mount_point().to_string_lossy().to_string();
        let upper = mount_str.to_ascii_uppercase();
        if upper == "C:\\" || upper == "C:" || mount_str.is_empty() {
            continue;
        }
        let fs_type = disk.file_system().to_string_lossy().to_string();
        if is_virtual_or_network_fs(&fs_type) {
            continue;
        }
        let letter = mount_str.trim_end_matches('\\');
        let raw_name = disk.name().to_string_lossy().trim().to_string();
        let name = if raw_name.is_empty() {
            letter.to_string()
        } else {
            format!("{raw_name} ({letter})")
        };
        candidates.push(ParsedDriveCandidate {
            mount_path: mount_str,
            name,
            fs_type,
            total_bytes: disk.total_space(),
            free_bytes: disk.available_space(),
            is_removable: true,
            is_sd_bus: false,
        });
    }
    candidates
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn discover_platform_drives() -> Vec<ParsedDriveCandidate> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| d.is_removable())
        .filter_map(|d| {
            let mount_str = d.mount_point().to_string_lossy().to_string();
            let fs_type = d.file_system().to_string_lossy().to_string();
            if is_banned_mount_path(&mount_str) || is_virtual_or_network_fs(&fs_type) {
                return None;
            }
            let name = d
                .mount_point()
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| d.name().to_string_lossy().to_string());
            Some(ParsedDriveCandidate {
                mount_path: mount_str,
                name,
                fs_type,
                total_bytes: d.total_space(),
                free_bytes: d.available_space(),
                is_removable: true,
                is_sd_bus: false,
            })
        })
        .collect()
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

#[cfg(target_os = "windows")]
fn windows_disk_free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }

    let dir_path = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    let wide: Vec<u16> = dir_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_avail: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;
    // SAFETY: `wide` is NUL-terminated UTF-16 and output pointers are valid aligned `u64`s.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total_bytes,
            &mut total_free,
        )
    };
    if ok != 0 {
        Some(free_avail)
    } else {
        None
    }
}

/// Finds available free bytes on the filesystem hosting `path` (or its closest existing ancestor).
pub fn available_space_for_path(path: &Path) -> Option<u64> {
    let mut existing: PathBuf = path.to_path_buf();
    while !existing.exists() {
        if !existing.pop() {
            break;
        }
    }
    if existing.as_os_str().is_empty() {
        existing = PathBuf::from(".");
    }

    #[cfg(target_os = "windows")]
    if let Some(free) = windows_disk_free_space(&existing) {
        return Some(free);
    }

    let resolved = strip_windows_verbatim_prefix(
        std::fs::canonicalize(&existing).unwrap_or(existing),
    );

    let disks = Disks::new_with_refreshed_list();
    let mut best_match: Option<(usize, u64)> = None;

    for disk in disks.list() {
        let mount = disk.mount_point();
        let mount_resolved = strip_windows_verbatim_prefix(
            std::fs::canonicalize(mount).unwrap_or_else(|_| mount.to_path_buf()),
        );
        if resolved.starts_with(&mount_resolved) {
            let depth = mount_resolved.as_os_str().len();
            if best_match.is_none_or(|(best_depth, _)| depth > best_depth) {
                best_match = Some((depth, disk.available_space()));
            }
        }
    }

    best_match.map(|(_, free)| free)
}

pub async fn eject_drive(mount_path: String) -> Result<String, String> {
    let trimmed = mount_path.trim();
    if trimmed.is_empty() {
        return Err("Drive path is empty".to_string());
    }

    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(format!("Mount point not found: {trimmed}"));
    }

    eject_drive_os(trimmed).await?;
    let label = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| trimmed.to_string());
    Ok(label)
}

#[cfg(target_os = "macos")]
async fn eject_drive_os(mount_path: &str) -> Result<(), String> {
    let output = tokio::process::Command::new("diskutil")
        .args(["eject", mount_path])
        .output()
        .await
        .map_err(|e| format!("Failed to run diskutil: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        Err(format!("Failed to eject drive: {detail}"))
    }
}

#[cfg(target_os = "linux")]
async fn eject_drive_os(mount_path: &str) -> Result<(), String> {
    if let Ok(findmnt) = tokio::process::Command::new("findmnt")
        .args(["-n", "-o", "SOURCE", "--target", mount_path])
        .output()
        .await
    {
        if findmnt.status.success() {
            let dev = String::from_utf8_lossy(&findmnt.stdout).trim().to_string();
            if !dev.is_empty() {
                if let Ok(unmount) = tokio::process::Command::new("udisksctl")
                    .args(["unmount", "-b", &dev])
                    .output()
                    .await
                {
                    if unmount.status.success() {
                        let _ = tokio::process::Command::new("udisksctl")
                            .args(["power-off", "-b", &dev])
                            .output()
                            .await;
                        return Ok(());
                    }
                }
            }
        }
    }

    let output = tokio::process::Command::new("umount")
        .arg(mount_path)
        .output()
        .await
        .map_err(|e| format!("Failed to run umount: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("Failed to eject drive: {stderr}"))
    }
}

#[cfg(target_os = "windows")]
async fn eject_drive_os(mount_path: &str) -> Result<(), String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let first_char = mount_path
        .chars()
        .next()
        .filter(|c| c.is_ascii_alphabetic())
        .ok_or_else(|| format!("Invalid drive letter: {mount_path}"))?
        .to_ascii_uppercase();

    let script = format!(
        "$shell = New-Object -ComObject Shell.Application; \
         $item = $shell.Namespace(17).ParseName('{first_char}:'); \
         if ($null -eq $item) {{ exit 1 }}; \
         $item.InvokeVerb('Eject')"
    );

    let output = tokio::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .await
        .map_err(|e| format!("Failed to run PowerShell eject: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("Failed to eject drive {first_char}: {stderr}"))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
async fn eject_drive_os(_mount_path: &str) -> Result<(), String> {
    Err("Safe eject is not supported on this OS".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filters_virtual_and_network_filesystems() {
        for banned in [
            "krakenfs",
            "KrakenFS",
            "nfs",
            "nfs4",
            "smbfs",
            "cifs",
            "afpfs",
            "webdav",
            "autofs",
            "devfs",
            "nullfs",
            "fuse",
            "fuse.sshfs",
            "macfuse",
            "osxfuse",
            "iso9660",
            "udf",
            "tmpfs",
            "squashfs",
        ] {
            assert!(
                is_virtual_or_network_fs(banned),
                "Expected {banned} to be rejected as virtual/network FS"
            );
        }

        for allowed in ["msdos", "fat32", "vfat", "exfat", "apfs", "hfs+", "ntfs", "ext4"] {
            assert!(
                !is_virtual_or_network_fs(allowed),
                "Expected {allowed} to be allowed"
            );
        }
    }

    #[test]
    fn macos_plist_parser_rejects_kraken_dmg_and_internal_accepts_sd() {
        // 1. Kraken Disk (virtual/FUSE) -> rejected
        let kraken = json!({
            "DeviceIdentifier": "disk9s1",
            "VolumeName": "Kraken Disk",
            "MountPoint": "/Users/test/Kraken Disk",
            "Internal": false,
            "VirtualOrPhysical": "Virtual",
            "BusProtocol": "Virtual",
            "WritableMedia": true,
            "WritableVolume": true,
            "FilesystemType": "krakenfs",
            "TotalSize": 700_000_000_000u64,
            "FreeSpace": 500_000_000_000u64
        });
        assert_eq!(evaluate_macos_diskutil_info(&kraken), None);

        // 2. Mounted read-only .dmg Disk Image -> rejected
        let dmg = json!({
            "DeviceIdentifier": "disk6s1",
            "VolumeName": "Parhelio Launcher 1.1.0",
            "MountPoint": "/Volumes/Parhelio Launcher 1.1.0",
            "Internal": false,
            "VirtualOrPhysical": "DiskImage",
            "BusProtocol": "Disk Image",
            "WritableMedia": false,
            "WritableVolume": false,
            "FilesystemType": "apfs",
            "TotalSize": 20_400_000u64,
            "FreeSpace": 0u64
        });
        assert_eq!(evaluate_macos_diskutil_info(&dmg), None);

        // 3. Even a writable Disk Image (.sparsebundle) -> rejected
        let sparse = json!({
            "DeviceIdentifier": "disk7s1",
            "VolumeName": "Backup Image",
            "MountPoint": "/Volumes/Backup Image",
            "Internal": false,
            "VirtualOrPhysical": "Physical",
            "BusProtocol": "Disk Image",
            "WritableMedia": true,
            "WritableVolume": true,
            "FilesystemType": "apfs",
            "TotalSize": 100_000_000u64,
            "FreeSpace": 50_000_000u64
        });
        assert_eq!(evaluate_macos_diskutil_info(&sparse), None);

        // 4. Internal SSD -> rejected
        let internal = json!({
            "DeviceIdentifier": "disk3s1",
            "VolumeName": "Macintosh HD",
            "MountPoint": "/Volumes/Data",
            "Internal": true,
            "VirtualOrPhysical": "Physical",
            "BusProtocol": "Apple Fabric",
            "WritableMedia": true,
            "WritableVolume": true,
            "FilesystemType": "apfs",
            "TotalSize": 1_000_000_000_000u64,
            "FreeSpace": 100_000_000_000u64
        });
        assert_eq!(evaluate_macos_diskutil_info(&internal), None);

        // 5. External physical Secure Digital FAT32 card -> accepted
        let sd_card = json!({
            "DeviceIdentifier": "disk4s1",
            "VolumeName": "WIIU_SD",
            "MountPoint": "/Volumes/WIIU_SD",
            "Internal": false,
            "VirtualOrPhysical": "Physical",
            "BusProtocol": "Secure Digital",
            "WritableMedia": true,
            "WritableVolume": true,
            "RemovableMediaOrExternalDevice": true,
            "FilesystemType": "msdos",
            "FilesystemName": "MS-DOS FAT32",
            "TotalSize": 63_864_569_856u64,
            "FreeSpace": 41_200_000_000u64
        });
        let parsed = evaluate_macos_diskutil_info(&sd_card).expect("SD card must be accepted");
        assert_eq!(parsed.name, "WIIU_SD");
        assert_eq!(parsed.mount_path, "/Volumes/WIIU_SD");
        assert_eq!(parsed.fs_type, "msdos");
        assert!(parsed.is_removable);
        assert!(parsed.is_sd_bus);
    }

    #[test]
    fn macos_builtin_reader_accepts_removable_sd_only() {
        let mut info = json!({
            "MountPoint": "/Volumes/SD", "Internal": true, "OSInternalMedia": false,
            "BusProtocol": "Secure Digital", "RemovableMedia": true, "Ejectable": true,
            "WritableVolume": true, "WritableMedia": true, "FilesystemType": "msdos",
            "TotalSize": 8010141696u64, "FreeSpace": 2187350016u64
        });
        let card = evaluate_macos_diskutil_info(&info).unwrap();
        assert!(card.is_sd_bus && card.is_removable);
        assert_eq!(card.mount_path, "/Volumes/SD");
        for (key, value) in [
            ("RemovableMedia", json!(false)),
            ("BusProtocol", json!("Apple Fabric")),
            ("WritableVolume", json!(false)),
            ("WritableMedia", json!(false)),
            ("OSInternalMedia", json!(true)),
            ("VirtualOrPhysical", json!("Virtual")),
        ] {
            let old = info[key].take();
            info[key] = value;
            assert!(evaluate_macos_diskutil_info(&info).is_none(), "{key}");
            info[key] = old;
        }
    }

    #[test]
    fn macos_extracts_partition_and_unpartitioned_devices() {
        let list = json!({
            "AllDisksAndPartitions": [
                {
                    "DeviceIdentifier": "disk4",
                    "Partitions": [
                        { "DeviceIdentifier": "disk4s1" }
                    ]
                },
                {
                    "DeviceIdentifier": "disk5",
                    "MountPoint": "/Volumes/SUPERFLOPPY"
                }
            ]
        });
        let devs = extract_macos_candidate_devices(&list);
        assert_eq!(devs, vec!["disk4s1".to_string(), "disk5".to_string()]);
    }

    #[test]
    fn linux_lsblk_parser_filters_internal_and_virtual_accepts_sd_and_usb() {
        let sample = json!({
            "blockdevices": [
                {
                    "name": "nvme0n1",
                    "rm": false,
                    "hotplug": false,
                    "tran": "nvme",
                    "type": "disk",
                    "ro": false,
                    "mountpoint": null,
                    "fstype": null,
                    "label": null,
                    "model": "Samsung SSD 980",
                    "size": 1000204886016u64,
                    "children": [
                        {
                            "name": "nvme0n1p1",
                            "rm": false,
                            "hotplug": false,
                            "tran": null,
                            "type": "part",
                            "ro": false,
                            "mountpoint": "/",
                            "fstype": "ext4",
                            "label": "root",
                            "size": 999000000000u64
                        }
                    ]
                },
                {
                    "name": "loop0",
                    "rm": false,
                    "hotplug": false,
                    "tran": null,
                    "type": "loop",
                    "ro": true,
                    "mountpoint": "/snap/core22/1",
                    "fstype": "squashfs",
                    "label": null,
                    "size": 77000000u64
                },
                {
                    "name": "mmcblk0",
                    "rm": true,
                    "hotplug": true,
                    "tran": "mmc",
                    "type": "disk",
                    "ro": false,
                    "mountpoint": null,
                    "fstype": null,
                    "label": null,
                    "model": "SD64G",
                    "size": 63864569856u64,
                    "children": [
                        {
                            "name": "mmcblk0p1",
                            "rm": true,
                            "hotplug": true,
                            "tran": null,
                            "type": "part",
                            "ro": false,
                            "mountpoint": "/run/media/user/WIIU_SD",
                            "fstype": "vfat",
                            "label": "WIIU_SD",
                            "size": 63860000000u64
                        }
                    ]
                },
                {
                    "name": "sdb",
                    "rm": true,
                    "hotplug": true,
                    "tran": "usb",
                    "type": "disk",
                    "ro": false,
                    "mountpoint": null,
                    "fstype": null,
                    "label": null,
                    "model": "SanDisk Ultra",
                    "size": 31000000000u64,
                    "children": [
                        {
                            "name": "sdb1",
                            "rm": true,
                            "hotplug": true,
                            "tran": null,
                            "type": "part",
                            "ro": false,
                            "mountpoint": "/media/user/USB32",
                            "fstype": "exfat",
                            "label": "USB32",
                            "size": 30990000000u64
                        }
                    ]
                }
            ]
        });

        let parsed = parse_lsblk_json(&sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "WIIU_SD");
        assert_eq!(parsed[0].mount_path, "/run/media/user/WIIU_SD");
        assert!(parsed[0].is_sd_bus);
        assert_eq!(parsed[1].name, "USB32");
        assert_eq!(parsed[1].mount_path, "/media/user/USB32");
        assert!(!parsed[1].is_sd_bus);
    }

    #[test]
    fn windows_json_parser_filters_system_and_virtual_accepts_sd() {
        let single_sd = json!({
            "DriveLetter": "E",
            "Label": "WIIU",
            "FileSystem": "FAT32",
            "BusType": "SD",
            "Size": 63864569856u64,
            "SizeRemaining": 32000000000u64,
            "IsReadOnly": false,
            "DriveType": 2
        });
        let res = parse_windows_drives_json(&single_sd);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].mount_path, "E:\\");
        assert_eq!(res[0].name, "WIIU (E:)");
        assert!(res[0].is_sd_bus);

        let mixed = json!([
            {
                "DriveLetter": "C",
                "Label": "Windows",
                "FileSystem": "NTFS",
                "BusType": "NVMe",
                "Size": 500000000000u64,
                "SizeRemaining": 100000000000u64,
                "IsReadOnly": false
            },
            {
                "DriveLetter": "V",
                "Label": "VirtualDisk",
                "FileSystem": "NTFS",
                "BusType": "File Backed Virtual",
                "Size": 10000000000u64,
                "SizeRemaining": 5000000000u64,
                "IsReadOnly": false,
                "DriveType": 2
            },
            {
                "DriveLetter": "F",
                "Label": "USB_CARD",
                "FileSystem": "FAT32",
                "BusType": "USB",
                "Size": 32000000000u64,
                "SizeRemaining": 20000000000u64,
                "IsReadOnly": false,
                "DriveType": 2
            }
        ]);
        let res2 = parse_windows_drives_json(&mixed);
        assert_eq!(res2.len(), 1);
        assert_eq!(res2[0].mount_path, "F:\\");

        let sys_flagged = json!([
            {
                "DriveLetter": "D",
                "Label": "SystemOnUsb",
                "FileSystem": "NTFS",
                "BusType": "USB",
                "Size": 100000000000u64,
                "SizeRemaining": 50000000000u64,
                "IsReadOnly": false,
                "IsSystemDrive": true,
                "DriveType": 2
            },
            {
                "DriveLetter": "G",
                "Label": "LockedSD",
                "FileSystem": "FAT32",
                "BusType": "SD",
                "Size": 32000000000u64,
                "SizeRemaining": 16000000000u64,
                "IsReadOnly": true,
                "IsSystemDrive": false,
                "DriveType": 2
            }
        ]);
        assert!(parse_windows_drives_json(&sys_flagged).is_empty());
    }

    #[test]
    fn linux_mount_and_emmc_boot_filters_work() {
        assert!(is_banned_mount_path("/home"));
        assert!(is_banned_mount_path("/var/log"));
        assert!(is_banned_mount_path("/usr/local"));
        assert!(is_banned_mount_path("/nix/store"));
        assert!(!is_banned_mount_path("/home/deck/sd"));
        assert!(!is_banned_mount_path("/media/user/WIIU"));
        assert!(!is_banned_mount_path("/run/media/deck/SDCARD"));

        assert!(is_excluded_linux_dev_name("mmcblk0boot0"));
        assert!(is_excluded_linux_dev_name("mmcblk1rpmb"));
        assert!(is_excluded_linux_dev_name("zram0"));
        assert!(!is_excluded_linux_dev_name("mmcblk0p1"));
        assert!(!is_excluded_linux_dev_name("sda1"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_live_list_drives_never_returns_kraken_or_dmg() {
        let drives = list_drives();
        println!("live macOS list_drives() => {drives:?}");
        for d in &drives {
            assert!(
                !d.name.to_ascii_lowercase().contains("kraken"),
                "Kraken Disk must never be listed: {d:?}"
            );
            assert!(
                !is_virtual_or_network_fs(&d.fs_type),
                "Virtual/network FS must never be listed: {d:?}"
            );
        }
    }
}
