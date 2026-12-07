import { readFile } from "node:fs/promises";
import { defineConfig, type Connect } from "vite";
import react from "@vitejs/plugin-react";

const catalogPath = new URL("../public/launcher-catalog.json", import.meta.url);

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

export default defineConfig({
  plugins: [
    react(),
    {
      name: "local-launcher-catalog",
      configureServer(server) {
        server.middlewares.use(serveCatalog);
      },
      configurePreviewServer(server) {
        server.middlewares.use(serveCatalog);
      },
    },
  ],
  resolve: { dedupe: ["react", "react-dom", "lucide-react"] },
  base: "./",
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
  },
  preview: {
    host: "127.0.0.1",
    port: 4173,
    strictPort: true,
  },
});
