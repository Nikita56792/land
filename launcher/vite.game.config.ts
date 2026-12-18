import { access, readFile, rename } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Connect } from "vite";
import react from "@vitejs/plugin-react";

const catalogPath = new URL("../public/launcher-catalog.json", import.meta.url);
const standaloneEntry = fileURLToPath(
  new URL("./standalone-game.html", import.meta.url),
);

const serveCatalog: Connect.NextHandleFunction = (request, response, next) => {
  if (request.url?.split("?")[0] !== "/launcher-catalog.json") return next();
  void readFile(catalogPath)
    .then((body) => {
      response.setHeader("Content-Type", "application/json");
      response.setHeader("Cache-Control", "no-store");
      response.end(body);
    })
    .catch(next);
};

const rewriteRootToStandalone: Connect.NextHandleFunction = (
  request,
  _response,
  next,
) => {
  const url = request.url ?? "/";
  const [pathname, query] = url.split("?");
  if (pathname === "/" || pathname === "/index.html") {
    request.url = query
      ? `/standalone-game.html?${query}`
      : "/standalone-game.html";
  }
  next();
};

interface GameBuildTarget {
  gameId: "minecraft-wiiu" | "buckshot-roulette" | "slime-rancher";
  outDir: string;
  devPort: number;
  previewPort: number;
  htmlTitle: string;
}

const MINECRAFT_TARGET: GameBuildTarget = {
  gameId: "minecraft-wiiu",
  outDir: "dist-minecraft",
  devPort: 1422,
  previewPort: 4175,
  htmlTitle: "Minecraft Wii U Builder",
};

const BUCKSHOT_TARGET: GameBuildTarget = {
  gameId: "buckshot-roulette",
  outDir: "dist-buckshot",
  devPort: 1423,
  previewPort: 4176,
  htmlTitle: "Buckshot Roulette Wii U Builder",
};

const SLIME_TARGET: GameBuildTarget = {
  gameId: "slime-rancher",
  outDir: "dist-slime",
  devPort: 1424,
  previewPort: 4177,
  htmlTitle: "Slime Rancher Wii U Builder",
};

const GAME_TARGETS: Record<string, GameBuildTarget> = {
  minecraft: MINECRAFT_TARGET,
  "minecraft-wiiu": MINECRAFT_TARGET,
  buckshot: BUCKSHOT_TARGET,
  "buckshot-roulette": BUCKSHOT_TARGET,
  slime: SLIME_TARGET,
  "slime-rancher": SLIME_TARGET,
};

function lookupGameTarget(key: string): GameBuildTarget | undefined {
  return Object.prototype.hasOwnProperty.call(GAME_TARGETS, key)
    ? GAME_TARGETS[key]
    : undefined;
}

export default defineConfig(({ mode }) => {
  const envGame = (process.env.VITE_GAME_ID ?? "").trim().toLowerCase();
  const modeLower = mode.trim().toLowerCase();
  const modeGame = lookupGameTarget(modeLower) ? modeLower : "";
  const explicitGame = modeGame || envGame;

  const {
    gameId: normalizedGameId,
    outDir,
    devPort,
    previewPort,
    htmlTitle,
  } = lookupGameTarget(explicitGame) ?? MINECRAFT_TARGET;
  const distDir = fileURLToPath(new URL(`./${outDir}`, import.meta.url));

  return {
    plugins: [
      react(),
      {
        name: "standalone-game-html",
        transformIndexHtml(html) {
          return html.replace(/<title>.*?<\/title>/, `<title>${htmlTitle}</title>`);
        },
        configureServer(server) {
          server.middlewares.use(rewriteRootToStandalone);
          server.middlewares.use(serveCatalog);
        },
        configurePreviewServer(server) {
          server.middlewares.use(serveCatalog);
        },
        async closeBundle() {
          const srcHtml = path.join(distDir, "standalone-game.html");
          const dstHtml = path.join(distDir, "index.html");
          try {
            await access(srcHtml);
            await rename(srcHtml, dstHtml);
          } catch {
            // Ignore when running dev server or if already named index.html.
          }
        },
      },
    ],
    ...(explicitGame
      ? {
          define: {
            "import.meta.env.VITE_GAME_ID": JSON.stringify(normalizedGameId),
          },
        }
      : null),
    resolve: { dedupe: ["react", "react-dom", "lucide-react"] },
    base: "./",
    clearScreen: false,
    build: {
      outDir,
      emptyOutDir: true,
      rollupOptions: {
        input: standaloneEntry,
      },
    },
    server: {
      host: "127.0.0.1",
      port: devPort,
      strictPort: true,
    },
    preview: {
      host: "127.0.0.1",
      port: previewPort,
      strictPort: true,
    },
  };
});
