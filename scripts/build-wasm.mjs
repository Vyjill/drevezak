// Builds drevezak-wasm into crates/drevezak-wasm/pkg: an ES module with its .wasm and .d.ts,
// usable from the browser, Vite and Node ("drevezak-wasm": "file:../crates/drevezak-wasm/pkg").
// Node rather than sh so that it runs on Windows too. Run from anywhere: node scripts/build-wasm.mjs
// Needs: rustup target wasm32-unknown-unknown, and wasm-bindgen-cli at the version in Cargo.lock.
import { execFileSync } from "node:child_process";
import { readdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = join(root, "crates", "drevezak-wasm", "pkg");
const run = (cmd, ...args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

run("cargo", "build", "-p", "drevezak-wasm", "--target", "wasm32-unknown-unknown", "--release");
run("wasm-bindgen", "--target", "web", "--out-dir", out, join(root, "target", "wasm32-unknown-unknown", "release", "drevezak_wasm.wasm"));
const files = ["drevezak_wasm.js", "drevezak_wasm.d.ts", "drevezak_wasm_bg.wasm", "drevezak_wasm_bg.wasm.d.ts"];
const pkg = { name: "drevezak-wasm", version: "0.1.0", license: "MIT-0", type: "module", main: files[0], types: files[1], files };
writeFileSync(join(out, "package.json"), JSON.stringify(pkg, null, 2) + "\n");
for (const f of readdirSync(out)) console.log(`${String(statSync(join(out, f)).size).padStart(9)}  ${f}`);
