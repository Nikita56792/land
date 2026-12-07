import { readFileSync } from "node:fs";
import { defineConfig, type ProxyOptions } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { validateCatalog } from "./shared/launcherCatalog";

// Expose only metadata for release files from the two catalog origins.
function releaseProbe(target: string): ProxyOptions {
  return {
    target,
    changeOrigin: true,
    rewrite: (path) => path.slice(path.indexOf("/releases/")),
    bypass(req) {
      if (req.method !== "HEAD") return false;
    },
    configure(proxy) {
      proxy.on("proxyRes", (response) => {
        response.headers["x-parhelio-probe"] = "1";
      });
    },
  };
}

const proxy = {
  "^/__mirror/global/releases/[A-Za-z0-9_.-]+$": releaseProbe(
    "https://dl.parhelio.ru",
  ),
  "^/__mirror/ru/releases/[A-Za-z0-9_.-]+$": releaseProbe(
    "https://parhelio-dl.s3.cloud.ru",
  ),
};

const launcherCatalog = new URL(
  "./public/launcher-catalog.json",
  import.meta.url,
);

export default defineConfig({
  base: "./",
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "validate-launcher-catalog",
      buildStart() {
        const catalog: unknown = JSON.parse(
          readFileSync(launcherCatalog, "utf8"),
        );
        if (!validateCatalog(catalog))
          this.error("Invalid public/launcher-catalog.json");
      },
    },
  ],
  server: { proxy },
  preview: { proxy },
});
