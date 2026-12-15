<script lang="ts">
  // Two thumbs on one log-scale track: a low and a high value, as for a frequency range. Each
  // thumb is a native range input, so the keyboard works. The thumbs stop at round values,
  // 1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6 and 8 × 10ⁿ; a typed value in between shows at the nearest
  // stop. The owner clamps the values; the thumbs then follow its props.
  import { tick } from "svelte";

  interface Props {
    low: number;
    high: number;
    /** The values at the ends of the track. */
    min: number;
    max: number;
    /** Values labelled under the track. */
    marks: number[];
    label: string;
    unit: string;
    /** Called while a thumb moves, with the new values and the end that moved. */
    oninput: (low: number, high: number, moved: "min" | "max") => void;
    /** Called when a thumb is let go. */
    onend: () => void;
  }
  let { low, high, min, max, marks, label, unit, oninput, onend }: Props = $props();

  const SERIES = [1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8];

  /** Returns the round values from `min` to `max`. */
  function series(min: number, max: number): number[] {
    const out = [];
    for (let n = Math.floor(Math.log10(min)); n <= Math.log10(max); n++) {
      for (const m of SERIES) {
        const v = Number((m * 10 ** n).toPrecision(2));
        if (v >= min && v <= max) out.push(v);
      }
    }
    return out;
  }

  const stops = $derived(series(min, max));
  /** Returns the index of the stop nearest to `v`, on a log scale. */
  const nearest = (v: number) =>
    stops.reduce((best, s, i) => (Math.abs(Math.log(s / v)) < Math.abs(Math.log(stops[best] / v)) ? i : best), 0);
  /** Returns where `v` shows along the track, in percent. */
  const at = (v: number) => (nearest(v) / (stops.length - 1)) * 100;
  const short = (v: number) => (v >= 1000 ? `${v / 1000}k` : `${v}`);

  async function slide(e: Event, moved: "min" | "max") {
    const input = e.target as HTMLInputElement;
    const v = stops[Number(input.value)];
    oninput(moved === "min" ? v : low, moved === "max" ? v : high, moved);
    // a clamped value leaves the props as they were: put the thumb back by hand
    await tick();
    input.value = String(nearest(moved === "min" ? low : high));
  }
</script>

<div class="range" role="group" aria-label={label}>
  <div class="track"><div class="fill" style:left="{at(low)}%" style:right="{100 - at(high)}%"></div></div>
  {#each [["min", low, "lowest"], ["max", high, "highest"]] as const as [end, v, name] (end)}
    <input
      type="range"
      min="0"
      max={stops.length - 1}
      step="1"
      value={nearest(v)}
      oninput={(e) => slide(e, end)}
      onchange={onend}
      aria-label="{label}: {name}"
      aria-valuetext="{v} {unit}"
    />
  {/each}
  <div class="marks" aria-hidden="true">
    {#each marks as m (m)}<span style:left="{at(m)}%">{short(m)}</span>{/each}
  </div>
</div>

<style>
  /* thumbs are 14 px: the track and the marks are inset by half of it, as the thumbs' centres */
  .range { position: relative; height: 32px; }
  .track { position: absolute; left: 7px; right: 7px; top: 8px; height: 4px; border-radius: 2px; background: var(--border); }
  .fill { position: absolute; top: 0; bottom: 0; border-radius: 2px; background: var(--accent); }
  input { position: absolute; inset: 0 0 auto; width: 100%; height: 20px; margin: 0; background: none; appearance: none; pointer-events: none; }
  input:focus-visible { outline: none; }
  input::-webkit-slider-thumb {
    appearance: none; pointer-events: auto; cursor: pointer;
    width: 14px; height: 14px; border-radius: 50%; border: 2px solid var(--surface); background: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  input::-moz-range-thumb {
    pointer-events: auto; cursor: pointer;
    width: 10px; height: 10px; border-radius: 50%; border: 2px solid var(--surface); background: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  input:focus-visible::-webkit-slider-thumb { box-shadow: 0 0 0 1px var(--accent), 0 0 0 4px color-mix(in srgb, var(--accent) 35%, transparent); }
  input:focus-visible::-moz-range-thumb { box-shadow: 0 0 0 1px var(--accent), 0 0 0 4px color-mix(in srgb, var(--accent) 35%, transparent); }
  .marks { position: absolute; left: 7px; right: 7px; top: 19px; font-size: 10px; color: var(--ink-2); }
  .marks span { position: absolute; transform: translateX(-50%); }
</style>
