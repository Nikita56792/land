use crate::catalog::{embedded_catalog, MirrorConfig};
use futures_util::future::join_all;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(crate) const LAUNCHER_USER_AGENT: &str =
    concat!("ParhelioLauncher/", env!("CARGO_PKG_VERSION"));

const PING_TIMEOUT: Duration = Duration::from_millis(2500);
const SPEED_PROBE_TIMEOUT: Duration = Duration::from_millis(3500);
const MAX_PING_BYTES: usize = 1024;
const MAX_SPEED_PROBE_BYTES: usize = 512 * 1024;
const SPEED_PROBE_RANGE: &str = "bytes=0-524287"; // 512 KiB
const SPEED_PROBE_PATHS: [&str; 2] = [
    "/releases/byoa/buckshot-wiiu-clean-v55.ppack",
    "/releases/byoa/minecraft-dualscreen-v688.ppack",
];
const CACHE_LIFETIME: Duration = Duration::from_secs(300);

static MIRROR_CACHE: tokio::sync::Mutex<Option<(Instant, Vec<MirrorConfig>)>> =
    tokio::sync::Mutex::const_new(None);

fn cache_bust_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MirrorStatus {
    pub id: String,
    pub name: String,
    pub region: String,
    pub base_url: String,
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub speed_mbps: Option<f64>,
    pub recommended: bool,
}

pub fn default_mirrors() -> Vec<MirrorConfig> {
    if let Ok(cat) = embedded_catalog() {
        if !cat.mirrors.is_empty() {
            return cat.mirrors;
        }
    }
    vec![
        MirrorConfig {
            id: "ru".to_string(),
            name: "РФ / СНГ (Cloud.ru)".to_string(),
            region: "RU / CIS".to_string(),
            base_url: "https://parhelio-dl.s3.cloud.ru".to_string(),
            ping_path: "/ping.txt".to_string(),
        },
        MirrorConfig {
            id: "global".to_string(),
            name: "Мир (Cloudflare R2)".to_string(),
            region: "Global CDN".to_string(),
            base_url: "https://dl.parhelio.ru".to_string(),
            ping_path: "/ping.txt".to_string(),
        },
    ]
}

pub fn build_release_url(base_url: &str, file_name: &str) -> String {
    let trimmed_base = base_url.trim_end_matches('/');
    let trimmed_file = file_name.trim_start_matches('/');
    if trimmed_file.starts_with("releases/") {
        format!("{trimmed_base}/{trimmed_file}")
    } else {
        format!("{trimmed_base}/releases/{trimmed_file}")
    }
}

async fn probe_single_mirror(client: &reqwest::Client, mirror: MirrorConfig) -> MirrorStatus {
    let base = mirror.base_url.trim_end_matches('/');
    let ping_path = if mirror.ping_path.starts_with('/') {
        mirror.ping_path.clone()
    } else {
        format!("/{}", mirror.ping_path)
    };
    let ping_url = format!("{base}{ping_path}");

    let ping_start = Instant::now();
    let ping_result = client
        .get(&ping_url)
        .query(&[("_", cache_bust_ms().to_string())])
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .timeout(PING_TIMEOUT)
        .send()
        .await;

    let (reachable, latency_ms) = match ping_result {
        Ok(resp) if resp.status().is_success() => {
            let elapsed = ping_start.elapsed().as_millis().max(1) as u64;
            if resp
                .content_length()
                .is_some_and(|len| len > MAX_PING_BYTES as u64)
            {
                (false, None)
            } else {
                let mut stream = resp.bytes_stream();
                let mut buf = Vec::with_capacity(64);
                let mut stream_ok = true;
                while let Some(chunk_res) = stream.next().await {
                    match chunk_res {
                        Ok(chunk) => {
                            if buf.len().saturating_add(chunk.len()) > MAX_PING_BYTES {
                                stream_ok = false;
                                break;
                            }
                            buf.extend_from_slice(&chunk);
                        }
                        Err(_) => {
                            stream_ok = false;
                            break;
                        }
                    }
                }
                if stream_ok
                    && std::str::from_utf8(&buf)
                        .is_ok_and(|body| body.trim().to_ascii_lowercase().starts_with("ok"))
                {
                    (true, Some(elapsed))
                } else {
                    (false, None)
                }
            }
        }
        _ => (false, None),
    };

    if !reachable {
        return MirrorStatus {
            id: mirror.id,
            name: mirror.name,
            region: mirror.region,
            base_url: mirror.base_url,
            reachable: false,
            latency_ms: None,
            speed_mbps: None,
            recommended: false,
        };
    }

    let mut speed_mbps: Option<f64> = None;
    for probe_path in SPEED_PROBE_PATHS {
        let probe_url = format!("{base}{probe_path}");
        let req_result = client
            .get(&probe_url)
            .query(&[("_", cache_bust_ms().to_string())])
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .header(reqwest::header::RANGE, SPEED_PROBE_RANGE)
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .timeout(SPEED_PROBE_TIMEOUT)
            .send()
            .await;

        if let Ok(resp) = req_result {
            if resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                let transfer_start = Instant::now();
                let mut stream = resp.bytes_stream();
                let mut bytes_read: usize = 0;
                let mut stream_ok = true;
                while let Some(chunk_res) = stream.next().await {
                    match chunk_res {
                        Ok(chunk) => {
                            let remaining = MAX_SPEED_PROBE_BYTES.saturating_sub(bytes_read);
                            let take = chunk.len().min(remaining);
                            bytes_read += take;
                            if bytes_read >= MAX_SPEED_PROBE_BYTES {
                                break;
                            }
                        }
                        Err(_) => {
                            stream_ok = false;
                            break;
                        }
                    }
                }
                if stream_ok && bytes_read >= 16_384 {
                    let secs = transfer_start.elapsed().as_secs_f64().max(0.001);
                    let mbps = (bytes_read as f64 * 8.0) / (secs * 1_000_000.0);
                    speed_mbps = Some((mbps * 10.0).round() / 10.0);
                    break;
                }
            }
        }
    }

    MirrorStatus {
        id: mirror.id,
        name: mirror.name,
        region: mirror.region,
        base_url: mirror.base_url,
        reachable: true,
        latency_ms,
        speed_mbps,
        recommended: false,
    }
}

