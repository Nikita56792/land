use serde::{Deserialize, Serialize};
use std::time::Duration;

const EMBEDDED_CATALOG_JSON: &str = include_str!("../../../public/launcher-catalog.json");

const CATALOG_URLS: [&str; 2] = [
    "https://parhelio.ru/launcher-catalog.json",
    "https://global.parhelio.ru/launcher-catalog.json",
];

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

const MAX_CATALOG_BYTES: usize = 512 * 1024;

async fn fetch_candidate(
    client: &reqwest::Client,
    url: &str,
    check_id: u128,
) -> Option<serde_json::Value> {
    let mut response = client
        .get(url)
        .query(&[("_", check_id.to_string())])
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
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
        .timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_secs(2))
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

    futures_util::future::join_all(
        CATALOG_URLS
            .iter()
            .map(|url| fetch_candidate(&client, url, check_id)),
    )
    .await
    .into_iter()
    .flatten()
    .collect()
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

        let mc = cat
            .games
            .iter()
            .find(|g| g.id == "minecraft-wiiu")
            .expect("minecraft should exist");
        assert_eq!(mc.packages.len(), 2);
        assert_eq!(
            mc.packages[1].wup_folder_name.as_deref(),
            Some("Minecraft_WiiU")
        );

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
        assert_eq!(builder.runtime_version, "W.10.3-safe-nolog");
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
}
