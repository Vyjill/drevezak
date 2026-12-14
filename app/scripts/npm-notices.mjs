// Prints the licence of every npm package whose code is in the frontend bundle, as listed by
// `vite build` in dist/bundled-packages.json (drevezak's own packages left out).
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const dirs = JSON.parse(readFileSync(join(app, "dist", "bundled-packages.json"), "utf8"));

/** Returns the text of the licence file in `dir`, or "" if it has none. */
function licenceText(dir) {
  const file = readdirSync(dir).find((f) => /^(licen[cs]e|copying)(\.|$)/i.test(f));
  return file ? readFileSync(join(dir, file), "utf8").trim() : "";
}

const packages = dirs
  .map((d) => ({ dir: join(app, d), pkg: JSON.parse(readFileSync(join(app, d, "package.json"), "utf8")) }))
  .filter(({ pkg }) => pkg.name !== "drevezak-wasm")
  .sort((a, b) => a.pkg.name.localeCompare(b.pkg.name));
for (const { dir, pkg } of packages) {
  console.log(`\n--------------------------------------------------------------------------------\n${pkg.name} ${pkg.version}: ${pkg.license}\n`);
  console.log(licenceText(dir) || `(no licence file in the package; its package.json declares ${pkg.license})`);
}
