# Licence

drevezak's licence, and the software it bundles. For anyone redistributing it, or building on it.

## drevezak

drevezak is released under **MIT No Attribution (MIT-0)**: use, copy, modify and redistribute it, for any purpose, without keeping a notice. See `LICENSE` in the repository.

## Third-party software

The app bundles third-party software under permissive licences (MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0 and similar; CC BY 4.0 and SIL OFL 1.1 for this manual's icons and their font; never GPL or AGPL). Their notices ship with every build:

| Build | Notices |
|---|---|
| Web version | `THIRD-PARTY-NOTICES.txt`, next to the page; the Help dialog links to it |
| Installers | `THIRD-PARTY-NOTICES`, next to the app |

They cover the Rust crates of the solver, the npm packages of the interface, and this documentation's theme, scripts and fonts: Sphinx (BSD-2-Clause), the PyData Sphinx Theme (BSD-3-Clause) with Bootstrap (MIT) and Font Awesome Free (icons CC BY 4.0, fonts SIL OFL 1.1, code MIT), Pygments (BSD-2-Clause), accessible-pygments (BSD-3-Clause), MyST-NB (BSD-3-Clause), MathJax (Apache-2.0).

## Designs and drivers

- **Built-in drivers**: the values come from manufacturers' datasheets, or published measurements.
- **Enclosure types**: the X1 follows Rog Mogale's layout; the MTB follows Marc.O's MTB-246 layout; the F1's preset reproduces the F1 InfraBass plan's outside dimensions. Their designers' plans remain theirs: drevezak simulates the layouts, it does not ship the plans.
