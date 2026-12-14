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

// Tauri expects a fixed port and the dist/ folder; TAURI_ENV_* variables are set by `tauri dev/build`.
export default defineConfig({
  plugins: [svelte(), bundledPackages()],
  // the WASM package loads its .wasm through import.meta.url, which pre-bundling would break
  optimizeDeps: { exclude: ["drevezak-wasm"] },
  clearScreen: false,
  server: { port: 5173, strictPort: true, fs: { allow: [".."] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari15",
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
