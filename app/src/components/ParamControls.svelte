<script lang="ts">
  // The enclosure type's parameters, generated from its schema and grouped as it groups them.
  import { currentValues } from "../lib/project";
  import { schemaOf } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import Fold from "./Fold.svelte";
  import ParamRow from "./ParamRow.svelte";

  const schema = $derived(schemaOf(app.project.enclosure, app.project.sources));
  const values = $derived(currentValues(app.project));
  const groups = $derived.by(() => {
    const out = new Map<string, typeof schema.params>();
    for (const p of schema.params) out.set(p.group, [...(out.get(p.group) ?? []), p]);
    return [...out];
  });
</script>

{#each groups as [group, params] (group)}
  <Fold id="cabinet.param.{group}" title={group}>
    {#each params as p (p.key)}
      <ParamRow
        label={p.label}
        help={p.help}
        value={values[p.key]}
        min={p.min}
        max={p.max}
        step={p.step}
        scale={p.scale}
        unit={p.unit}
        onchange={(v) => app.setValues({ [p.key]: p.step === 1 && p.scale === 1 ? Math.round(v) : v })}
      />
    {/each}
  </Fold>
{/each}
