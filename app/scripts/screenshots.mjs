// Retakes the manual's screenshots (docs/sphinx/_static/screenshots) at 1440 × 900, from a dev
// server of its own that leaves the private designs out. Run after a visible UI change:
// `make screenshots`, then look at the images before committing them.
//
// Needs a Chromium: `npx playwright-core install chromium` once, or CHROME=/path/to/chrome.
// Each shot is a fixed sequence of clicks: when a label it looks for changes, it fails there.
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const app = fileURLToPath(new URL("..", import.meta.url));
const out = fileURLToPath(new URL("../../docs/sphinx/_static/screenshots/", import.meta.url));
const SETTLE = 1500; // ms for the solver, the workers and the charts to catch up

/** Starts the app's dev server with an empty private folder; returns it and its URL. */
async function serve(empty) {
  process.env.DREVEZAK_PRIVATE = empty;
  const server = await createServer({ root: app, logLevel: "error", server: { port: 5199, strictPort: false } });
  await server.listen();
  return [server, server.resolvedUrls.local[0]];
}

/** Selects the option of `select` whose label contains `text`. */
async function choose(select, text) {
  const value = await select.locator("option", { hasText: text }).first().getAttribute("value");
  await select.selectOption(value);
}

/** Cabinet tab: the Vented box; then the views of a horn, its mouth hovered. */
async function cabinet(page) {
  const enclosure = page.getByLabel("Enclosure type");
  await choose(enclosure, "Vented");
  await page.waitForTimeout(SETTLE);
  await page.screenshot({ path: join(out, "cabinet.png") });

  await choose(enclosure, "rear-loaded horn");
  await page.getByRole("tab", { name: "3D" }).click();
  await page.waitForTimeout(SETTLE);
  const views = page.locator(".views");
  const box = await views.locator(".section svg[role='img']").boundingBox();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
  await page.waitForTimeout(500);
  await views.screenshot({ path: join(out, "views.png") });
}

/** Stack tab: four Vented cabinets and two mics, then their map in 3D; then filters on all four; then a room. */
async function stack(page) {
  await choose(page.getByLabel("Enclosure type"), "Vented");
  await page.getByRole("tab", { name: "Stack" }).click();
  await page.waitForTimeout(800);
  for (let i = 0; i < 4; i++) await page.getByRole("button", { name: "Place" }).first().click();
  for (let i = 0; i < 2; i++) await page.getByRole("button", { name: "Add a mic" }).click();
  await page.keyboard.press("Escape");
  await page.mouse.move(1430, 890);
  await page.waitForTimeout(SETTLE * 2);
  await page.screenshot({ path: join(out, "stack.png") });

  await page.getByRole("tab", { name: "3D" }).click();
  await page.mouse.move(1430, 890);
  await page.waitForTimeout(SETTLE);
  await page.locator(".panel.map").screenshot({ path: join(out, "stack-3d.png") });
  await page.getByRole("tab", { name: "Map" }).click();

  await page.locator("g.cabinet rect").first().click();
  await choose(page.locator("select#highpass"), "BW 24");
  await page.getByLabel("High-pass frequency (Hz)").fill("35");
  await page.getByLabel("High-pass frequency (Hz)").press("Enter");
  await choose(page.locator("select#lowpass"), "LR 24");
  await page.getByLabel("Low-pass frequency (Hz)").fill("90");
  await page.getByLabel("Low-pass frequency (Hz)").press("Enter");
  await page.getByRole("button", { name: /^Same filters on all/ }).click();
  await page.mouse.move(1430, 890);
  await page.waitForTimeout(SETTLE * 2);
  await page.screenshot({ path: join(out, "stack-filters.png") });

  await page.getByRole("button", { name: /^Cabinet [0-9]+$/ }).click();
  await page.getByText("Impedance (Ω)", { exact: true }).first().waitFor();
  await page.waitForTimeout(SETTLE);
  await page.screenshot({ path: join(out, "stack-load.png") });
  await page.locator("#muted").check();
  await page.getByText("Muted. No drive impedance.").waitFor();
  await page.locator("#muted").uncheck();
  await page.getByRole("button", { name: "Mics", exact: true }).click();

  await page.keyboard.press("Escape");
  await page.getByLabel("Ground").selectOption("room");
  await page.mouse.move(1430, 890);
  await page.locator('.mics[aria-busy="false"] .uplot').first().waitFor({ timeout: 120_000 });
  await page.waitForTimeout(SETTLE);
  await page.screenshot({ path: join(out, "stack-room.png") });
}

/** Design browser: the X1 group open, one of its presets selected. */
async function designs(page) {
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Open a design" });
  await dialog.getByRole("treeitem", { name: /^X1/ }).click();
  await dialog.getByRole("treeitem", { name: /Taller box/ }).click();
  await page.waitForTimeout(SETTLE);
  await page.screenshot({ path: join(out, "designs.png") });
}

/** Enclosure editor: the slot-vented template, the cursor on its vent. */
async function editor(page) {
  await page.getByRole("group", { name: "Enclosure" }).getByRole("button", { name: "New…" }).click();
  await page.locator(".cm-editor").waitFor();
  await page.getByLabel("Start from a template").selectOption({ label: "Slot-vented box" });
  await page.waitForTimeout(SETTLE);
  await page.locator(".cm-line", { hasText: "vent port from cavity" }).click({ position: { x: 4, y: 4 } });
  await page.keyboard.press("Home");
  await page.mouse.move(1430, 890);
  await page.waitForTimeout(SETTLE);
  await page.screenshot({ path: join(out, "editor.png") });
}

const empty = mkdtempSync(join(tmpdir(), "drevezak-no-private-"));
const [server, url] = await serve(empty);
const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined });
try {
  mkdirSync(out, { recursive: true });
  for (const shoot of [cabinet, designs, stack, editor]) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, colorScheme: "light" });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(url, { waitUntil: "networkidle" });
    await shoot(page);
    if (errors.length) throw new Error(`${shoot.name}: ${errors.join("; ")}`);
    await page.close();
    console.log(`${shoot.name}: done`);
  }
} finally {
  await browser.close();
  await server.close();
  rmSync(empty, { recursive: true, force: true });
}
