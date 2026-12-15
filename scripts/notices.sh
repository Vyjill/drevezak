#!/bin/sh
# Writes the licences of everything an app build ships: Rust crates (the desktop shell, the
# WASM solver) and the npm packages in the frontend.
#   scripts/notices.sh       app/src-tauri/THIRD-PARTY-NOTICES.txt, which the desktop installers
#                            ship (app/src-tauri/tauri.release.conf.json);
#   scripts/notices.sh web   app/dist/THIRD-PARTY-NOTICES.txt, for the web version: no shell.
# Needs: cargo-about, and `npm run build` done in app/ (it lists the bundled npm packages).
set -eu
cd "$(dirname "$0")/.."
case "${1:-desktop}" in
  desktop) out=app/src-tauri/THIRD-PARTY-NOTICES.txt shell=yes ;;
  web) out=app/dist/THIRD-PARTY-NOTICES.txt shell=no ;;
  *) echo "usage: $0 [web]" >&2; exit 2 ;;
esac

{
  printf 'drevezak bundles the third-party software below. Each part keeps its own licence.\n'
  printf 'drevezak itself is under MIT-0 (LICENSE). Sources of the Rust crates: https://crates.io\n'
  printf 'Sources of the npm packages: https://www.npmjs.com\n\n'
  if [ "$shell" = yes ]; then
    printf '================================================================================\n'
    printf 'Desktop shell (Rust)\n'
    cargo about generate --locked -c about.toml -m app/src-tauri/Cargo.toml about.hbs
    printf '\n'
  fi
  printf '================================================================================\n'
  printf 'Solver (Rust, compiled to WebAssembly)\n'
  cargo about generate --locked -c about.toml -m crates/drevezak-wasm/Cargo.toml about.hbs
  printf '\n================================================================================\n'
  printf 'Frontend (npm)\n'
  node app/scripts/npm-notices.mjs
} > "$out"
echo "wrote $out"