pub async fn probe_all_mirrors() -> Vec<MirrorStatus> {
    let mirrors = default_mirrors();
    let client = match reqwest::Client::builder()
        .https_only(true)
        .no_gzip()
        .connect_timeout(Duration::from_millis(2000))
        .read_timeout(SPEED_PROBE_TIMEOUT)
        .user_agent(LAUNCHER_USER_AGENT)
        .build()
    {
        Ok(c) => c,
        Err(_) => {
            return mirrors
                .into_iter()
                .map(|m| MirrorStatus {
                    id: m.id,
                    name: m.name,
                    region: m.region,
                    base_url: m.base_url,
                    reachable: false,
                    latency_ms: None,
                    speed_mbps: None,
                    recommended: false,
                })
                .collect();
        }
    };

    let futures = mirrors
        .into_iter()
        .map(|mirror| probe_single_mirror(&client, mirror));
    let mut statuses = join_all(futures).await;

    mark_recommended(&mut statuses);
    statuses
}

pub fn mark_recommended(statuses: &mut [MirrorStatus]) {
    for s in statuses.iter_mut() {
        s.recommended = false;
    }

    let best_idx = statuses
        .iter()
        .enumerate()
        .filter(|(_, s)| s.reachable)
        .max_by(|(_, a), (_, b)| compare_mirror_quality(a, b))
        .map(|(i, _)| i);

    if let Some(idx) = best_idx {
        statuses[idx].recommended = true;
    }
}

/// Returns Ordering::Greater when `a` is better than `b`.
fn compare_mirror_quality(a: &MirrorStatus, b: &MirrorStatus) -> Ordering {
    match (a.speed_mbps, b.speed_mbps) {
        (Some(sa), Some(sb)) => match sa.partial_cmp(&sb).unwrap_or(Ordering::Equal) {
            Ordering::Equal => compare_latency(a.latency_ms, b.latency_ms),
            ord => ord,
        },
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (None, None) => compare_latency(a.latency_ms, b.latency_ms),
    }
}

/// Lower latency is better (returns Ordering::Greater when `a` has lower latency).
fn compare_latency(a: Option<u64>, b: Option<u64>) -> Ordering {
    match (a, b) {
        (Some(la), Some(lb)) => lb.cmp(&la),
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (None, None) => Ordering::Equal,
    }
}

/// Clears the cached mirror quality ranking so the next download re-probes live mirrors.
pub async fn invalidate_mirror_cache() {
    let mut cache = MIRROR_CACHE.lock().await;
    *cache = None;
}

/// Moves a failing mirror (e.g. HTTP 404/410, size mismatch, or SHA mismatch) to the back
/// of the cached mirror order so subsequent attempts prefer healthy fallback mirrors first.
pub async fn demote_mirror(id: &str) {
    let target = id.trim();
    if target.is_empty() {
        return;
    }
    let mut cache = MIRROR_CACHE.lock().await;
    let order = match cache.as_mut() {
        Some((_, existing)) if !existing.is_empty() => existing,
        _ => {
            *cache = Some((Instant::now(), default_mirrors()));
            &mut cache.as_mut().unwrap().1
        }
    };
    if order.len() <= 1 {
        return;
    }
    let mut matching = Vec::new();
    let mut others = Vec::with_capacity(order.len());
    for mirror in order.drain(..) {
        if mirror.id.eq_ignore_ascii_case(target) {
            matching.push(mirror);
        } else {
            others.push(mirror);
        }
    }
    others.extend(matching);
    *order = others;
}

