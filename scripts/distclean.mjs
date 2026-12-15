// Removes what `make distclean` adds to `make clean`: the npm packages (the app's and the manual's),
// the documentation's venv, and the Python leftovers (the extension module `maturin develop` puts
// in python/drevezak, bytecode and pytest caches).
// Node rather than sh so that it runs on Windows too.
import { existsSync, readdirSync, rmSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const SKIP = new Set([".git", "node_modules", "target"]);

/** Yields every __pycache__ folder under `dir`, without entering .git, node_modules or target. */
function* pycaches(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (!e.isDirectory() || SKIP.has(e.name)) continue;
    const p = join(dir, e.name);
    if (e.name === "__pycache__") yield p;
    else yield* pycaches(p);
  }
}

const solver = join(root, "python", "drevezak");
const doomed = [
  join(root, "app", "node_modules"),
  join(root, "docs", "sphinx", ".venv"),
  join(root, "docs", "sphinx", "node_modules"),
  join(root, ".pytest_cache"),
  ...readdirSync(solver).filter((f) => /^_solver\..*\.(so|pyd)$/.test(f)).map((f) => join(solver, f)),
  ...pycaches(root),
];
for (const p of doomed.filter((p) => existsSync(p))) {
  rmSync(p, { recursive: true, force: true });
  console.log(`removed ${relative(root, p)}`);
}
