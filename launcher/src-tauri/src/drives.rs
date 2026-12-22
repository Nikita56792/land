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
    #[serde(default)]
    pub has_existing_acnh_install: bool,
    #[serde(default)]
    pub existing_acnh_bytes: u64,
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
    if trimmed.is_empty() {
        return true;
    }
    let normalized = trimmed.trim_end_matches('/');
    if normalized.is_empty()
        || trimmed == "[SWAP]"
        || normalized == "/System"
        || trimmed.starts_with("/System/")
        || normalized == "/private"
        || trimmed.starts_with("/private/")
        || trimmed.starts_with("/dev")
        || trimmed.starts_with("/proc")
        || trimmed.starts_with("/sys")
        || normalized == "/boot"
        || trimmed.starts_with("/boot/")
        || normalized == "/efi"
        || trimmed.starts_with("/efi/")
        || matches!(
            normalized,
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

#[cfg(any(target_os = "macos", test))]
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

    let free_bytes = json_as_u64(info.get("VolumeFreeSpace"))
        .or_else(|| {
            let free = json_as_u64(info.get("FreeSpace"));
            let apfs_free = json_as_u64(info.get("APFSContainerFree"));
            match (free, apfs_free) {
                (Some(0), Some(af)) if af > 0 => Some(af),
                (Some(f), _) => Some(f),
                (None, af) => af,
            }
        })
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
    parse_lsblk_json_with_mmc_type(json_val, read_linux_mmc_device_type)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_lsblk_json_with_mmc_type<F>(
    json_val: &Value,
    mmc_type_lookup: F,
) -> Vec<ParsedDriveCandidate>
where
    F: Fn(&str) -> Option<String>,
{
    let mut out = Vec::new();
    let Some(devices) = json_val.get("blockdevices").and_then(Value::as_array) else {
        return out;
    };

    for dev in devices {
        let top_name = json_as_nonempty_str(dev.get("name")).unwrap_or_default();
        walk_lsblk_node(
            dev,
            &top_name,
            false,
            false,
            None,
            None,
            &mmc_type_lookup,
            &mut out,
        );
    }

    out
}

#[cfg(any(target_os = "linux", test))]
fn read_linux_mmc_device_type(block_dev: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if block_dev.is_empty() {
            return None;
        }
        std::fs::read_to_string(format!("/sys/block/{block_dev}/device/type"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = block_dev;
        None
    }
}

#[cfg(any(target_os = "linux", test))]
fn is_linux_mmc_sd_card<F>(top_name: &str, name: &str, mmc_type_lookup: &F) -> bool
where
    F: Fn(&str) -> Option<String>,
{
    let raw = if !top_name.is_empty() { top_name } else { name };
    let parent = linux_parent_block_name(raw);
    if parent.is_empty() {
        return false;
    }
    mmc_type_lookup(&parent).is_some_and(|t| t.trim().eq_ignore_ascii_case("SD"))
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
#[allow(clippy::too_many_arguments)]
fn walk_lsblk_node<F>(
    node: &Value,
    top_name: &str,
    parent_rm: bool,
    parent_hotplug: bool,
    parent_tran: Option<&str>,
    parent_model: Option<&str>,
    mmc_type_lookup: &F,
    out: &mut Vec<ParsedDriveCandidate>,
) where
    F: Fn(&str) -> Option<String>,
{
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
                let is_usb_or_sd_tran = matches!(tran_lower.as_str(), "usb" | "sd");
                let is_mmc = tran_lower == "mmc"
                    || top_name.starts_with("mmcblk")
                    || name.starts_with("mmcblk");
                // Do not accept internal non-removable eMMC (rm=false && hotplug=false)
                // unless `/sys/block/<dev>/device/type` explicitly reports "SD".
                let is_mmc_sd =
                    is_mmc && is_linux_mmc_sd_card(top_name, &name, mmc_type_lookup);

                if effective_rm || effective_hotplug || is_usb_or_sd_tran || is_mmc_sd {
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
                mmc_type_lookup,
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
        let has_install_dir = mount.join("install").is_dir() || mount.join("Install").is_dir();
        let (has_existing_acnh_install, existing_acnh_bytes) = if has_install_dir {
            probe_existing_acnh_install(mount)
        } else {
            (false, 0)
        };
        let is_likely_wiiu_sd =
            is_likely_wiiu_sd_drive(&fs_type, has_wiiu_apps, has_install_dir, cand.is_sd_bus);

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
            has_existing_acnh_install,
            existing_acnh_bytes,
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

pub(crate) fn probe_existing_acnh_install(mount: &Path) -> (bool, u64) {
    let candidates = [
        mount.join("install").join("ACNH_WiiU_WUP"),
        mount.join("Install").join("ACNH_WiiU_WUP"),
        mount.join("install").join("ACNH_WiiU_WUP_NoLog"),
        mount.join("Install").join("ACNH_WiiU_WUP_NoLog"),
    ];
    for dir in candidates {
        if !dir.is_dir() {
            continue;
        }
        let mut total: u64 = 0;
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        total = total.saturating_add(meta.len());
                    }
                }
            }
        }
        if total > 0 {
            return (true, total);
        }
    }
    (false, 0)
}

pub(crate) fn is_likely_wiiu_sd_drive(
    fs_type: &str,
    has_wiiu_apps: bool,
    has_install_dir: bool,
    is_sd_bus: bool,
) -> bool {
    let fs_lower = fs_type.to_ascii_lowercase();
    let is_exfat = fs_lower.contains("exfat");
    let is_fat = !is_exfat && (fs_lower.contains("fat") || fs_lower.contains("msdos"));
    !is_exfat && (has_wiiu_apps || has_install_dir || is_fat || is_sd_bus)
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
        if disk.is_read_only() {
            continue;
        }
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
        if dev_base.is_empty() || is_excluded_linux_dev_name(&dev_base) {
            continue;
        }

        let parent_block = linux_parent_block_name(&dev_base);
        if parent_block.is_empty() {
            continue;
        }

        // Reject read-only block devices / partitions (e.g. write-protected SD switch).
        let parent_ro = std::fs::read_to_string(format!("/sys/block/{parent_block}/ro"))
            .ok()
            .is_some_and(|s| s.trim() != "0");
        let part_ro = (dev_base != parent_block)
            && std::fs::read_to_string(format!("/sys/block/{parent_block}/{dev_base}/ro"))
                .ok()
                .is_some_and(|s| s.trim() != "0");
        if parent_ro || part_ro {
            continue;
        }

        let is_mmc = parent_block.starts_with("mmcblk");
        // Do not accept internal non-removable eMMC unless `/sys/block/<dev>/device/type` reads "SD".
        let is_mmc_sd = is_mmc
            && read_linux_mmc_device_type(&parent_block)
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("SD"));
        let sysfs_rm = std::fs::read_to_string(format!("/sys/block/{parent_block}/removable"))
            .ok()
            .map(|s| s.trim() == "1")
            .unwrap_or(false);

        if !(disk.is_removable() || sysfs_rm || is_mmc_sd) {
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

#[cfg(any(target_os = "linux", test))]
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

#[cfg(any(target_os = "windows", test))]
pub(crate) fn parse_windows_system_drive_letter(raw: Option<&str>) -> char {
    raw.and_then(|s| {
        let trimmed = s.trim();
        let stripped = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
        stripped
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_uppercase())
    })
    .unwrap_or('C')
}

#[cfg(target_os = "windows")]
fn windows_system_drive_letter() -> char {
    let val = std::env::var("SystemDrive").ok();
    parse_windows_system_drive_letter(val.as_deref())
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn windows_powershell_path_from_sysroot(sys_root: Option<&std::ffi::OsStr>) -> PathBuf {
    if let Some(root) = sys_root.filter(|v| !v.is_empty()) {
        return PathBuf::from(root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
    }
    PathBuf::from("powershell")
}

#[cfg(target_os = "windows")]
fn resolve_windows_powershell_path() -> PathBuf {
    let sys_root = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR"));
    let candidate = windows_powershell_path_from_sysroot(sys_root.as_deref());
    if candidate.is_file() {
        candidate
    } else {
        PathBuf::from("powershell")
    }
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn extract_windows_drive_letter(mount_path: &str) -> Result<char, String> {
    let trimmed = mount_path.trim();
    if trimmed.is_empty() {
        return Err("Drive path is empty".to_string());
    }
    if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case(r"\\?\UNC\") {
        return Err(format!("Cannot eject network path: {mount_path}"));
    }
    let stripped = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix(r"\\.\"))
        .unwrap_or(trimmed);

    if stripped.starts_with('\\') || stripped.starts_with('/') {
        return Err(format!("Invalid drive letter: {mount_path}"));
    }

    let bytes = stripped.as_bytes();
    let Some(&first) = bytes.first() else {
        return Err(format!("Invalid drive letter: {mount_path}"));
    };
    if !first.is_ascii_alphabetic() {
        return Err(format!("Invalid drive letter: {mount_path}"));
    }
    if bytes.len() >= 2 && bytes[1] != b':' {
        return Err(format!("Invalid drive letter: {mount_path}"));
    }
    if bytes.len() > 2 && !stripped[2..].chars().all(|c| c == '\\' || c == '/') {
        return Err(format!(
            "Refusing to eject non-root drive path: {mount_path}"
        ));
    }

    Ok((first as char).to_ascii_uppercase())
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn format_windows_long_path(raw: &str) -> String {
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") {
        return raw.to_string();
    }
    // Win32 MAX_PATH is 260 UTF-16 code units (248 for directory APIs).
    if raw.encode_utf16().count() < 248 {
        return raw.to_string();
    }

    let replaced = raw.replace('/', "\\");

    if let Some(unc_rest) = replaced.strip_prefix(r"\\") {
        let mut parts = unc_rest.split('\\').filter(|s| !s.is_empty());
        let Some(server) = parts.next() else {
            return raw.to_string();
        };
        let Some(share) = parts.next() else {
            return raw.to_string();
        };
        let mut norm: Vec<&str> = Vec::new();
        for seg in parts {
            match seg {
                "." => {}
                ".." => {
                    norm.pop();
                }
                other => norm.push(other),
            }
        }
        let mut out = format!(r"\\?\UNC\{server}\{share}");
        for seg in norm {
            out.push('\\');
            out.push_str(seg);
        }
        if replaced.ends_with('\\') && !out.ends_with('\\') {
            out.push('\\');
        }
        return out;
    }

    let bytes = replaced.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        let mut norm: Vec<&str> = Vec::new();
        for seg in replaced[3..].split('\\').filter(|s| !s.is_empty()) {
            match seg {
                "." => {}
                ".." => {
                    norm.pop();
                }
                other => norm.push(other),
            }
        }
        let mut out = format!(r"\\?\{drive}:\");
        out.push_str(&norm.join("\\"));
        if replaced.ends_with('\\') && !out.ends_with('\\') {
            out.push('\\');
        }
        return out;
    }

    raw.to_string()
}

#[cfg(target_os = "windows")]
fn discover_platform_drives() -> Vec<ParsedDriveCandidate> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8;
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

    let ps_exe = resolve_windows_powershell_path();
    if let Ok(out) = Command::new(&ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            let stdout_str = String::from_utf8_lossy(&out.stdout);
            let trimmed = stdout_str.trim().trim_start_matches('\u{feff}').trim();
            if !trimmed.is_empty() {
                if let Ok(json_val) = serde_json::from_str::<Value>(trimmed) {
                    return parse_windows_drives_json(&json_val);
                }
            }
        }
    }

    // Strict fallback to sysinfo removable non-system drives if PowerShell is unavailable
    let sys_letter = windows_system_drive_letter();
    let disks = Disks::new_with_refreshed_list();
    let mut candidates = Vec::new();
    for disk in disks.list() {
        if !disk.is_removable() || disk.is_read_only() {
            continue;
        }
        let mount_str = disk.mount_point().to_string_lossy().to_string();
        if mount_str.is_empty() {
            continue;
        }
        if extract_windows_drive_letter(&mount_str).ok() == Some(sys_letter) {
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

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }

    let abs_path: PathBuf = if path.is_relative() {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let extended_path: PathBuf = match abs_path.to_str() {
        Some(s) => PathBuf::from(format_windows_long_path(s)),
        None => abs_path,
    };
    let dir_path = if extended_path.is_file() {
        extended_path.parent().unwrap_or(&extended_path)
    } else {
        &extended_path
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

fn closest_existing_ancestor(path: &Path) -> PathBuf {
    let mut existing: PathBuf = path.to_path_buf();
    #[cfg(target_os = "windows")]
    if let Some(s) = existing.to_str() {
        let formatted = format_windows_long_path(s);
        if formatted != s {
            existing = PathBuf::from(formatted);
        }
    }
    while !existing.exists() {
        if !existing.pop() {
            break;
        }
    }
    if existing.as_os_str().is_empty() {
        existing = PathBuf::from(".");
    }
    existing
}

fn resolve_existing_path(path: &Path) -> PathBuf {
    let existing = closest_existing_ancestor(path);
    strip_windows_verbatim_prefix(std::fs::canonicalize(&existing).unwrap_or(existing))
}

#[cfg(any(target_os = "windows", test))]
fn windows_mount_match_depth(resolved: &str, mount: &str) -> Option<usize> {
    let norm = |s: &str| -> Vec<String> {
        let stripped = s
            .trim()
            .strip_prefix(r"\\?\")
            .unwrap_or(s.trim());
        stripped
            .split(['\\', '/'])
            .filter(|seg| !seg.is_empty())
            .map(|seg| seg.to_ascii_lowercase())
            .collect()
    };
    let res_parts = norm(resolved);
    let mnt_parts = norm(mount);
    if mnt_parts.is_empty() || res_parts.len() < mnt_parts.len() {
        return None;
    }
    if res_parts[..mnt_parts.len()] == mnt_parts[..] {
        Some(mnt_parts.len())
    } else {
        None
    }
}

pub(crate) fn select_best_filesystem<'a, I>(resolved: &Path, mounts: I) -> Option<String>
where
    I: IntoIterator<Item = (&'a Path, &'a str)>,
{
    let mut best: Option<((usize, bool), String)> = None;

    for (mount, raw_fs) in mounts {
        let fs = raw_fs.trim();
        if fs.is_empty() || mount.as_os_str().is_empty() {
            continue;
        }

        #[cfg(target_os = "windows")]
        let matched_depth = windows_mount_match_depth(
            &resolved.to_string_lossy(),
            &mount.to_string_lossy(),
        );
        #[cfg(not(target_os = "windows"))]
        let matched_depth = if resolved.starts_with(mount) {
            Some(mount.components().count())
        } else {
            None
        };

        if let Some(depth) = matched_depth {
            let rank = (depth, !is_virtual_or_network_fs(fs));
            if best.as_ref().is_none_or(|(best_rank, _)| rank > *best_rank) {
                best = Some((rank, fs.to_string()));
            }
        }
    }

    best.map(|(_, fs)| fs)
}

/// Finds the filesystem name hosting `path` (or its closest existing ancestor)
/// using `sysinfo::Disks` longest mountpoint match.
pub fn filesystem_for_path(path: &Path) -> Option<String> {
    let resolved = resolve_existing_path(path);
    let disks = Disks::new_with_refreshed_list();
    let mounts: Vec<(PathBuf, String)> = disks
        .list()
        .iter()
        .filter_map(|disk| {
            let mount = disk.mount_point();
            if mount.as_os_str().is_empty() {
                return None;
            }
            let fs = disk.file_system().to_string_lossy().trim().to_string();
            if fs.is_empty() {
                return None;
            }
            let mount_resolved = strip_windows_verbatim_prefix(
                std::fs::canonicalize(mount).unwrap_or_else(|_| mount.to_path_buf()),
            );
            Some((mount_resolved, fs))
        })
        .collect();

    select_best_filesystem(
        &resolved,
        mounts.iter().map(|(m, fs)| (m.as_path(), fs.as_str())),
    )
}

/// Finds available free bytes on the filesystem hosting `path` (or its closest existing ancestor).
pub fn available_space_for_path(path: &Path) -> Option<u64> {
    let existing = closest_existing_ancestor(path);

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
        #[cfg(target_os = "windows")]
        let matched = windows_mount_match_depth(
            &resolved.to_string_lossy(),
            &mount_resolved.to_string_lossy(),
        );
        #[cfg(not(target_os = "windows"))]
        let matched = if resolved.starts_with(&mount_resolved) {
            Some(mount_resolved.components().count())
        } else {
            None
        };
        if let Some(depth) = matched {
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

    #[cfg(not(target_os = "windows"))]
    if is_banned_mount_path(trimmed) {
        return Err(format!(
            "Refusing to eject system or protected mount path: {trimmed}"
        ));
    }

    #[cfg(target_os = "windows")]
    let win_sys_letter = {
        let letter = extract_windows_drive_letter(trimmed)?;
        let sys_letter = windows_system_drive_letter();
        if letter == sys_letter {
            return Err(format!("Refusing to eject system drive {letter}:"));
        }
        sys_letter
    };

    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(format!("Mount point not found: {trimmed}"));
    }

    if let Ok(canon) = std::fs::canonicalize(path) {
        let canon_clean = strip_windows_verbatim_prefix(canon);
        let canon_str = canon_clean.to_string_lossy();
        #[cfg(not(target_os = "windows"))]
        if is_banned_mount_path(&canon_str) {
            return Err(format!(
                "Refusing to eject system or protected mount path: {trimmed}"
            ));
        }
        #[cfg(target_os = "windows")]
        if let Ok(canon_letter) = extract_windows_drive_letter(&canon_str) {
            if canon_letter == win_sys_letter {
                return Err(format!("Refusing to eject system drive {canon_letter}:"));
            }
        }
    }

    eject_drive_os(trimmed).await?;
    let label = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| trimmed.to_string());
    Ok(label)
}

// ============================================================================
// Shared SD / External Drive Hygiene & Durability Helpers
// ============================================================================

#[cfg(target_os = "macos")]
fn scrub_macos_junk_tree(dir: &Path) {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_lossy = name.to_string_lossy();
            let is_junk = name_lossy == ".DS_Store" || name_lossy.starts_with("._");
            let entry_path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if is_junk {
                if ft.is_dir() {
                    let _ = std::fs::remove_dir_all(&entry_path);
                } else {
                    let _ = std::fs::remove_file(&entry_path);
                }
            } else if ft.is_dir() {
                // `DirEntry::file_type().is_dir()` is false for symlinks, so symlinks are never traversed.
                stack.push(entry_path);
            }
        }
    }
}

/// Best-effort cleanup of macOS AppleDouble (`._*`) and `.DS_Store` metadata junk on
/// external FAT32 SD/USB paths so Wii U (WUP Installer GX2 / Aroma) never sees stray files.
/// No-op on non-macOS platforms.
pub fn scrub_macos_junk_on_path(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::OsString;
        use std::process::{Command, Stdio};

        let is_dir = path.is_dir();
        if is_dir {
            scrub_macos_junk_tree(path);
        }

        if let Some(file_name) = path.file_name() {
            let mut apple_double = OsString::from("._");
            apple_double.push(file_name);
            let sibling = match path.parent() {
                Some(parent) if !parent.as_os_str().is_empty() => parent.join(&apple_double),
                _ => PathBuf::from(&apple_double),
            };
            if std::fs::symlink_metadata(&sibling).is_ok() {
                let _ = std::fs::remove_file(&sibling);
            }
        }

        if is_dir {
            let ran = Command::new("/usr/sbin/dot_clean")
                .args(["-m"])
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if ran.is_err() {
                let _ = Command::new("dot_clean")
                    .args(["-m"])
                    .arg(path)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
    }
}

/// Best-effort directory `fsync` (`sync_all`) for durability after atomic renames or writes
/// on POSIX / FAT32 filesystems. No-op on non-Unix platforms.
pub fn sync_parent_dir(path: &Path) {
    #[cfg(unix)]
    {
        if path.is_dir() {
            if let Ok(dir_file) = std::fs::File::open(path) {
                let _ = dir_file.sync_all();
            }
        }
        if let Some(parent) = path.parent() {
            let dir_to_sync = if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            };
            if let Ok(dir_file) = std::fs::File::open(dir_to_sync) {
                let _ = dir_file.sync_all();
            }
        }
    }

    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[cfg(target_os = "macos")]
fn disable_os_read_cache(file: &std::fs::File) {
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;

    const F_NOCACHE: c_int = 48;
    extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }
    // Best-effort hint to bypass macOS unified buffer cache on external SD/USB drives.
    // Ignore errors on filesystems that do not support F_NOCACHE.
    unsafe {
        let _ = fcntl(file.as_raw_fd(), F_NOCACHE, 1 as c_int);
    }
}

#[cfg(target_os = "linux")]
fn disable_os_read_cache(file: &std::fs::File) {
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;

    const POSIX_FADV_DONTNEED: c_int = 4;
    extern "C" {
        fn posix_fadvise(fd: c_int, offset: isize, len: isize, advice: c_int) -> c_int;
    }
    // Best-effort hint on Linux to advise kernel not to retain multi-GB verification reads
    // in the page cache and to read fresh from external SD/USB media.
    unsafe {
        let _ = posix_fadvise(file.as_raw_fd(), 0, 0, POSIX_FADV_DONTNEED);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn disable_os_read_cache(_file: &std::fs::File) {}

/// Opens `path` read-only and applies platform best-effort hints to bypass the OS read cache
/// (`F_NOCACHE` on macOS, `POSIX_FADV_DONTNEED` on Linux; plain `File::open` on Windows to
/// avoid `FILE_FLAG_NO_BUFFERING` sector-alignment requirements).
pub fn open_file_uncached_readonly(path: &Path) -> std::io::Result<std::fs::File> {
    let file = std::fs::File::open(path)?;
    disable_os_read_cache(&file);
    Ok(file)
}

#[cfg(target_os = "macos")]
async fn eject_drive_os(mount_path: &str) -> Result<(), String> {
    let mount_buf = PathBuf::from(mount_path);
    let _ = tokio::task::spawn_blocking(move || {
        let mut seen: HashSet<PathBuf> = HashSet::new();
        for candidate in [
            mount_buf.join("install"),
            mount_buf.join("Install"),
            mount_buf.join("wiiu").join("apps"),
        ] {
            if candidate.is_dir() {
                let key = std::fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
                if seen.insert(key) {
                    scrub_macos_junk_on_path(&candidate);
                }
            }
        }
    })
    .await;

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

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_findmnt_source(stdout: &str) -> Option<String> {
    let first_line = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    let stripped = match first_line.find('[') {
        Some(idx) if first_line.ends_with(']') => first_line[..idx].trim(),
        _ => first_line,
    };
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

#[cfg(target_os = "linux")]
async fn eject_drive_os(mount_path: &str) -> Result<(), String> {
    let trimmed_mount = mount_path.trim_end_matches('/');
    let target_mount = if trimmed_mount.is_empty() {
        mount_path
    } else {
        trimmed_mount
    };

    match tokio::process::Command::new("findmnt")
        .args(["-n", "-f", "-o", "SOURCE", "--mountpoint", target_mount])
        .output()
        .await
    {
        Ok(findmnt) => {
            if !findmnt.status.success() {
                let stderr = String::from_utf8_lossy(&findmnt.stderr).trim().to_string();
                let detail = if stderr.is_empty() {
                    format!("Mount point is not currently mounted: {target_mount}")
                } else {
                    format!("Failed to locate device for {target_mount}: {stderr}")
                };
                return Err(detail);
            }

            let stdout = String::from_utf8_lossy(&findmnt.stdout);
            let Some(dev) = parse_findmnt_source(&stdout) else {
                return Err(format!(
                    "Could not determine block device for mount point: {target_mount}"
                ));
            };

            match tokio::process::Command::new("udisksctl")
                .args(["unmount", "--no-user-interaction", "-b", &dev])
                .output()
                .await
            {
                Ok(unmount) => {
                    if unmount.status.success() {
                        let _ = tokio::process::Command::new("udisksctl")
                            .args(["power-off", "--no-user-interaction", "-b", &dev])
                            .output()
                            .await;
                        return Ok(());
                    }
                    let stderr = String::from_utf8_lossy(&unmount.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&unmount.stdout).trim().to_string();
                    let detail = if !stderr.is_empty() {
                        stderr
                    } else if !stdout.is_empty() {
                        stdout
                    } else {
                        format!("udisksctl exited with status {}", unmount.status)
                    };
                    return Err(format!("Failed to eject drive: {detail}"));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    // Fall through to `umount` only when `udisksctl` is not installed.
                }
                Err(e) => {
                    return Err(format!("Failed to run udisksctl: {e}"));
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Fall through to `umount` if `findmnt` is not installed.
        }
        Err(e) => {
            return Err(format!("Failed to run findmnt: {e}"));
        }
    }

    let output = tokio::process::Command::new("umount")
        .arg(target_mount)
        .output()
        .await
        .map_err(|e| format!("Failed to run umount: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("umount exited with status {}", output.status)
        };
        Err(format!("Failed to eject drive: {detail}"))
    }
}

#[cfg(target_os = "windows")]
fn windows_eject_volume(letter: char) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::time::Duration;

    type Handle = *mut c_void;
    const INVALID_HANDLE_VALUE: Handle = (-1isize) as Handle;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;

    const FSCTL_LOCK_VOLUME: u32 = 0x0009_0018;
    const FSCTL_UNLOCK_VOLUME: u32 = 0x0009_001C;
    const FSCTL_DISMOUNT_VOLUME: u32 = 0x0009_0020;
    const IOCTL_STORAGE_MEDIA_REMOVAL: u32 = 0x002D_4804;
    const IOCTL_STORAGE_EJECT_MEDIA: u32 = 0x002D_4808;

    const ERROR_INVALID_FUNCTION: i32 = 1;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_NOT_SUPPORTED: i32 = 50;

    #[repr(C)]
    struct PreventMediaRemoval {
        prevent_media_removal: u8,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: u32,
            dw_share_mode: u32,
            lp_security_attributes: *mut c_void,
            dw_creation_disposition: u32,
            dw_flags_and_attributes: u32,
            h_template_file: Handle,
        ) -> Handle;

        fn DeviceIoControl(
            h_device: Handle,
            dw_io_control_code: u32,
            lp_in_buffer: *const c_void,
            n_in_buffer_size: u32,
            lp_out_buffer: *mut c_void,
            n_out_buffer_size: u32,
            lp_bytes_returned: *mut u32,
            lp_overlapped: *mut c_void,
        ) -> i32;

        fn CloseHandle(h_object: Handle) -> i32;
    }

    struct WinHandle(Handle);
    impl Drop for WinHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: `self.0` is a valid Win32 handle owned exclusively by this guard.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    let volume_path = format!(r"\\.\{letter}:");
    let wide: Vec<u16> = std::ffi::OsStr::new(&volume_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let open_volume = |access: u32| -> Result<WinHandle, std::io::Error> {
        // SAFETY: `wide` is NUL-terminated UTF-16 and optional pointers are null.
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null_mut(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(WinHandle(h))
        }
    };

    let handle = match open_volume(GENERIC_READ | GENERIC_WRITE) {
        Ok(h) => h,
        Err(err) if err.raw_os_error() == Some(ERROR_ACCESS_DENIED) => open_volume(GENERIC_READ)
            .map_err(|e| format!("Failed to open drive {letter}: for eject: {e}"))?,
        Err(err) => {
            return Err(format!("Failed to open drive {letter}: for eject: {err}"));
        }
    };

    // 1. Lock the volume (brief retries for transient Explorer/antivirus handles).
    let mut bytes_returned: u32 = 0;
    let mut locked = false;
    let mut last_lock_err: Option<std::io::Error> = None;
    for attempt in 0..5 {
        // SAFETY: `handle.0` is valid and `bytes_returned` is a valid writable `u32`.
        let ok = unsafe {
            DeviceIoControl(
                handle.0,
                FSCTL_LOCK_VOLUME,
                ptr::null(),
                0,
                ptr::null_mut(),
                0,
                &mut bytes_returned,
                ptr::null_mut(),
            )
        };
        if ok != 0 {
            locked = true;
            break;
        }
        last_lock_err = Some(std::io::Error::last_os_error());
        if attempt < 4 {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    if !locked {
        let err = last_lock_err.unwrap_or_else(std::io::Error::last_os_error);
        return Err(format!(
            "Failed to lock drive {letter}: (files may still be open on the drive): {err}"
        ));
    }

    // 2. Dismount the volume to flush buffers and invalidate open metadata handles.
    // SAFETY: `handle.0` is valid and `bytes_returned` is a valid writable `u32`.
    let dismounted = unsafe {
        DeviceIoControl(
            handle.0,
            FSCTL_DISMOUNT_VOLUME,
            ptr::null(),
            0,
            ptr::null_mut(),
            0,
            &mut bytes_returned,
            ptr::null_mut(),
        )
    };
    if dismounted == 0 {
        let err = std::io::Error::last_os_error();
        // Best-effort unlock before closing the handle.
        unsafe {
            let _ = DeviceIoControl(
                handle.0,
                FSCTL_UNLOCK_VOLUME,
                ptr::null(),
                0,
                ptr::null_mut(),
                0,
                &mut bytes_returned,
                ptr::null_mut(),
            );
        }
        return Err(format!("Failed to dismount drive {letter}: ({err})"));
    }

    // 3. Best-effort allow media removal (ignored if device does not support SCSI prevent/allow).
    let allow_removal = PreventMediaRemoval {
        prevent_media_removal: 0,
    };
    // SAFETY: `allow_removal` is a 1-byte `#[repr(C)]` struct matching `PREVENT_MEDIA_REMOVAL`.
    unsafe {
        let _ = DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_MEDIA_REMOVAL,
            (&allow_removal as *const PreventMediaRemoval).cast::<c_void>(),
            std::mem::size_of::<PreventMediaRemoval>() as u32,
            ptr::null_mut(),
            0,
            &mut bytes_returned,
            ptr::null_mut(),
        );
    }

    // 4. Eject removable media.
    // SAFETY: `handle.0` is valid and `bytes_returned` is a valid writable `u32`.
    let ejected = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_EJECT_MEDIA,
            ptr::null(),
            0,
            ptr::null_mut(),
            0,
            &mut bytes_returned,
            ptr::null_mut(),
        )
    };
    if ejected == 0 {
        let err = std::io::Error::last_os_error();
        let code = err.raw_os_error();
        if code != Some(ERROR_INVALID_FUNCTION) && code != Some(ERROR_NOT_SUPPORTED) {
            return Err(format!("Failed to eject drive {letter}: ({err})"));
        }
    }

    Ok(())
}

#[cfg(target_os = "windows")]
async fn eject_drive_os(mount_path: &str) -> Result<(), String> {
    let letter = extract_windows_drive_letter(mount_path)?;
    tokio::task::spawn_blocking(move || windows_eject_volume(letter))
        .await
        .map_err(|e| format!("Eject task failed: {e}"))?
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
        assert!(is_banned_mount_path("/home/"));
        assert!(is_banned_mount_path("/boot"));
        assert!(is_banned_mount_path("/boot/"));
        assert!(is_banned_mount_path("/efi"));
        assert!(is_banned_mount_path("/efi/"));
        assert!(is_banned_mount_path("/efi/EFI/Boot"));
        assert!(is_banned_mount_path("/"));
        assert!(is_banned_mount_path("///"));
        assert!(is_banned_mount_path("/var/log"));
        assert!(is_banned_mount_path("/usr/local"));
        assert!(is_banned_mount_path("/nix/store"));
        assert!(!is_banned_mount_path("/home/deck/sd"));
        assert!(!is_banned_mount_path("/media/user/WIIU"));
        assert!(!is_banned_mount_path("/run/media/deck/SDCARD"));
        assert!(!is_banned_mount_path("/Volumes/EFI_SD"));

        assert!(is_excluded_linux_dev_name("mmcblk0boot0"));
        assert!(is_excluded_linux_dev_name("mmcblk1rpmb"));
        assert!(is_excluded_linux_dev_name("zram0"));
        assert!(!is_excluded_linux_dev_name("mmcblk0p1"));
        assert!(!is_excluded_linux_dev_name("sda1"));

        assert_eq!(linux_parent_block_name("mmcblk0p1"), "mmcblk0");
        assert_eq!(linux_parent_block_name("mmcblk0"), "mmcblk0");
        assert_eq!(linux_parent_block_name("nvme0n1p2"), "nvme0n1");
        assert_eq!(linux_parent_block_name("sdb1"), "sdb");
    }

    #[test]
    fn linux_rejects_internal_non_removable_emmc_unless_sd_type() {
        let emmc_json = json!({
            "blockdevices": [
                {
                    "name": "mmcblk0",
                    "rm": false,
                    "hotplug": false,
                    "tran": "mmc",
                    "type": "disk",
                    "ro": false,
                    "mountpoint": null,
                    "fstype": null,
                    "label": null,
                    "model": "DA4064",
                    "size": 62537072640u64,
                    "children": [
                        {
                            "name": "mmcblk0p1",
                            "rm": false,
                            "hotplug": false,
                            "tran": null,
                            "type": "part",
                            "ro": false,
                            "mountpoint": "/mnt/internal_emmc",
                            "fstype": "ext4",
                            "label": "EMMC_DATA",
                            "size": 60000000000u64
                        }
                    ]
                },
                {
                    "name": "mmcblk1",
                    "rm": false,
                    "hotplug": false,
                    "tran": null,
                    "type": "disk",
                    "ro": false,
                    "mountpoint": null,
                    "fstype": null,
                    "label": null,
                    "model": "SDXC",
                    "size": 63864569856u64,
                    "children": [
                        {
                            "name": "mmcblk1p1",
                            "rm": false,
                            "hotplug": false,
                            "tran": null,
                            "type": "part",
                            "ro": false,
                            "mountpoint": "/run/media/deck/WIIU",
                            "fstype": "vfat",
                            "label": "WIIU",
                            "size": 63860000000u64
                        }
                    ]
                }
            ]
        });

        // Without sysfs SD type, neither non-removable mmcblk device is accepted.
        let none_parsed = parse_lsblk_json_with_mmc_type(&emmc_json, |_| None);
        assert!(none_parsed.is_empty());

        // Internal eMMC reports "MMC" (rejected); SDHCI SD card reports "SD" (accepted).
        let mixed_parsed = parse_lsblk_json_with_mmc_type(&emmc_json, |dev| match dev {
            "mmcblk0" => Some("MMC".to_string()),
            "mmcblk1" => Some("SD".to_string()),
            _ => None,
        });
        assert_eq!(mixed_parsed.len(), 1);
        assert_eq!(mixed_parsed[0].mount_path, "/run/media/deck/WIIU");
        assert!(mixed_parsed[0].is_sd_bus);
    }

    #[test]
    fn linux_parse_findmnt_source_strips_btrfs_subvol() {
        assert_eq!(
            parse_findmnt_source("/dev/sdb1\n"),
            Some("/dev/sdb1".to_string())
        );
        assert_eq!(
            parse_findmnt_source("/dev/sdX1[/@subvol]\n"),
            Some("/dev/sdX1".to_string())
        );
        assert_eq!(
            parse_findmnt_source("  /dev/mmcblk0p1[/home/wiiu]\n/dev/other\n"),
            Some("/dev/mmcblk0p1".to_string())
        );
        assert_eq!(parse_findmnt_source(""), None);
        assert_eq!(parse_findmnt_source("[/@subvol]"), None);
    }

    #[test]
    fn macos_diskutil_prefers_volume_free_space_before_free_space() {
        let fat_sd = json!({
            "DeviceIdentifier": "disk4s1",
            "VolumeName": "WIIU_SD",
            "MountPoint": "/Volumes/WIIU_SD",
            "Internal": false,
            "VirtualOrPhysical": "Physical",
            "BusProtocol": "Secure Digital",
            "WritableMedia": true,
            "WritableVolume": true,
            "FilesystemType": "msdos",
            "TotalSize": 63_864_569_856u64,
            "VolumeFreeSpace": 12_345_678_900u64,
            "FreeSpace": 99_999_999_999u64
        });
        let parsed = evaluate_macos_diskutil_info(&fat_sd).unwrap();
        assert_eq!(parsed.free_bytes, 12_345_678_900u64);

        let full_sd = json!({
            "DeviceIdentifier": "disk4s1",
            "VolumeName": "FULL_SD",
            "MountPoint": "/Volumes/FULL_SD",
            "Internal": false,
            "VirtualOrPhysical": "Physical",
            "BusProtocol": "Secure Digital",
            "WritableMedia": true,
            "WritableVolume": true,
            "FilesystemType": "msdos",
            "TotalSize": 32_000_000_000u64,
            "VolumeFreeSpace": 0u64,
            "FreeSpace": 4096u64
        });
        assert_eq!(evaluate_macos_diskutil_info(&full_sd).unwrap().free_bytes, 0);

        let ext_apfs = json!({
            "DeviceIdentifier": "disk5s1",
            "VolumeName": "EXT_SSD",
            "MountPoint": "/Volumes/EXT_SSD",
            "Internal": false,
            "VirtualOrPhysical": "Physical",
            "BusProtocol": "USB",
            "WritableMedia": true,
            "WritableVolume": true,
            "FilesystemType": "apfs",
            "TotalSize": 500_000_000_000u64,
            "FreeSpace": 0u64,
            "APFSContainerFree": 250_000_000_000u64
        });
        assert_eq!(
            evaluate_macos_diskutil_info(&ext_apfs).unwrap().free_bytes,
            250_000_000_000u64
        );
    }

    #[test]
    fn fat32_vs_exfat_wiiu_sd_detection() {
        assert!(is_likely_wiiu_sd_drive("FAT32", false, false, false));
        assert!(is_likely_wiiu_sd_drive("vfat", false, false, false));
        assert!(is_likely_wiiu_sd_drive("msdos", false, false, false));
        assert!(is_likely_wiiu_sd_drive("MS-DOS FAT32", false, false, false));

        // Wii U cannot read exFAT under any circumstance.
        assert!(!is_likely_wiiu_sd_drive("exfat", false, false, false));
        assert!(!is_likely_wiiu_sd_drive("exFAT", false, false, true));
        assert!(!is_likely_wiiu_sd_drive("ExFat", true, true, true));

        assert!(!is_likely_wiiu_sd_drive("ntfs", false, false, false));
        assert!(!is_likely_wiiu_sd_drive("apfs", false, false, false));
        assert!(is_likely_wiiu_sd_drive("apfs", true, false, false));
    }

    #[test]
    fn filesystem_for_path_longest_mountpoint_match() {
        let mounts = [
            (Path::new("/"), "apfs"),
            (Path::new("/Volumes/WIIU_SD"), "msdos"),
            (Path::new("/tmp"), "tmpfs"),
            (Path::new("/run/media/user/SD"), "autofs"),
            (Path::new("/run/media/user/SD"), "vfat"),
        ];

        assert_eq!(
            select_best_filesystem(Path::new("/Volumes/WIIU_SD/install/game"), mounts),
            Some("msdos".to_string())
        );
        // Component boundary check: /Volumes/WIIU_SD2 must not match /Volumes/WIIU_SD.
        assert_eq!(
            select_best_filesystem(Path::new("/Volumes/WIIU_SD2/file"), mounts),
            Some("apfs".to_string())
        );
        // Real filesystem beats autofs at the same mountpoint.
        assert_eq!(
            select_best_filesystem(Path::new("/run/media/user/SD/wiiu"), mounts),
            Some("vfat".to_string())
        );
        // Deeper tmpfs still beats root ext4/apfs.
        assert_eq!(
            select_best_filesystem(Path::new("/tmp/staging"), mounts),
            Some("tmpfs".to_string())
        );

        // Windows mount matcher checks case-insensitivity, verbatim prefix, and component boundaries.
        assert_eq!(windows_mount_match_depth(r"e:\install\game", r"E:\"), Some(1));
        assert_eq!(
            windows_mount_match_depth(r"\\?\E:\install\game", r"E:\"),
            Some(1)
        );
        assert_eq!(
            windows_mount_match_depth(r"C:\mnt\sd\file", r"C:\mnt\sd"),
            Some(3)
        );
        assert_eq!(
            windows_mount_match_depth(r"C:\mnt\sd2\file", r"C:\mnt\sd"),
            None
        );

        // Live call on current directory should succeed on any desktop OS.
        let fs = filesystem_for_path(Path::new("."));
        assert!(fs.as_deref().is_some_and(|s| !s.is_empty()), "got {fs:?}");
    }

    #[test]
    fn windows_helpers_handle_system_drive_verbatim_long_paths_and_unicode() {
        assert_eq!(parse_windows_system_drive_letter(Some("D:")), 'D');
        assert_eq!(parse_windows_system_drive_letter(Some("e:\\")), 'E');
        assert_eq!(parse_windows_system_drive_letter(None), 'C');
        assert_eq!(parse_windows_system_drive_letter(Some("")), 'C');

        let ps = windows_powershell_path_from_sysroot(Some(std::ffi::OsStr::new(r"C:\Windows")));
        assert!(ps
            .to_string_lossy()
            .ends_with("WindowsPowerShell/v1.0/powershell.exe")
            || ps
                .to_string_lossy()
                .ends_with(r"WindowsPowerShell\v1.0\powershell.exe"));
        assert_eq!(
            windows_powershell_path_from_sysroot(None),
            PathBuf::from("powershell")
        );

        assert_eq!(extract_windows_drive_letter(r"E:\"), Ok('E'));
        assert_eq!(extract_windows_drive_letter(r"\\?\e:\"), Ok('E'));
        assert_eq!(extract_windows_drive_letter(r"\\?\F:"), Ok('F'));
        assert_eq!(extract_windows_drive_letter(r"\\.\G:"), Ok('G'));
        assert!(extract_windows_drive_letter(r"\\?\UNC\server\share").is_err());
        assert!(extract_windows_drive_letter(r"\\server\share").is_err());
        assert!(extract_windows_drive_letter(r"E:\subdir").is_err());
        assert!(extract_windows_drive_letter("not_a_drive").is_err());

        // Long path prefixing (>260 chars).
        assert_eq!(format_windows_long_path(r"E:\short"), r"E:\short");
        let long_drive = format!("e:/dir1/dir2/../{}", "a".repeat(260));
        let formatted_drive = format_windows_long_path(&long_drive);
        assert!(formatted_drive.starts_with(r"\\?\E:\dir1\"));
        assert!(!formatted_drive.contains('/'));
        assert!(!formatted_drive.contains(".."));
        assert_eq!(format_windows_long_path(&formatted_drive), formatted_drive);

        let long_unc = format!(r"\\fileserver\wiiu\{}", "b".repeat(260));
        let formatted_unc = format_windows_long_path(&long_unc);
        assert!(formatted_unc.starts_with(r"\\?\UNC\fileserver\wiiu\"));

        // Cyrillic/Unicode label preservation in parsed JSON.
        let unicode_sd = json!({
            "DriveLetter": "E",
            "Label": "ИГРЫ_WIIU",
            "FileSystem": "FAT32",
            "BusType": "SD",
            "Size": 63864569856u64,
            "SizeRemaining": 32000000000u64,
            "IsReadOnly": false,
            "DriveType": 2
        });
        let parsed = parse_windows_drives_json(&unicode_sd);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "ИГРЫ_WIIU (E:)");
    }

    #[tokio::test]
    async fn eject_drive_rejects_banned_system_paths() {
        #[cfg(not(target_os = "windows"))]
        for banned in ["/", "/boot", "/efi", "/efi/", "/home", "/System"] {
            let err = eject_drive(banned.to_string())
                .await
                .expect_err(&format!("expected {banned} to be rejected"));
            assert!(
                err.contains("Refusing to eject"),
                "unexpected error for {banned}: {err}"
            );
        }

        #[cfg(target_os = "windows")]
        {
            let sys = windows_system_drive_letter();
            for banned in [format!("{sys}:\\"), format!(r"\\?\{sys}:\")] {
                let err = eject_drive(banned.clone())
                    .await
                    .expect_err(&format!("expected {banned} to be rejected"));
                assert!(
                    err.contains("Refusing to eject"),
                    "unexpected error for {banned}: {err}"
                );
            }
        }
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

    #[test]
    fn probe_existing_acnh_install_checks_lowercase_capitalized_and_legacy_names() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(probe_existing_acnh_install(tmp.path()), (false, 0));

        // Legacy `ACNH_WiiU_WUP_NoLog` folder is detected when `ACNH_WiiU_WUP` is absent.
        let legacy = tmp.path().join("install").join("ACNH_WiiU_WUP_NoLog");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("title.tmd"), vec![0u8; 512]).unwrap();
        assert_eq!(probe_existing_acnh_install(tmp.path()), (true, 512));

        // Canonical `install/ACNH_WiiU_WUP` takes priority.
        let canonical = tmp.path().join("install").join("ACNH_WiiU_WUP");
        std::fs::create_dir_all(&canonical).unwrap();
        std::fs::write(canonical.join("00000000.app"), vec![1u8; 2048]).unwrap();
        assert_eq!(probe_existing_acnh_install(tmp.path()), (true, 2048));

        // Capitalized `Install/ACNH_WiiU_WUP` is also detected on its own mount.
        let tmp2 = tempfile::tempdir().unwrap();
        let cap = tmp2.path().join("Install").join("ACNH_WiiU_WUP");
        std::fs::create_dir_all(&cap).unwrap();
        std::fs::write(cap.join("00000000.app"), vec![2u8; 4096]).unwrap();
        assert_eq!(probe_existing_acnh_install(tmp2.path()), (true, 4096));

        // Capitalized legacy `Install/ACNH_WiiU_WUP_NoLog` is also detected on its own mount.
        let tmp3 = tempfile::tempdir().unwrap();
        let cap_legacy = tmp3.path().join("Install").join("ACNH_WiiU_WUP_NoLog");
        std::fs::create_dir_all(&cap_legacy).unwrap();
        std::fs::write(cap_legacy.join("00000000.app"), vec![3u8; 1024]).unwrap();
        assert_eq!(probe_existing_acnh_install(tmp3.path()), (true, 1024));
    }

    #[test]
    fn shared_hygiene_sync_and_uncached_open_helpers_work() {
        use std::io::Read;

        let tmp = tempfile::tempdir().unwrap();
        let subdir = tmp.path().join("install").join("MyGame");
        let nested = subdir.join("sub");
        std::fs::create_dir_all(&nested).unwrap();

        let keep_file = subdir.join("00000000.app");
        std::fs::write(&keep_file, b"hello-wiiu").unwrap();
        std::fs::write(subdir.join(".DS_Store"), b"junk").unwrap();
        std::fs::write(subdir.join("._00000000.app"), b"ad").unwrap();
        std::fs::write(nested.join(".DS_Store"), b"junk2").unwrap();
        std::fs::write(nested.join("._nested.bin"), b"ad2").unwrap();
        let parent_ad = tmp.path().join("install").join("._MyGame");
        std::fs::write(&parent_ad, b"dir-ad").unwrap();

        scrub_macos_junk_on_path(&subdir);
        sync_parent_dir(&subdir);
        sync_parent_dir(&keep_file);

        let mut reader = open_file_uncached_readonly(&keep_file).unwrap();
        let mut buf = Vec::new();
        reader.read_to_end(&mut buf).unwrap();
        assert_eq!(buf, b"hello-wiiu");

        #[cfg(target_os = "macos")]
        {
            assert!(!subdir.join(".DS_Store").exists());
            assert!(!subdir.join("._00000000.app").exists());
            assert!(!nested.join(".DS_Store").exists());
            assert!(!nested.join("._nested.bin").exists());
            assert!(!parent_ad.exists());
            assert!(keep_file.is_file());
        }
    }
}