async fn wait_for_cancel(cancel: &AtomicBool) {
    while !cancel.load(AtomicOrdering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Resolves ordered primary + optional fallback mirrors for a download request,
/// returning promptly if `cancel` is signalled while probing.
pub async fn resolve_mirror_order_cancellable(cancel: &AtomicBool) -> Vec<MirrorConfig> {
    if cancel.load(AtomicOrdering::Relaxed) {
        return default_mirrors();
    }
    {
        let cache = MIRROR_CACHE.lock().await;
        if let Some((tested_at, order)) = cache.as_ref() {
            if tested_at.elapsed() < CACHE_LIFETIME {
                return order.clone();
            }
        }
    }

    let mut statuses = tokio::select! {
        biased;
        _ = wait_for_cancel(cancel) => return default_mirrors(),
        s = probe_all_mirrors() => s,
    };

    if cancel.load(AtomicOrdering::Relaxed) {
        return default_mirrors();
    }

    statuses.retain(|status| status.reachable);
    statuses.sort_by(|a, b| compare_mirror_quality(b, a));
    let mut mirrors = default_mirrors();
    mirrors.sort_by_key(|mirror| {
        statuses
            .iter()
            .position(|status| status.id == mirror.id)
            .unwrap_or(usize::MAX)
    });
    if !statuses.is_empty() {
        let mut cache = MIRROR_CACHE.lock().await;
        *cache = Some((Instant::now(), mirrors.clone()));
    }
    mirrors
}

/// Resolves ordered primary + optional fallback mirrors for a download request.
pub async fn resolve_mirror_order() -> Vec<MirrorConfig> {
    let never_cancel = AtomicBool::new(false);
    resolve_mirror_order_cancellable(&never_cancel).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommended_prioritizes_speed_then_latency() {
        let mut statuses = vec![
            MirrorStatus {
                id: "ru".into(),
                name: "RU".into(),
                region: "RU".into(),
                base_url: "https://parhelio-dl.s3.cloud.ru".into(),
                reachable: true,
                latency_ms: Some(15),
                speed_mbps: Some(85.0),
                recommended: false,
            },
            MirrorStatus {
                id: "global".into(),
                name: "Global".into(),
                region: "Global".into(),
                base_url: "https://dl.parhelio.ru".into(),
                reachable: true,
                latency_ms: Some(45),
                speed_mbps: Some(140.0),
                recommended: false,
            },
        ];

        mark_recommended(&mut statuses);
        assert!(!statuses[0].recommended);
        assert!(statuses[1].recommended);

        // Tie on speed -> lower latency wins
        statuses[0].speed_mbps = Some(140.0);
        mark_recommended(&mut statuses);
        assert!(statuses[0].recommended);
        assert!(!statuses[1].recommended);
    }

    #[test]
    fn measured_speed_outranks_stalled_probe_even_with_higher_ping() {
        let mut statuses = vec![
            MirrorStatus {
                id: "ru".into(),
                name: "RU".into(),
                region: "RU".into(),
                base_url: "https://parhelio-dl.s3.cloud.ru".into(),
                reachable: true,
                latency_ms: Some(40),
                speed_mbps: Some(120.0),
                recommended: false,
            },
            MirrorStatus {
                id: "global".into(),
                name: "Global".into(),
                region: "Global".into(),
                base_url: "https://dl.parhelio.ru".into(),
                reachable: true,
                latency_ms: Some(15),
                speed_mbps: None,
                recommended: false,
            },
        ];

        mark_recommended(&mut statuses);
        assert!(statuses[0].recommended);
        assert!(!statuses[1].recommended);
    }

    #[test]
    fn release_url_builds_under_releases_prefix() {
        assert_eq!(
            build_release_url(
                "https://dl.parhelio.ru/",
                "byoa/minecraft-dualscreen-v688.ppack"
            ),
            "https://dl.parhelio.ru/releases/byoa/minecraft-dualscreen-v688.ppack"
        );
        assert_eq!(
            build_release_url("https://parhelio-dl.s3.cloud.ru", "/releases/test.zip"),
            "https://parhelio-dl.s3.cloud.ru/releases/test.zip"
        );
    }

    #[test]
    fn speed_probe_paths_use_live_ppacks() {
        assert!(SPEED_PROBE_PATHS
            .iter()
            .all(|p| p.starts_with("/releases/byoa/") && p.ends_with(".ppack")));
        assert!(!SPEED_PROBE_PATHS
            .iter()
            .any(|p| p.contains("Kraken-0.4.0.pkg")));
    }

    #[tokio::test]
    async fn demote_invalidate_and_cancellable_mirror_order() {
        invalidate_mirror_cache().await;
        let defaults = default_mirrors();
        assert!(defaults.len() >= 2);
        let first_id = defaults[0].id.clone();

        demote_mirror(&first_id).await;
        let cancel = AtomicBool::new(false);
        let cached = resolve_mirror_order_cancellable(&cancel).await;
        assert_eq!(cached.last().map(|m| m.id.as_str()), Some(first_id.as_str()));

        invalidate_mirror_cache().await;
        let pre_cancelled = AtomicBool::new(true);
        let started = Instant::now();
        let fast = resolve_mirror_order_cancellable(&pre_cancelled).await;
        assert!(!fast.is_empty());
        assert!(started.elapsed() < Duration::from_millis(200));
    }
}
