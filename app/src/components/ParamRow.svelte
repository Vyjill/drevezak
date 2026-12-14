<script lang="ts">
  // One numeric control: label with help, slider, typed value. Values are SI; the display
  // multiplies by `scale`. A slider move or a typed value is one undo step.
  import { app } from "../lib/state.svelte";

  interface Props {
    label: string;
    help: string;
    value: number;
    min: number;
    max: number;
    step: number;
    scale?: number;
    unit?: string;
    onchange: (v: number) => void;
  }
  let { label, help, value, min, max, step, scale = 1, unit = "", onchange }: Props = $props();

  const id = $props.id();
  const decimals = $derived(Math.max(0, -Math.floor(Math.log10(step) + 1e-9)));
  const shown = $derived(Number((value * scale).toFixed(decimals)));

  function slide(e: Event) {
    app.begin();
    onchange(Number((e.target as HTMLInputElement).value) / scale);
  }

  function typed(e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    if (!Number.isFinite(v)) return;
    app.change(() => onchange(v / scale));
  }
</script>

<div class="row">
  <label title={help} for="{id}-range">
    <span>{label}</span>
    <span class="help" aria-hidden="true">?</span>
  </label>
  <input
    id="{id}-range"
    type="range"
    min={min * scale}
    max={max * scale}
    {step}
    value={shown}
    oninput={slide}
    onchange={() => app.end()}
    aria-label={label}
    title={help}
  />
  <span class="value">
    <input type="number" {step} value={shown} onchange={typed} aria-label="{label} ({unit})" title={help} />
    <span class="unit">{unit}</span>
  </span>
</div>

<style>
  .row { display: grid; grid-template-columns: 1fr; gap: 2px; margin-bottom: 8px; }
  label { display: flex; gap: 6px; align-items: center; justify-content: space-between; color: var(--ink); }
  .row :global(input[type="range"]) { width: 100%; margin: 0; }
  .value { display: flex; align-items: center; gap: 4px; justify-self: end; margin-top: -2px; }
  .value input { width: 84px; text-align: right; }
  .unit { color: var(--ink-2); min-width: 22px; }
  .row { grid-template-columns: 1fr auto; grid-template-areas: "label value" "slider slider"; }
  label { grid-area: label; }
  .value { grid-area: value; }
  .row :global(input[type="range"]) { grid-area: slider; }
</style>
