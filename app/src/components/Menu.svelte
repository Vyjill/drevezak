<script lang="ts">
  // A dropdown menu: a button that opens a list of items, given as children: buttons with
  // role="menuitem" (a `kbd` in one shows its shortcut), `hr` separators, `p.heading` titles.
  // Choosing an item closes the list; so do Esc, Tab and a click outside. Arrow keys, Home and
  // End move between the items, and ArrowDown or ArrowUp on the closed button opens it.
  import { tick, type Snippet } from "svelte";

  /** `align`: the edge of the button the list lines up with; "end" for a menu at the right. */
  let {
    label,
    title,
    align = "start",
    children,
  }: { label: string; title?: string; align?: "start" | "end"; children: Snippet } = $props();
  let open = $state(false);
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let list = $state<HTMLDivElement>();
  /** How far the list moves right to stay on screen (px); a margin, which a translate would not
   * take out of the page's overflow. */
  let shift = $state(0);

  const items = () => [...(list?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not(:disabled)') ?? [])];

  /** Opens the list and focuses its item at `at` (negative: from the end). */
  async function show(at: number) {
    open = true;
    shift = 0;
    await tick();
    const r = list?.getBoundingClientRect();
    // the page's width: a phone's innerWidth grows with whatever overflows it
    if (r) shift = Math.max(8 - r.left, Math.min(0, document.documentElement.clientWidth - 8 - r.right));
    items().at(at)?.focus();
  }

  function hide(refocus: boolean) {
    open = false;
    if (refocus) trigger.focus();
  }

  function keydown(e: KeyboardEvent) {
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        show(e.key === "ArrowDown" ? 0 : -1);
      }
      return;
    }
    const all = items();
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    const go = (j: number) => {
      e.preventDefault();
      all.at(j % all.length)?.focus();
    };
    if (e.key === "ArrowDown") go(i + 1);
    else if (e.key === "ArrowUp") go(i - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(-1);
    else if (e.key === "Tab") hide(false);
    else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      hide(true);
    }
  }
</script>

<svelte:window onpointerdown={(e) => open && !root.contains(e.target as Node) && hide(false)} />

<!-- svelte-ignore a11y_no_static_element_interactions: the keys go to the button and the items inside -->
<div class="menu" bind:this={root} onkeydown={keydown}>
  <button bind:this={trigger} aria-haspopup="menu" aria-expanded={open} {title} onclick={() => (open ? hide(false) : show(0))}>{label} ▾</button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events: Enter and Space click the focused item -->
    <div
      class="list"
      class:end={align === "end"}
      role="menu"
      tabindex="-1"
      aria-label={label}
      bind:this={list}
      style:margin-left={align === "start" ? `${shift}px` : null}
      style:margin-right={align === "end" ? `${-shift}px` : null}
      onclick={(e) => (e.target as Element).closest('[role="menuitem"]') && hide(true)}
    >
      {@render children()}
    </div>
  {/if}
</div>

<style>
  .menu { position: relative; }
  .list {
    position: absolute; top: calc(100% + 4px); left: 0; z-index: 20; min-width: 200px; max-height: 70vh; overflow-y: auto;
    display: flex; flex-direction: column; padding: 4px;
    background: var(--surface); border: 1px solid var(--border); border-radius: 8px; box-shadow: 0 6px 20px rgba(0, 0, 0, 0.18);
  }
  .list.end { left: auto; right: 0; }
  .list :global([role="menuitem"]) {
    display: flex; gap: 24px; justify-content: space-between; text-align: left; white-space: nowrap; border: none; border-radius: 5px; padding: 4px 10px;
  }
  .list :global([role="menuitem"]:focus-visible), .list :global([role="menuitem"]:hover:not(:disabled)) { background: var(--surface-2); outline: none; }
  .list :global(kbd) { font: inherit; color: var(--ink-2); }
  .list :global(hr) { width: 100%; border: none; border-top: 1px solid var(--border); margin: 4px 0; }
  .list :global(p.heading) {
    margin: 4px 10px 2px; font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.04em; color: var(--ink-2);
  }
</style>
