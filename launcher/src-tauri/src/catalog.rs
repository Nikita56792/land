use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

const EMBEDDED_CATALOG_JSON: &str = include_str!("../../../public/launcher-catalog.json");

const CATALOG_URLS: [&str; 2] = [
    "https://parhelio.ru/launcher-catalog.json",
    "https://global.parhelio.ru/launcher-catalog.json",
];

static LIVE_CATALOG: OnceLock<RwLock<Option<Catalog>>> = OnceLock::new();

fn live_catalog_lock() -> &'static RwLock<Option<Catalog>> {
    LIVE_CATALOG.get_or_init(|| RwLock::new(None))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub schema_version: u32,
    pub updated_at: String,
    pub mirrors: Vec<MirrorConfig>,
    pub games: Vec<CatalogGame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MirrorConfig {
    pub id: String,
    pub name: String,
    pub region: String,
    pub base_url: String,
    pub ping_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGame {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub subtitle: String,
    pub version: String,
    pub title_id: String,
    pub status: String,
    pub status_label: String,
    pub accent_hex: String,
    pub cover_url: String,
    pub summary: String,
    #[serde(default)]
    pub packages: Vec<CatalogPackage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builder: Option<CatalogBuilder>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogBuilder {
    pub engine: String,
    pub title_id: String,
    pub wup_folder_name: String,
    pub runtime_version: String,
    pub expected_main_sha256: String,
    pub expected_sdk_sha256: String,
    pub kit_manifest_file_name: String,
    pub required_free_bytes: u64,
    pub accepted_inputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPackage {
    pub id: String,
    pub format: String,
    pub label: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub size_label: String,
    pub default_subdir: String,
    #[serde(default)]
    pub wup_folder_name: Option<String>,
    pub install_hint: String,
}

pub fn embedded_catalog() -> Result<Catalog, String> {
    serde_json::from_str::<Catalog>(EMBEDDED_CATALOG_JSON)
        .map_err(|e| format!("Ошибка разбора встроенного каталога: {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct CatalogTimestamp {
    year: u32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    millis: u16,
}

fn days_in_month(year: u32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if is_leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

/// Parses an ISO-8601 UTC timestamp of the form `YYYY-MM-DDTHH:MM:SS(.d{1,3})?Z`.
fn parse_catalog_timestamp(raw: &str) -> Option<CatalogTimestamp> {
    let s = raw.trim();
    let without_z = s.strip_suffix('Z')?;
    let (main, frac_opt) = match without_z.split_once('.') {
        Some((m, f)) => (m, Some(f)),
        None => (without_z, None),
    };

    let bytes = main.as_bytes();
    if bytes.len() != 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }

    let year: u32 = main[0..4].parse().ok()?;
    let month: u8 = main[5..7].parse().ok()?;
    let day: u8 = main[8..10].parse().ok()?;
    let hour: u8 = main[11..13].parse().ok()?;
    let minute: u8 = main[14..16].parse().ok()?;
    let second: u8 = main[17..19].parse().ok()?;

    if year < 1970
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }

    let millis: u16 = match frac_opt {
        None => 0,
        Some(f) => {
            if f.is_empty() || f.len() > 3 || !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let raw_val: u16 = f.parse().ok()?;
            match f.len() {
                1 => raw_val * 100,
                2 => raw_val * 10,
                3 => raw_val,
                _ => return None,
            }
        }
    };

    Some(CatalogTimestamp {
        year,
        month,
        day,
        hour,
        minute,
        second,
        millis,
    })
}

fn is_nonempty_text(s: &str) -> bool {
    !s.trim().is_empty()
}

fn is_valid_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes[0].is_ascii_lowercase() | bytes[0].is_ascii_digit()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn is_valid_https_url(s: &str) -> bool {
    if !is_nonempty_text(s) {
        return false;
    }
    let Ok(url) = reqwest::Url::parse(s) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn is_safe_basename(s: &str) -> bool {
    is_nonempty_text(s)
        && s == s.trim()
        && s != "."
        && s != ".."
        && !s.bytes().any(|b| {
            b < 0x20
                || matches!(
                    b,
                    b'\\' | b'/' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|' | b'#' | b'%'
                )
        })
}

fn is_hex_len(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_valid_package(pkg: &CatalogPackage) -> bool {
    let valid_format = pkg.format == "wuhb" || pkg.format == "wup";
    if !valid_format {
        return false;
    }
    let lower_name = pkg.file_name.to_ascii_lowercase();
    let expected_ext = if pkg.format == "wuhb" { ".wuhb" } else { ".zip" };
    let expected_subdir = if pkg.format == "wuhb" {
        "wiiu/apps"
    } else {
        "install"
    };

    is_valid_id(&pkg.id)
        && is_safe_basename(&pkg.file_name)
        && lower_name.ends_with(expected_ext)
        && pkg.size_bytes > 0
        && is_nonempty_text(&pkg.label)
        && is_nonempty_text(&pkg.size_label)
        && pkg.default_subdir == expected_subdir
        && pkg
            .wup_folder_name
            .as_deref()
            .is_none_or(is_safe_basename)
        && is_nonempty_text(&pkg.install_hint)
}

fn is_valid_builder(b: &CatalogBuilder) -> bool {
    is_nonempty_text(&b.engine)
        && is_hex_len(&b.title_id, 16)
        && is_safe_basename(&b.wup_folder_name)
        && is_nonempty_text(&b.runtime_version)
        && is_hex_len(&b.expected_main_sha256, 64)
        && is_hex_len(&b.expected_sdk_sha256, 64)
        && is_safe_basename(&b.kit_manifest_file_name)
        && b.kit_manifest_file_name
            .to_ascii_lowercase()
            .ends_with(".json")
        && b.required_free_bytes > 0
        && !b.accepted_inputs.is_empty()
        && b.accepted_inputs.iter().all(|s| is_nonempty_text(s))
}

fn validate_catalog(cat: &Catalog) -> Option<CatalogTimestamp> {
    if cat.schema_version != 1 || cat.mirrors.is_empty() {
        return None;
    }
    let ts = parse_catalog_timestamp(&cat.updated_at)?;

    let mut mirror_ids = HashSet::with_capacity(cat.mirrors.len());
    for mirror in &cat.mirrors {
        if !is_valid_id(&mirror.id)
            || !mirror_ids.insert(mirror.id.as_str())
            || !is_nonempty_text(&mirror.name)
            || !is_nonempty_text(&mirror.region)
            || !is_valid_https_url(&mirror.base_url)
            || !is_nonempty_text(&mirror.ping_path)
        {
            return None;
        }
    }

    let mut game_ids = HashSet::with_capacity(cat.games.len());
    let mut game_slugs = HashSet::with_capacity(cat.games.len());
    let mut pkg_ids = HashSet::new();

    for game in &cat.games {
        let valid_status = matches!(game.status.as_str(), "ready" | "playable" | "wip");
        let valid_accent = game.accent_hex.len() == 7
            && game.accent_hex.starts_with('#')
            && is_hex_len(&game.accent_hex[1..], 6);
        if !is_valid_id(&game.id)
            || !game_ids.insert(game.id.as_str())
            || !is_valid_id(&game.slug)
            || !game_slugs.insert(game.slug.as_str())
            || !is_nonempty_text(&game.title)
            || !is_nonempty_text(&game.version)
            || !is_hex_len(&game.title_id, 16)
            || !valid_status
            || !is_nonempty_text(&game.status_label)
            || !valid_accent
            || !is_valid_https_url(&game.cover_url)
            || game.builder.as_ref().is_some_and(|b| !is_valid_builder(b))
        {
            return None;
        }
        for pkg in &game.packages {
            if !is_valid_package(pkg) || !pkg_ids.insert(pkg.id.as_str()) {
                return None;
            }
        }
    }

    Some(ts)
}

fn select_newest_valid_catalog(
    candidates: &[serde_json::Value],
    min_timestamp: Option<CatalogTimestamp>,
) -> Option<(CatalogTimestamp, Catalog)> {
    let mut best: Option<(CatalogTimestamp, Catalog)> = None;
    for candidate in candidates {
        let Ok(cat) = serde_json::from_value::<Catalog>(candidate.clone()) else {
            continue;
        };
        let Some(ts) = validate_catalog(&cat) else {
            continue;
        };
        if min_timestamp.is_some_and(|min_ts| ts < min_ts) {
            continue;
        }
        if best.as_ref().is_none_or(|(best_ts, _)| ts > *best_ts) {
            best = Some((ts, cat));
        }
    }
    best
}

fn update_live_catalog_in(
    slot: &RwLock<Option<Catalog>>,
    candidates: &[serde_json::Value],
    embedded_ts: Option<CatalogTimestamp>,
) {
    let current_ts = slot
        .read()
        .ok()
        .and_then(|guard| guard.as_ref().and_then(|c| parse_catalog_timestamp(&c.updated_at)));
    let min_ts = match (current_ts, embedded_ts) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    let Some((best_ts, best_cat)) = select_newest_valid_catalog(candidates, min_ts) else {
        return;
    };

    if let Ok(mut guard) = slot.write() {
        let existing_ts = guard
            .as_ref()
            .and_then(|c| parse_catalog_timestamp(&c.updated_at));
        if existing_ts.is_none_or(|ts| best_ts > ts) {
            *guard = Some(best_cat);
        }
    }
}

const MAX_CATALOG_BYTES: usize = 512 * 1024;

async fn fetch_candidate(
    client: &reqwest::Client,
    url: &str,
    check_id: u128,
) -> Option<serde_json::Value> {
    let mut response = client
        .get(url)
        .query(&[("_", check_id.to_string())])
        .header(reqwest::header::CACHE_CONTROL, "no-cache, no-store")
        .header(reqwest::header::PRAGMA, "no-cache")
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX_CATALOG_BYTES as u64)
    {
        return None;
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_CATALOG_BYTES - body.len() {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).ok()
}

pub async fn fetch_catalog() -> Vec<serde_json::Value> {
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(4))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("ParhelioLauncher")
        .build()
    else {
        return Vec::new();
    };
    let check_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let candidates: Vec<serde_json::Value> = futures_util::future::join_all(
        CATALOG_URLS
            .iter()
            .map(|url| fetch_candidate(&client, url, check_id)),
    )
    .await
    .into_iter()
    .flatten()
    .collect();

    let embedded_ts = embedded_catalog()
        .ok()
        .and_then(|c| parse_catalog_timestamp(&c.updated_at));
    update_live_catalog_in(live_catalog_lock(), &candidates, embedded_ts);

    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_parses_with_mirrors_and_games() {
        let cat = embedded_catalog().expect("embedded catalog should parse");
        assert_eq!(cat.schema_version, 1);
        assert_eq!(cat.mirrors.len(), 2);
        assert!(cat.mirrors.iter().any(|m| m.id == "ru"));
        assert!(cat.mirrors.iter().any(|m| m.id == "global"));
        assert!(cat.games.len() >= 3);

        for game in &cat.games {
            assert!(
                game.packages.is_empty(),
                "game {} should not expose legacy direct-download packages",
                game.id
            );
        }

        let mc = cat
            .games
            .iter()
            .find(|g| g.id == "minecraft-wiiu")
            .expect("minecraft should exist");
        assert!(mc.packages.is_empty());

        let acnh = cat
            .games
            .iter()
            .find(|g| g.id == "animal-crossing-nh")
            .expect("animal-crossing-nh should exist");
        assert_eq!(acnh.slug, "acnh");
        assert_eq!(acnh.title_id, "0005000021AC0001");
        assert!(acnh.packages.is_empty());
        let builder = acnh
            .builder
            .as_ref()
            .expect("animal-crossing-nh should have builder metadata");
        assert_eq!(builder.engine, "acnh-wiiu-v1");
        assert_eq!(builder.title_id, "0005000021AC0001");
        assert_eq!(builder.wup_folder_name, "ACNH_WiiU_WUP_NoLog");
        assert_eq!(builder.runtime_version, "W.10.5-safe-nolog");
        assert_eq!(
            builder.expected_main_sha256,
            "f8d248109ff72999b4600ae3749f8c7397fb960f7ad3ab8dee3018ae9e14e900"
        );
        assert_eq!(
            builder.expected_sdk_sha256,
            "31ce67e8701584ba812dceeae9b590d7a6ad642bcb5aa74d2fe3ea5c5474250d"
        );
        assert_eq!(
            builder.kit_manifest_file_name,
            "acnh-builder-kit-manifest.json"
        );
        assert!(builder.required_free_bytes >= 15 * 1024 * 1024 * 1024);
        for fmt in ["xci", "nsp", "nsz", "xcz", "nca", "folder", "zip", "7z"] {
            assert!(
                builder.accepted_inputs.iter().any(|x| x == fmt),
                "missing accepted input format {fmt}"
            );
        }
    }

    #[test]
    fn embedded_catalog_passes_validation_and_allows_omitted_packages() {
        let embedded = embedded_catalog().expect("embedded catalog should parse");
        assert!(validate_catalog(&embedded).is_some());

        // Verify #[serde(default)] on CatalogGame.packages allows omitted packages field
        let mut raw = serde_json::to_value(&embedded).unwrap();
        if let Some(games) = raw.get_mut("games").and_then(|g| g.as_array_mut()) {
            for game in games {
                if let Some(obj) = game.as_object_mut() {
                    obj.remove("packages");
                }
            }
        }
        let parsed: Catalog = serde_json::from_value(raw)
            .expect("catalog should deserialize cleanly when packages is omitted");
        assert!(validate_catalog(&parsed).is_some());
        assert!(parsed.games.iter().all(|g| g.packages.is_empty()));
    }

    #[test]
    fn timestamp_parsing_handles_fractional_seconds_and_validation() {
        let t0 = parse_catalog_timestamp("2026-12-17T16:10:00Z").unwrap();
        let t1 = parse_catalog_timestamp("2026-12-17T16:10:00.5Z").unwrap();
        let t2 = parse_catalog_timestamp("2026-12-17T16:10:00.500Z").unwrap();
        let t3 = parse_catalog_timestamp("2026-12-17T16:10:00.501Z").unwrap();
        assert!(t0 < t1);
        assert_eq!(t1, t2);
        assert!(t2 < t3);

        assert!(parse_catalog_timestamp("2024-02-29T00:00:00Z").is_some());
        assert!(parse_catalog_timestamp("2025-02-29T00:00:00Z").is_none());
        assert!(parse_catalog_timestamp("2026-12-17T16:10:00+00:00").is_none());
        assert!(parse_catalog_timestamp("not-a-timestamp").is_none());
    }

    #[test]
    fn live_catalog_cache_selects_newest_valid_and_rejects_stale_or_invalid() {
        let embedded = embedded_catalog().unwrap();
        let embedded_ts = parse_catalog_timestamp(&embedded.updated_at);
        let slot: RwLock<Option<Catalog>> = RwLock::new(None);

        let mut stale = embedded.clone();
        stale.updated_at = "2020-01-01T00:00:00Z".to_string();

        let mut invalid_http = embedded.clone();
        invalid_http.updated_at = "2099-01-01T00:00:00Z".to_string();
        invalid_http.mirrors[0].base_url = "http://insecure.example.com".to_string();

        let mut newer_v1 = embedded.clone();
        newer_v1.updated_at = "2027-01-01T12:00:00Z".to_string();
        newer_v1.games[0].version = "Update v700".to_string();

        let mut newer_v2 = embedded.clone();
        newer_v2.updated_at = "2027-06-15T08:30:00.25Z".to_string();
        newer_v2.games[0].version = "Update v750".to_string();

        // Stale and invalid-HTTP candidates are rejected
        update_live_catalog_in(
            &slot,
            &[
                serde_json::to_value(&stale).unwrap(),
                serde_json::to_value(&invalid_http).unwrap(),
            ],
            embedded_ts,
        );
        assert!(slot.read().unwrap().is_none());

        // Picks newest valid candidate (v2 over v1)
        update_live_catalog_in(
            &slot,
            &[
                serde_json::to_value(&newer_v1).unwrap(),
                serde_json::to_value(&newer_v2).unwrap(),
                serde_json::to_value(&invalid_http).unwrap(),
            ],
            embedded_ts,
        );
        let cached = slot.read().unwrap().clone().expect("cache should be set");
        assert_eq!(cached.updated_at, "2027-06-15T08:30:00.25Z");
        assert_eq!(cached.games[0].version, "Update v750");

        // Older candidate does not downgrade existing cached live catalog
        update_live_catalog_in(&slot, &[serde_json::to_value(&newer_v1).unwrap()], embedded_ts);
        let cached_after = slot.read().unwrap().clone().unwrap();
        assert_eq!(cached_after.updated_at, "2027-06-15T08:30:00.25Z");
    }
}
