// Display preferences, kept in this browser or app (localStorage), not in projects: how the
// curves are smoothed, on every chart that offers it, which side-panel sections are folded, and
// whether the Stack tab shows its map from above or in 3D.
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

interface Display {
  /** A key of SMOOTHINGS. */
  smoothing: string;
  /** The ids of the folded sections (components/Fold). */
  folded: string[];
  /** The Stack tab's map: from above, or the stack in 3D. */
  mapView: "map" | "3d";
}

function load(): Display {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      smoothing: SMOOTHINGS.some((x) => x.key === s.smoothing) ? s.smoothing : "none",
      folded: Array.isArray(s.folded) ? s.folded.filter((k: unknown) => typeof k === "string") : [],
      mapView: s.mapView === "3d" ? "3d" : "map",
    };
  } catch {
    return { smoothing: "none", folded: [], mapView: "map" };
  }
}

export const display = $state<Display>(load());

function save(): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(display));
  } catch {
    // private browsing: the choices last until the page closes
  }
}

/** Sets the smoothing to the one of key `k` and saves it. */
export function setSmoothing(k: string): void {
  display.smoothing = k;
  save();
}

/** Shows the Stack tab's map as `view` and saves it. */
export function setMapView(view: Display["mapView"]): void {
  display.mapView = view;
  save();
}

/** Folds the section of id `id` if `folded`, else unfolds it, and saves it. */
export function setFolded(id: string, folded: boolean): void {
  if (display.folded.includes(id) === folded) return;
  display.folded = folded ? [...display.folded, id] : display.folded.filter((k) => k !== id);
  save();
}

/**
 * Returns what smooths curves over `freqs` by the smoothing of key `k` (the display's, passed
 * so that callers depend on it): levels by their power, phases unwrapped, keeping their turns.
 * Unchanged when unsmoothed.
 */
export function smoother(freqs: ArrayLike<number> | null | undefined, k: string): Smoother {
  const how = of(k);
  if (how === null || !freqs) return unchanged;
  return { level: (db) => smooth(freqs, db, how), phase: (phase, _, unwrapped) => smoothPhase(freqs, unwrapped ?? phase, how, !!unwrapped) };
}
