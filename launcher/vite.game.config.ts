import { access, readFile, rename } from "node:fs/promises";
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

export default defineConfig(({ mode }) => {
  const envGame = (process.env.VITE_GAME_ID ?? "").trim().toLowerCase();
  const modeLower = mode.trim().toLowerCase();
  const explicitGame =
    envGame ||
    (modeLower === "buckshot" ||
    modeLower === "buckshot-roulette" ||
    modeLower === "minecraft" ||
    modeLower === "minecraft-wiiu"
      ? modeLower
      : "");

  const isBuckshot =
    explicitGame === "buckshot-roulette" || explicitGame === "buckshot";
  const normalizedGameId = isBuckshot ? "buckshot-roulette" : "minecraft-wiiu";
  const outDir = isBuckshot ? "dist-buckshot" : "dist-minecraft";
  const distDir = fileURLToPath(new URL(`./${outDir}`, import.meta.url));
  const devPort = isBuckshot ? 1423 : 1422;
  const previewPort = isBuckshot ? 4176 : 4175;
  const htmlTitle = isBuckshot
    ? "Buckshot Roulette Wii U Builder"
    : "Minecraft Wii U Builder";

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
          const srcHtml = `${distDir}/standalone-game.html`;
          const dstHtml = `${distDir}/index.html`;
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
