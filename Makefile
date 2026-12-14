# Builds drevezak from the repo root, on Linux and on Windows. Prerequisites: README.md, "Run the app".
#   make gui     the desktop app: app/src-tauri/target/release/drevezak-app (.exe on Windows)
#   make wasm    the solver as an npm package: crates/drevezak-wasm/pkg
#   make clean   removes every build output; keeps app/node_modules
#
# Every recipe line must run in both sh and cmd.exe (GNU make on Windows uses cmd.exe unless it
# finds sh.exe): Node does what a shell would, and node -e code is in double quotes, without $.

ifeq ($(OS),Windows_NT)
EXE := .exe
else
# Node 22: the newest one nvm installed, if any, else the node on the PATH. On Windows,
# nvm-windows switches the node on the PATH itself.
NODE22 := $(shell ls -d $(or $(NVM_DIR),$(HOME)/.nvm)/versions/node/v22.*/bin 2>/dev/null | sort -V | tail -n 1)
export PATH := $(if $(NODE22),$(NODE22):)$(PATH)
endif

.PHONY: gui wasm clean check-node

gui: check-node wasm app/node_modules/.package-lock.json
	cd app && npm run tauri -- build --no-bundle
	@echo Built app/src-tauri/target/release/drevezak-app$(EXE)

wasm:
	node scripts/build-wasm.mjs

# npm ci only when the dependencies changed; it needs the WASM package, which app/ links to.
app/node_modules/.package-lock.json: app/package.json app/package-lock.json | check-node wasm
	cd app && npm ci

clean:
	cargo clean
	cargo clean --manifest-path app/src-tauri/Cargo.toml
	node -e "for (const p of process.argv.slice(1)) require('fs').rmSync(p, { recursive: true, force: true })" crates/drevezak-wasm/pkg app/dist app/src-tauri/gen app/src-tauri/THIRD-PARTY-NOTICES.txt

# Vite needs Node >= 22.12: fail early, with a hint, rather than deep inside the build.
check-node:
	@node -e "const [a, b] = process.versions.node.split('.').map(Number); if (a < 22 || (a === 22 && b < 12)) { console.error('Needs Node >= 22.12, found ' + process.version + ': install it with nvm'); process.exit(1) }"
