# Builds drevezak from the repo root, on Linux and on Windows. Prerequisites: README.md, "Run the app".
# `make help`, or plain `make`, lists the targets: each one's description is its `## ` comment.
# Give every new target one.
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

.PHONY: help gui web wasm docs screenshots clean distclean check-node

help: ## List the targets (the default)
	@node -e "for (const f of process.argv.slice(1)) for (const l of require('fs').readFileSync(f, 'utf8').split('\n')) { const m = l.match(/^([a-z-]+):.*?## (.*)/); if (m) console.log('  ' + m[1].padEnd(12) + m[2].trim()) }" $(MAKEFILE_LIST)

gui: check-node wasm docs app/node_modules/.package-lock.json ## Build the desktop app: app/src-tauri/target/release/drevezak-app (.exe on Windows)
	cd app && npm run tauri -- build --no-bundle
	@echo Built app/src-tauri/target/release/drevezak-app$(EXE)

web: check-node wasm docs app/node_modules/.package-lock.json ## Serve the app in a browser at http://localhost:5173, live reload (Ctrl+C stops it)
	cd app && npm run dev

wasm: ## Build the solver as the npm package the app imports: crates/drevezak-wasm/pkg
	node scripts/build-wasm.mjs

# Sphinx in its own venv, docs/sphinx/.venv, made on the first run.
docs: ## Build the documentation the app ships: app/public/docs (needs Python >= 3.10)
	node scripts/build-docs.mjs

# Its own dev server, without the private designs. Look at the images before committing them.
screenshots: check-node wasm app/node_modules/.package-lock.json ## Retake the manual's screenshots, 1440 x 900 (needs Chromium: npx playwright-core install chromium, or CHROME=path)
	cd app && node scripts/screenshots.mjs

# npm ci only when the dependencies changed; it needs the WASM package, which app/ links to.
app/node_modules/.package-lock.json: app/package.json app/package-lock.json | check-node wasm
	cd app && npm ci

clean: ## Remove the build outputs; keep app/node_modules
	cargo clean
	cargo clean --manifest-path app/src-tauri/Cargo.toml
	node -e "for (const p of process.argv.slice(1)) require('fs').rmSync(p, { recursive: true, force: true })" crates/drevezak-wasm/pkg app/dist app/src-tauri/gen app/src-tauri/THIRD-PARTY-NOTICES.txt app/public/docs docs/sphinx/_build

distclean: clean ## Also remove app/node_modules, the docs venv and Python leftovers (maturin's module, caches)
	node scripts/distclean.mjs

# Vite needs Node >= 22.12: fail early, with a hint, rather than deep inside the build.
check-node: ## Fail unless Node >= 22.12 (gui and web check it first)
	@node -e "const [a, b] = process.versions.node.split('.').map(Number); if (a < 22 || (a === 22 && b < 12)) { console.error('Needs Node >= 22.12, found ' + process.version + ': install it with nvm'); process.exit(1) }"
