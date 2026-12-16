<script module lang="ts">
  /** The page the documentation last showed, so that it reopens there in this session. */
  let last = `${import.meta.env.BASE_URL}docs/index.html`;
</script>

<script lang="ts">
  // The manual (docs/sphinx, built into public/docs by `make docs`) in a frame, same-origin in
  // the browser and in the desktop app. Esc closes it, with the focus in the frame too.
  import { untrack } from "svelte";

  import { isTauri } from "../lib/storage";

  /** `at`: the page to open, relative to the manual's root; else the one shown last. */
  let { at, onclose }: { at?: string; onclose: () => void } = $props();
  let dialog: HTMLDialogElement;
  let frame: HTMLIFrameElement;
  const home = `${import.meta.env.BASE_URL}docs/index.html`;
  // read once: the frame then follows its own links
  const start = untrack(() => at);
  const src = start ? `${import.meta.env.BASE_URL}docs/${start}` : last;
  let shown = $state(src);
  $effect(() => dialog.showModal());

  /** Closes the documentation on Esc in page `doc`, unless the Esc closes one of the manual's own
   * dialogs (its search, its sidebars on a narrow window). Chromium closes that dialog before the
   * keydown arrives, WebKit may close it after: a dialog still open, or changed in this same task,
   * keeps the documentation open. Not `defaultPrevented`: Sphinx's search highlighting takes
   * every Esc. */
  function escCloses(doc: Document) {
    let changed = false;
    const watch = new MutationObserver(() => {
      changed = true;
      setTimeout(() => (changed = false));
    });
    for (const d of doc.querySelectorAll("dialog")) watch.observe(d, { attributeFilter: ["open"] });
    doc.addEventListener("keydown", (e) => e.key === "Escape" && !changed && !doc.querySelector("dialog[open]") && onclose());
  }

  /** Follows the frame to its new page: remembers it, and closes on Esc in it. Links out of the
   * app open in a new tab in the browser; the desktop app shows them as plain text, since it has
   * no browser to open them in, and its frame may only show the app's own pages. */
  function loaded() {
    const win = frame.contentWindow;
    if (!win) return;
    let page: string;
    try {
      page = win.location.href;
    } catch {
      return; // another origin: nothing to follow
    }
    last = shown = page;
    escCloses(win.document);
    for (const a of win.document.querySelectorAll<HTMLAnchorElement>("a[href]")) {
      if (a.origin === win.location.origin) continue;
      if (isTauri) a.removeAttribute("href");
      else a.target = "_blank";
    }
  }
</script>

<dialog bind:this={dialog} oncancel={onclose} aria-label="Documentation">
  <div class="layout">
    <header>
      <strong>Documentation</strong>
      <button onclick={() => frame.contentWindow?.history.back()} title="The previous page">Back</button>
      <button onclick={() => frame.contentWindow?.location.assign(home)} title="The first page">Contents</button>
      <span class="grow"></span>
      {#if !isTauri}<a href={shown} target="_blank" rel="noopener">Open in a new tab</a>{/if}
      <button onclick={onclose} title="Close (Esc)">Close</button>
    </header>
    <iframe bind:this={frame} {src} title="drevezak documentation" onload={loaded}></iframe>
  </div>
</dialog>

<style>
  dialog {
    width: 96vw; height: 94vh; max-width: 1280px; max-height: none; padding: 0;
    border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: var(--ink);
  }
  dialog::backdrop { background: rgba(0, 0, 0, 0.35); }
  .layout { display: grid; grid-template: auto minmax(0, 1fr) / minmax(0, 1fr); height: 100%; }
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  header a { white-space: nowrap; }
  .grow { flex: 1; }
  iframe { width: 100%; height: 100%; border: 0; background: #fff; }
</style>
