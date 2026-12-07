import { invoke } from "@tauri-apps/api/core";
import bundled from "../../public/launcher-catalog.json";
import { validateCatalog } from "../../shared/launcherCatalog";
import type { Catalog } from "./types";

export const catalogRefreshMs = 5 * 60_000;
const maxCatalogBytes = 512 * 1024;
const storageKey = "parhelio-launcher-catalog-v1";

const bundledCatalog = loadBundledCatalog();

function loadBundledCatalog(): Catalog {
  const catalog = validateCatalog(bundled);
  if (!catalog) throw new Error("Invalid bundled launcher catalog");
  return catalog;
}

function readCachedCatalog(): Catalog | null {
  try {
    const saved = localStorage.getItem(storageKey);
    return saved ? validateCatalog(JSON.parse(saved)) : null;
  } catch {
    return null;
  }
}

export function initialCatalog(): Catalog {
  const cached = readCachedCatalog();
  return cached &&
    Date.parse(cached.updatedAt) > Date.parse(bundledCatalog.updatedAt)
    ? cached
    : bundledCatalog;
}

export async function fetchLatestCatalog(
  inTauri: boolean,
  current: Catalog,
): Promise<Catalog | null> {
  const candidates = inTauri
    ? await invoke<unknown[]>("fetch_catalog")
    : [await fetchBrowserCatalog()];

  const currentRevision = Date.parse(current.updatedAt);
  let latest: Catalog | null = null;
  for (const candidate of candidates) {
    const catalog = validateCatalog(candidate, current.donations);
    if (!catalog || Date.parse(catalog.updatedAt) < currentRevision) continue;
    if (!latest || Date.parse(catalog.updatedAt) > Date.parse(latest.updatedAt))
      latest = catalog;
  }
  if (!latest) return null;
  if (Date.parse(latest.updatedAt) === currentRevision) return current;

  // Persist the validated response as a single value. A failed write leaves the old cache intact.
  try {
    localStorage.setItem(storageKey, JSON.stringify(latest));
  } catch {
    // The catalog can still be used during this session.
  }
  return latest;
}

async function fetchBrowserCatalog(): Promise<unknown> {
  const url = new URL("../launcher-catalog.json", window.location.href);
  url.searchParams.set("_", Date.now().toString());
  const response = await fetch(url, {
    cache: "no-store",
    signal: AbortSignal.timeout(5_000),
  });
  if (!response.ok || !response.body) return null;
  const reader = response.body.getReader();
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let size = 0;
  let json = "";

  while (true) {
    const { done, value } = await reader.read();
    if (done) return JSON.parse(json + decoder.decode());
    size += value.byteLength;
    if (size > maxCatalogBytes) {
      await reader.cancel();
      return null;
    }
    json += decoder.decode(value, { stream: true });
  }
}
