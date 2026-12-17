import type {
  Catalog,
  GameEntry,
  GamePackage,
  MirrorDef,
} from "../launcher/src/types";
import type { SupportLink } from "./SupportLinks";

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isText(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isId(value: unknown): value is string {
  return typeof value === "string" && /^[a-z0-9][a-z0-9-]*$/.test(value);
}

function isHttpsUrl(value: unknown): value is string {
  if (!isText(value)) return false;
  try {
    const url = new URL(value);
    return url.protocol === "https:" && !url.username && !url.password;
  } catch {
    return false;
  }
}

function isBasename(value: unknown): boolean {
  return (
    isText(value) &&
    value === value.trim() &&
    value !== "." &&
    value !== ".." &&
    !/[\\/:*?"<>|#%\x00-\x1f]/.test(value)
  );
}

function isPackage(value: unknown): value is GamePackage {
  return (
    isObject(value) &&
    isId(value.id) &&
    (value.format === "wuhb" || value.format === "wup") &&
    isText(value.fileName) &&
    isBasename(value.fileName) &&
    value.fileName
      .toLowerCase()
      .endsWith(value.format === "wuhb" ? ".wuhb" : ".zip") &&
    typeof value.sizeBytes === "number" &&
    Number.isSafeInteger(value.sizeBytes) &&
    value.sizeBytes > 0 &&
    isText(value.label) &&
    isText(value.sizeLabel) &&
    value.defaultSubdir ===
      (value.format === "wuhb" ? "wiiu/apps" : "install") &&
    (value.wupFolderName == null || isBasename(value.wupFolderName)) &&
    isText(value.installHint)
  );
}

function isSha256(value: unknown): value is string {
  return typeof value === "string" && /^[a-f0-9]{64}$/i.test(value);
}

function isBuilder(value: unknown): boolean {
  return (
    isObject(value) &&
    isText(value.engine) &&
    isText(value.titleId) &&
    /^[a-f0-9]{16}$/i.test(value.titleId) &&
    isBasename(value.wupFolderName) &&
    isText(value.runtimeVersion) &&
    isSha256(value.expectedMainSha256) &&
    isSha256(value.expectedSdkSha256) &&
    isText(value.kitManifestFileName) &&
    isBasename(value.kitManifestFileName) &&
    value.kitManifestFileName.toLowerCase().endsWith(".json") &&
    typeof value.requiredFreeBytes === "number" &&
    Number.isSafeInteger(value.requiredFreeBytes) &&
    value.requiredFreeBytes > 0 &&
    Array.isArray(value.acceptedInputs) &&
    value.acceptedInputs.length > 0 &&
    value.acceptedInputs.every(isText)
  );
}

function isGame(value: unknown): value is GameEntry {
  return (
    isObject(value) &&
    isId(value.id) &&
    isId(value.slug) &&
    isText(value.title) &&
    typeof value.subtitle === "string" &&
    isText(value.version) &&
    isText(value.titleId) &&
    /^[a-f0-9]{16}$/i.test(value.titleId) &&
    (value.status === "ready" ||
      value.status === "playable" ||
      value.status === "wip") &&
    isText(value.statusLabel) &&
    isText(value.accentHex) &&
    /^#[\da-f]{6}$/i.test(value.accentHex) &&
    isHttpsUrl(value.coverUrl) &&
    typeof value.summary === "string" &&
    Array.isArray(value.packages) &&
    value.packages.every(isPackage) &&
    (value.builder == null || isBuilder(value.builder))
  );
}

function isMirror(value: unknown): value is MirrorDef {
  return (
    isObject(value) &&
    isId(value.id) &&
    isText(value.name) &&
    isText(value.region) &&
    isHttpsUrl(value.baseUrl) &&
    isText(value.pingPath)
  );
}

function isSupportLink(value: unknown): value is SupportLink {
  return isObject(value) && isText(value.label) && isHttpsUrl(value.url);
}

function unique<T>(values: readonly T[]): boolean {
  return new Set(values).size === values.length;
}

export function validateCatalog(
  value: unknown,
  previousDonations?: SupportLink[],
): Catalog | null {
  if (
    !isObject(value) ||
    value.schemaVersion !== 1 ||
    !isText(value.updatedAt) ||
    !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,3})?Z$/.test(
      value.updatedAt,
    ) ||
    !Number.isFinite(Date.parse(value.updatedAt))
  )
    return null;

  const { games, mirrors } = value;
  const donations = Object.hasOwn(value, "donations")
    ? value.donations
    : previousDonations;
  if (
    !Array.isArray(games) ||
    !games.every(isGame) ||
    !Array.isArray(mirrors) ||
    !mirrors.length ||
    !mirrors.every(isMirror) ||
    !Array.isArray(donations) ||
    !donations.every(isSupportLink)
  )
    return null;

  if (
    !unique(games.map((game) => game.id)) ||
    !unique(games.map((game) => game.slug)) ||
    !unique(games.flatMap((game) => game.packages.map((pkg) => pkg.id))) ||
    !unique(mirrors.map((mirror) => mirror.id)) ||
    !unique(donations.map((link) => link.url))
  )
    return null;

  return {
    schemaVersion: 1,
    updatedAt: value.updatedAt,
    games: games.filter(
      (game) => game.id !== "subnautica" && game.slug !== "subnautica",
    ),
    mirrors,
    donations,
  };
}
