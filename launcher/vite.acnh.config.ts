import { readFile, rename, access } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { defineConfig, type Connect } from "vite";
import react from "@vitejs/plugin-react";

const catalogPath = new URL("../public/launcher-catalog.json", import.meta.url);
const standaloneEntry = fileURLToPath(
  new URL("./standalone-acnh.html", import.meta.url),
);
const distAcnhDir = fileURLToPath(new URL("./dist-acnh", import.meta.url));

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
      ? `/standalone-acnh.html?${query}`
      : "/standalone-acnh.html";
  }
  next();
};

export default defineConfig({
  plugins: [
    react(),
    {
      name: "acnh-standalone-html",
      configureServer(server) {
        server.middlewares.use(rewriteRootToStandalone);
        server.middlewares.use(serveCatalog);
      },
      configurePreviewServer(server) {
        server.middlewares.use(serveCatalog);
      },
      async closeBundle() {
        const srcHtml = `${distAcnhDir}/standalone-acnh.html`;
        const dstHtml = `${distAcnhDir}/index.html`;
        try {
          await access(srcHtml);
          await rename(srcHtml, dstHtml);
        } catch {
          // Ignore when running dev server or if already named index.html.
        }
      },
    },
  ],
  resolve: { dedupe: ["react", "react-dom", "lucide-react"] },
  base: "./",
  clearScreen: false,
  build: {
    outDir: "dist-acnh",
    emptyOutDir: true,
    rollupOptions: {
      input: standaloneEntry,
    },
  },
  server: {
    host: "127.0.0.1",
    port: 1421,
    strictPort: true,
  },
  preview: {
    host: "127.0.0.1",
    port: 4174,
    strictPort: true,
  },
});
