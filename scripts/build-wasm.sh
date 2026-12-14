#!/bin/sh
# Builds drevezak-wasm into crates/drevezak-wasm/pkg: an ES module with its .wasm and .d.ts,
# usable from the browser, Vite and Node (`"drevezak-wasm": "file:../crates/drevezak-wasm/pkg"`).
# Needs: rustup target wasm32-unknown-unknown, and wasm-bindgen-cli at the version in Cargo.lock.
set -eu
cd "$(dirname "$0")/.."
out=crates/drevezak-wasm/pkg

cargo build -p drevezak-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir "$out" target/wasm32-unknown-unknown/release/drevezak_wasm.wasm
cat > "$out/package.json" <<JSON
{
  "name": "drevezak-wasm",
  "version": "0.1.0",
  "type": "module",
  "main": "drevezak_wasm.js",
  "types": "drevezak_wasm.d.ts",
  "files": ["drevezak_wasm.js", "drevezak_wasm.d.ts", "drevezak_wasm_bg.wasm", "drevezak_wasm_bg.wasm.d.ts"]
}
JSON
ls -l "$out"
