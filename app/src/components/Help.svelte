<script lang="ts">
  // What the app does, how to drive it, what is simulated, and the licences.
  import { isTauri } from "../lib/storage";

  let { onclose }: { onclose: () => void } = $props();
  let dialog: HTMLDialogElement;
  $effect(() => dialog.showModal());
</script>

<dialog bind:this={dialog} oncancel={onclose} onclick={(e) => e.target === dialog && onclose()} aria-label="Help">
  <article>
    <h2>drevezak</h2>
    <p>A loudspeaker-cabinet simulator in the spirit of Hornresp: pick an enclosure type and a driver, shape the cabinet, and read the response.</p>

    <h3>Using it</h3>
    <ul>
      <li><b>Enclosure type and preset</b> in the toolbar. Classic types (sealed, vented, bandpass) take net volumes and tunings; the others take dimensions.</li>
      <li><b>Parameters</b> on the left: drag a slider or type a value. Hover a label for what it does.</li>
      <li><b>Section</b>: drag the red handles. Every change updates the read-outs, warnings, diagram, 3D view and charts at once.</li>
      <li><b>Linked views</b>: hover a part of the section (a chamber, a vent, a driver) to light up the elements that simulate it in the diagram, and the part in 3D; hover a diagram element for the reverse.</li>
      <li><b>Snapshots</b> keep a design's curves, dashed, while you change it. <b>Overlay</b> shows 1, 2, 4 and 8 cabinets.</li>
      <li><b>Charts</b>: the corner button or a double-click opens one full screen, still live as you change the design. Drag a box to zoom, wheel to zoom the frequency (Shift: the level), right-drag to pan, double-click to fit, Esc to close.</li>
      <li><b>Undo</b> Ctrl+Z, <b>redo</b> Ctrl+Shift+Z or Ctrl+Y, <b>save</b> Ctrl+S, <b>open</b> Ctrl+O. A project file stores the driver's values too.</li>
      <li><b>Drivers</b>: edit one, save it to your drivers, or import a <code>drivers.json</code> list.</li>
      <li><b>Your own enclosures</b>: New enclosure… writes one in drevezak's description language, from a template, with the section, 3D view and diagram following as you type. The declaration under the cursor lights up in every view; hover the preview to mark a part's declaration, click to jump to it. Errors show in the text and under it. Completions come as you type (Ctrl+Space anywhere); typing <code>(</code> shows the function's arguments (Ctrl+Shift+Space to reopen, Esc to close); hover a name, keyword or unit for its docs and current value. Save adds it to the Enclosure menu; Edit enclosure… reopens it. A project file carries the enclosures it uses.</li>
    </ul>

    <h3>What is simulated</h3>
    <ul>
      <li>The acoustic diagram shows the exact network solved, element by element: hover a symbol for its model.</li>
      <li>Chambers are lumped volumes. Ducts and tapered (Par) segments are exact lossless transmission lines, so pipe resonances show. Openings radiate as flanged pistons into half-space; outlets add up as if at one point.</li>
      <li>Drivers follow the Thiele-Small model with a plain voice-coil inductance. N cabinets packed together are one cabinet with N times the drivers and openings.</li>
      <li><b>Range</b>: up to 20 kHz, but the model is meant for the bass. Higher up it leaves out what dominates there: standing waves inside chambers, cone breakup, the voice coil's lossy inductance (a plain one makes the top end fall too fast), interference between outlets, and baffle diffraction.</li>
      <li><b>Losses</b> follow Small: leakage Ql on vented chambers, vent loss Qp on vents, both defined at the chamber's tuning. Not modelled: stuffing, duct friction, cabinet-wall vibration, diffraction, port compression.</li>
    </ul>

    <h3>Units</h3>
    <p>mm, L, cm², Hz. SPL is at 1 m in half-space; impedance is what one cabinet's amplifier channel sees.</p>

    <h3>Licence</h3>
    <p>drevezak is released under MIT No Attribution (MIT-0). It bundles third-party software under permissive licences, listed with their notices in {#if isTauri}<code>THIRD-PARTY-NOTICES</code> next to the app{:else}<a href="THIRD-PARTY-NOTICES.txt" target="_blank">THIRD-PARTY-NOTICES</a>{/if}.</p>
    <div class="buttons"><button class="primary" onclick={onclose}>Close</button></div>
  </article>
</dialog>

<style>
  dialog { border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: var(--ink); max-width: 680px; padding: 0; }
  dialog::backdrop { background: rgba(0, 0, 0, 0.35); }
  article { padding: 16px 22px; line-height: 1.45; }
  h2 { margin: 0 0 6px; font-size: 17px; }
  h3 { margin: 14px 0 4px; font-size: 13px; }
  ul { margin: 0; padding-left: 18px; }
  li { margin: 3px 0; }
  p { margin: 4px 0; }
  .buttons { display: flex; justify-content: flex-end; margin-top: 12px; }
</style>
