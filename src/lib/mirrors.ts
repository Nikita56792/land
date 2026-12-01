const MIRRORS = {
  global: "https://dl.parhelio.ru",
  ru: "https://parhelio-dl.s3.cloud.ru",
} as const;

type Mirror = keyof typeof MIRRORS;
const TTL_MS = 5 * 60_000;
const cache = new Map<string, { url: string; expires: number }>();
const pending = new Map<string, Promise<string | null>>();

export function defaultReleaseUrl(file: string) {
  return MIRRORS.global + "/releases/" + encodeURIComponent(file);
}

export function cachedReleaseUrl(file: string) {
  const result = cache.get(file);
  return result && result.expires > Date.now() ? result.url : null;
}

async function checkFile(file: string) {
  const controller = new AbortController();
  const timeout = window.setTimeout(() => controller.abort(), 2800);
  const local = ["localhost", "127.0.0.1", "[::1]"].includes(location.hostname);
  const denied = new Set<Mirror>();

  try {
    const winner = await Promise.any(
      (Object.keys(MIRRORS) as Mirror[]).map(async (mirror) => {
        const path = "/releases/" + encodeURIComponent(file);
        const url = MIRRORS[mirror] + path;
        // Local preview uses same-origin HEAD requests because the storage CORS
        // rules only allow the public site origins.
        const probe = local ? "./__mirror/" + mirror + path : url;
        const response = await fetch(probe, {
          method: "HEAD",
          cache: "no-store",
          credentials: "omit",
          signal: controller.signal,
        });
        if (local && response.headers.get("X-Parhelio-Probe") !== "1") {
          throw new Error("Static preview without a probe endpoint");
        }
        if (
          !response.ok ||
          response.headers.get("content-type")?.includes("text/html")
        ) {
          denied.add(mirror);
          throw new Error("Release unavailable");
        }
        return url;
      }),
    );
    cache.set(file, { url: winner, expires: Date.now() + TTL_MS });
    return winner;
  } catch {
    // Some static preview hosts do not allow cross-origin HEAD requests.
    // Keep a normal download link when the browser cannot inspect the response.
    const unconfirmed = (Object.keys(MIRRORS) as Mirror[]).find(
      (m) => !denied.has(m),
    );
    return unconfirmed
      ? MIRRORS[unconfirmed] + "/releases/" + encodeURIComponent(file)
      : null;
  } finally {
    window.clearTimeout(timeout);
    controller.abort();
  }
}

export function resolveReleaseUrl(file: string): Promise<string | null> {
  const cached = cachedReleaseUrl(file);
  if (cached) return Promise.resolve(cached);
  const current = pending.get(file);
  if (current) return current;
  const result = checkFile(file).finally(() => pending.delete(file));
  pending.set(file, result);
  return result;
}
