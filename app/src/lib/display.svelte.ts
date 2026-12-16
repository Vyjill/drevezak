// Display preferences, kept in this browser or app (localStorage), not in projects: how the
// curves are smoothed, on every chart that offers it.
import { unchanged, type Smoother } from "./charts";
import { smooth, smoothPhase, type Smoothing } from "./solver";

const KEY = "drevezak.display";

/** The smoothings offered, by key: N for 1/N octave, as REW offers them. */
export const SMOOTHINGS: { key: string; label: string; help: string }[] = [
  { key: "none", label: "Unsmoothed", help: "No smoothing" },
  ...[48, 24, 12, 6, 3, 2, 1].map((n) => ({ key: String(n), label: `1/${n} oct`, help: `1/${n} octave` })),
  { key: "psychoacoustic", label: "Psychoacoustic", help: "1/3 octave below 100 Hz to 1/6 above 1 kHz, weighting the peaks" },
  { key: "erb", label: "ERB", help: "The ear's bandwidth: about an octave at 50 Hz, 1/3 at 200 Hz" },
];

/** Returns the smoothing of key `k`, null for none. */
const of = (k: string): Smoothing | null => (k === "none" ? null : /^\d+$/.test(k) ? Number(k) : (k as Smoothing));

function load(): string {
  try {
    const k = JSON.parse(localStorage.getItem(KEY) ?? "{}").smoothing;
    return SMOOTHINGS.some((s) => s.key === k) ? k : "none";
  } catch {
    return "none";
  }
}

export const display = $state({ smoothing: load() });

/** Sets the smoothing to the one of key `k` and saves it. */
export function setSmoothing(k: string): void {
  display.smoothing = k;
  try {
    localStorage.setItem(KEY, JSON.stringify(display));
  } catch {
    // private browsing: the choice lasts until the page closes
  }
}

/**
 * Returns what smooths curves over `freqs` by the smoothing of key `k` (the display's, passed
 * so that callers depend on it): levels by their power, phases unwrapped, keeping their turns.
 * Unchanged when unsmoothed.
 */
export function smoother(freqs: ArrayLike<number> | null | undefined, k: string): Smoother {
  const how = of(k);
  if (how === null || !freqs) return unchanged;
  return { level: (db) => smooth(freqs, db, how), phase: (phase) => smoothPhase(freqs, phase, how) };
}
