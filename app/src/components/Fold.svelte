<script lang="ts">
  // A section of a side panel that folds: a group of cards, or one card. Its title toggles it;
  // the choice is kept with the display preferences (lib/display), by `id`.
  import type { Snippet } from "svelte";
  import { display, setFolded } from "../lib/display.svelte";

  let {
    id,
    title,
    group = false,
    note = "",
    children,
  }: {
    /** Where its state is kept: "cabinet.driver". */
    id: string;
    title: string;
    /** A group of cards (a title over them), rather than one card. */
    group?: boolean;
    /** What it holds, in a few words, shown beside the title while folded. */
    note?: string;
    children: Snippet;
  } = $props();

  const open = $derived(!display.folded.includes(id));
</script>

<details class={group ? "group" : "panel"} aria-label={title} {open} ontoggle={(e) => setFolded(id, !e.currentTarget.open)}>
  <summary>
    {#if group}<h2>{title}</h2>{:else}<h3>{title}</h3>{/if}
    {#if note && !open}<span class="note">{note}</span>{/if}
  </summary>
  {#if group}<div class="cards">{@render children()}</div>{:else}{@render children()}{/if}
</details>

<style>
  summary { list-style: none; cursor: pointer; display: flex; align-items: center; gap: 7px; min-width: 0; user-select: none; }
  summary::-webkit-details-marker { display: none; }
  summary::before {
    content: ""; flex: none; width: 5px; height: 5px; margin: 0 1px;
    border-right: 1.5px solid var(--ink-2); border-bottom: 1.5px solid var(--ink-2);
    transform: rotate(-45deg); transition: transform 0.12s;
  }
  details[open] > summary::before { transform: translateY(-2px) rotate(45deg); }
  summary:hover h2, summary:hover h3 { color: var(--ink); }
  summary:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; border-radius: 3px; }
  h2, h3 { margin: 0; font-size: 11px; text-transform: uppercase; letter-spacing: 0.04em; }
  .note { margin-left: auto; min-width: 0; font-size: 11px; color: var(--ink-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  .group > summary { padding: 2px 2px 0; }
  .group[open] > summary { margin-bottom: 6px; }
  .group h2 { font-size: 12px; font-weight: 700; color: var(--ink); }
  .cards { display: flex; flex-direction: column; gap: 8px; }

  h3 { font-weight: 600; color: var(--ink-2); }
  .panel[open] > summary { margin-bottom: 8px; }

  /* Narrow screens: the side panel flows in columns (App.svelte), cards whole within them. */
  @media (max-width: 900px) {
    .group > summary { break-after: avoid; }
    .cards { display: block; }
    .cards > :global(*) { margin-bottom: 8px; break-inside: avoid; }
  }
</style>
