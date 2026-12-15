import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig, type Plugin } from "vite";

/** Emits bundled-packages.json: the folder, relative to app/, of every npm package whose code
 * is in the bundle. scripts/notices.sh reads it to list exactly the licences the app ships. */
function bundledPackages(): Plugin {
  return {
    name: "bundled-packages",
    apply: "build",
    generateBundle(_, bundle) {
      const dirs = new Set<string>();
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk") continue;
        for (const id of chunk.moduleIds) {
          const m = id.replaceAll("\\", "/").match(/^.*\/node_modules\/(?:@[^/]+\/)?[^/]+/);
          if (m) dirs.add(m[0].slice(m[0].indexOf("node_modules/")));
        }
      }
      this.emitFile({ type: "asset", fileName: "bundled-packages.json", source: JSON.stringify([...dirs].sort(), null, 1) });
    },
  };
}

/** Serves the project files (*.json) of a private folder as `virtual:private-designs`, for
 * designs built from plans that must stay out of the repo. The folder is $DREVEZAK_PRIVATE, or
 * drevezak-private next to the repo; without it there are none (as in CI). Their contents go
 * into the bundle: do not share a build made with them. */
function privateDesigns(): Plugin {
  const id = "virtual:private-designs";
  const dir = resolve(process.env.DREVEZAK_PRIVATE ?? fileURLToPath(new URL("../../drevezak-private", import.meta.url)));
  return {
    name: "private-designs",
    resolveId: (source) => (source === id ? `\0${id}` : undefined),
    load(source) {
      if (source !== `\0${id}`) return;
      const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".json")).sort() : [];
      for (const f of files) this.addWatchFile(join(dir, f));
      const designs = files.map((f) => ({ name: basename(f, ".json"), text: readFileSync(join(dir, f), "utf8") }));
      return `export default ${JSON.stringify(designs)};`;
    },
  };
}

/** Checks for the documentation, which `make docs` builds into public/docs: a build without it
 * fails, and the dev server answers its pages with how to build it. */
function documentation(): Plugin {
  const index = fileURLToPath(new URL("public/docs/index.html", import.meta.url));
  const missing = "No documentation in app/public/docs: build it with `make docs` (node scripts/build-docs.mjs)";
  let building = false;
  return {
    name: "documentation",
    configResolved: (config) => void (building = config.command === "build"),
    buildStart() {
      if (building && !existsSync(index)) this.error(missing);
    },
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (!req.url?.startsWith("/docs/") || existsSync(index)) return next();
        res.setHeader("Content-Type", "text/html; charset=utf-8");
        res.end(`<!doctype html><p style="font: 15px system-ui; margin: 2em">${missing.replaceAll("`", "")}, then reopen this window.</p>`);
      });
    },
  };
}

// Tauri expects a fixed port and the dist/ folder; TAURI_ENV_* variables are set by `tauri dev/build`.
export default defineConfig({
  plugins: [svelte(), bundledPackages(), privateDesigns(), documentation()],
  // the WASM package loads its .wasm through import.meta.url, which pre-bundling would break
  optimizeDeps: { exclude: ["drevezak-wasm"] },
  clearScreen: false,
  server: { port: 5173, strictPort: true, fs: { allow: [".."] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  // module workers: the stack's worker loads the WASM through import.meta.url, as the page does
  worker: { format: "es" },
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari15",
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
