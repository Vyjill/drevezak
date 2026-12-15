// Builds the documentation, docs/sphinx, into app/public/docs: Vite serves it in development and
// copies it into every build of the app, where the Documentation button opens it.
// - Sphinx runs in its own venv, docs/sphinx/.venv, made on the first run; its packages are
//   reinstalled when docs/sphinx/requirements.txt changes. The notebooks of the mathematics pages
//   run in it too.
// - MathJax comes from npm (docs/sphinx/package.json), installed again when its lockfile changes.
// - Sphinx builds into docs/sphinx/_build/html, then the HTML is copied: MyST-NB keeps the executed
//   notebooks next to the output folder, which must not be app/public.
// - Writes the licences of what the HTML ships (theme, scripts, MathJax) to
//   docs/sphinx/_build/notices.txt, which scripts/notices.sh appends.
// Node rather than sh so that it runs on Windows too. Run from anywhere: node scripts/build-docs.mjs
// Needs Python >= 3.10: python3, python or py on the PATH, or its path in $PYTHON.
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const docs = join(root, "docs", "sphinx");
const venv = join(docs, ".venv");
const build = join(docs, "_build");
const html = join(build, "html");
const out = join(root, "app", "public", "docs");
const python = join(venv, ...(process.platform === "win32" ? ["Scripts", "python.exe"] : ["bin", "python"]));
const run = (cmd, ...args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

/** The Python distributions whose files end up in the HTML: theme, scripts, styles. */
const SHIPPED = ["sphinx", "furo", "sphinx-basic-ng", "pygments", "snowballstemmer", "myst-nb"];

/** Prints each distribution named in argv: name, version, licence, then its licence files. */
const NOTICES = `
import importlib.metadata as m, sys
for name in sys.argv[1:]:
    d = m.distribution(name)
    classifiers = [c.split(" :: ")[-1] for c in d.metadata.get_all("Classifier") or [] if c.startswith("License ::")]
    licence = d.metadata.get("License-Expression") or ", ".join(classifiers)
    print("-" * 80)
    print(f"{d.metadata['Name']} {d.version}" + (f" ({licence})" if licence else ""))
    for f in d.files or []:
        if f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "AUTHORS")) or f.name.endswith(".LICENSE.txt"):
            print(f"\\n{f.name}:\\n")
            print(f.read_text(encoding="utf-8").strip())
    print()
`;

/** Furo's stylesheet bundles normalize.css, whose package carries no licence file of its own. */
const NORMALIZE = `${"-".repeat(80)}
normalize.css 8.0.1 (MIT), bundled in Furo's furo.css

The MIT License (MIT)

Copyright © Nicolas Gallagher and Jonathan Neal

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES
OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
`;

/** Returns the command of the first Python >= 3.10 found: $PYTHON, else python3, python, py -3. */
function findPython() {
  const candidates = process.env.PYTHON ? [[process.env.PYTHON]] : [["python3"], ["python"], ["py", "-3"]];
  for (const [cmd, ...args] of candidates) {
    const r = spawnSync(cmd, [...args, "-c", "import sys; print(sys.version_info >= (3, 10))"], { encoding: "utf8" });
    if (r.status === 0 && r.stdout.trim() === "True") return [cmd, ...args];
  }
  console.error("The documentation needs Python >= 3.10: put it on the PATH, or its path in PYTHON");
  process.exit(1);
}

if (!existsSync(python)) {
  const [cmd, ...args] = findPython();
  run(cmd, ...args, "-m", "venv", venv);
}
const requirements = join(docs, "requirements.txt");
const installed = join(venv, "requirements.txt");
if (!existsSync(installed) || readFileSync(installed, "utf8") !== readFileSync(requirements, "utf8")) {
  run(python, "-m", "pip", "install", "--quiet", "--disable-pip-version-check", "--upgrade", "-r", requirements);
  writeFileSync(installed, readFileSync(requirements));
}

const lock = join(docs, "package-lock.json");
const npmInstalled = join(docs, "node_modules", "installed-package-lock.json");
if (!existsSync(npmInstalled) || readFileSync(npmInstalled, "utf8") !== readFileSync(lock, "utf8")) {
  // npm is npm.cmd on Windows, which only a shell runs
  execFileSync("npm", ["ci", "--no-audit", "--no-fund", "--silent"], { cwd: docs, stdio: "inherit", shell: process.platform === "win32" });
  writeFileSync(npmInstalled, readFileSync(lock));
}

run(python, "-m", "sphinx", "-b", "html", "-q", "-W", "-d", join(build, "doctrees"), docs, html);
rmSync(out, { recursive: true, force: true });
cpSync(html, out, { recursive: true, filter: (src) => !src.endsWith(".map") && !src.endsWith(".buildinfo") });

const notices = execFileSync(python, ["-c", NOTICES, ...SHIPPED], { encoding: "utf8" });
const mathjax = JSON.parse(readFileSync(join(docs, "node_modules", "mathjax", "package.json"), "utf8"));
const mathjaxLicence = readFileSync(join(docs, "node_modules", "mathjax", "LICENSE"), "utf8").trim();
const MATHJAX = `${"-".repeat(80)}\nMathJax ${mathjax.version} (${mathjax.license}), es5/tex-svg-full.js\n\nLICENSE:\n\n${mathjaxLicence}\n`;
writeFileSync(join(build, "notices.txt"), notices + NORMALIZE + MATHJAX);
console.log(`Built ${out}`);
