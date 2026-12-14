#!/bin/sh
# Writes app/src-tauri/THIRD-PARTY-NOTICES.txt: the licences of everything the desktop app
# bundles (Rust crates in the shell and in the WASM solver, npm packages in the frontend).
# The release build ships it (app/src-tauri/tauri.release.conf.json).
# Needs: cargo-about, and `npm run build` done in app/ (it lists the bundled npm packages).
set -eu
cd "$(dirname "$0")/.."
out=app/src-tauri/THIRD-PARTY-NOTICES.txt

{
  printf 'drevezak bundles the third-party software below. Each part keeps its own licence.\n'
  printf 'drevezak itself is under MIT-0 (LICENSE). Sources of the Rust crates: https://crates.io\n'
  printf 'Sources of the npm packages: https://www.npmjs.com\n\n'
  printf '================================================================================\n'
  printf 'Desktop shell (Rust)\n'
  cargo about generate --locked -c about.toml -m app/src-tauri/Cargo.toml about.hbs
  printf '\n================================================================================\n'
  printf 'Solver (Rust, compiled to WebAssembly)\n'
  cargo about generate --locked -c about.toml -m crates/drevezak-wasm/Cargo.toml about.hbs
  printf '\n================================================================================\n'
  printf 'Frontend (npm)\n'
  node app/scripts/npm-notices.mjs
} > "$out"
echo "wrote $out"
