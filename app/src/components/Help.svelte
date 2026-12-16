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
    <p>This is a summary: <b>Help → Manual</b> (F1) is the full manual.</p>

    <h3>Using it</h3>
    <ul>
      <li><b>Enclosure type and preset</b> in the Enclosure panel, top left. Classic types (sealed, vented, bandpass) take net volumes and tunings; the others take dimensions. <b>Browse…</b> (Ctrl+P) finds any design, with a preview.</li>
      <li><b>Parameters</b> on the left: drag a slider or type a value. Hover a label for what it does.</li>
      <li><b>Section</b>: drag the red handles. Every change updates the read-outs, warnings, diagram, 3D view and charts at once.</li>
      <li><b>Linked views</b>: hover a part of the section (a chamber, a vent, a driver) to light up the elements that simulate it in the diagram, and the part in 3D; hover a diagram element for the reverse.</li>
      <li><b>Snapshots</b> keep a design's curves, dashed, while you change it. <b>Overlay</b> shows 1, 2, 4 and 8 cabinets.</li>
      <li><b>Charts</b>: the corner button or a double-click opens one full screen, still live as you change the design. Drag a box to zoom, wheel to zoom the frequency (Shift: the level), right-drag to pan, double-click to fit, Esc to close.</li>
      <li><b>File</b> menu: new, open, save, and private designs in builds that have them. <b>Undo</b> Ctrl+Z, <b>redo</b> Ctrl+Shift+Z or Ctrl+Y, <b>save</b> Ctrl+S, <b>open</b> Ctrl+O. A project file stores the driver's values too.</li>
      <li><b>Drivers</b>: edit one, save it to your drivers, or import a <code>drivers.json</code> list.</li>
      <li><b>Your own enclosures</b>: New… in the Enclosure panel writes one in drevezak's description language, from a template, with the section, 3D view and diagram following as you type. The declaration under the cursor lights up in every view; hover the preview to mark a part's declaration, click to jump to it. Errors show in the text and under it. Completions come as you type (Ctrl+Space anywhere); typing <code>(</code> shows the function's arguments (Ctrl+Shift+Space to reopen, Esc to close); hover a name, keyword or unit for its docs and current value. Save adds it to the Enclosure panel's menu; Edit… reopens it, Remove takes it out of your enclosures. On a built-in type, Edit a copy… opens it in the language as a new type of yours, with the current values. A project file carries the enclosures it uses.</li>
    </ul>

    <h3>What is simulated</h3>
    <ul>
      <li>The acoustic diagram shows the exact network solved, element by element: hover a symbol for its model.</li>
      <li>Chambers are lumped volumes. Ducts and tapered (Par) segments are exact lossless transmission lines, so pipe resonances show. Openings radiate as flanged pistons into half-space; outlets add up as if at one point.</li>
      <li>Drivers follow the Thiele-Small model with a plain voice-coil inductance. N cabinets packed together are one cabinet with N times the drivers and openings.</li>
      <li><b>Range</b>: up to 20 kHz, but the model is meant for the bass. Higher up it leaves out what dominates there: standing waves inside chambers, cone breakup, the voice coil's lossy inductance (a plain one makes the top end fall too fast), interference between outlets, and baffle diffraction.</li>
      <li><b>Losses</b> follow Small: leakage Ql on vented chambers, vent loss Qp on vents, both defined at the chamber's tuning. Not modelled: stuffing, duct friction, cabinet-wall vibration, diffraction, port compression.</li>
    </ul>

    <h3>Stack tab</h3>
    <ul>
      <li><b>Designs</b>: the current cabinet, live, and frozen copies of any design, added through the design browser (Add a design…, Ctrl+P). <b>Place</b> puts a cabinet of one on the ground.</li>
      <li><b>Front view</b>: drag cabinets; faces snap flush to each other and to the ground. Arrows nudge the selected one 10 mm (Shift: 100 mm), R turns it a quarter turn clockwise (Shift+R: anticlockwise), M mutes it, Del removes it. The left panel sets position, setback, facing, rotation and the gaps to the neighbours exactly. Hollow dots are openings facing away; dashed outlines, cabinets hidden behind others. A muted cabinet shows pale, with gray openings: it stays in the layout but the map and the mics do not hear it (its footprint on the map is dashed).</li>
      <li><b>Filters</b>: each cabinet has a high-pass and a low-pass before its amplifier, Linkwitz–Riley (12 to 48 dB/oct) or Butterworth (6 to 48 dB/oct), with the phase they add. "Same filters on all…" copies them to the other cabinets of the design. The front view shows each cabinet's passband.</li>
      <li><b>Map</b>: the sound field seen from above, on the plane at the height you choose (slider, or drag its line in the front view), at one frequency, in 3 dB bands from red (loud) through gray to blue (quiet). Click a footprint to select its cabinet. The menu under the frequency sets what surrounds the stack: a rigid ground, free field, or a room.</li>
      <li><b>Room</b>: a closed box, its walls set in the left panel in metres from the stack's front line, each surface with its own absorption coefficient (fairly hard surfaces, up to about 0.3, as at bass frequencies). The panel gives its reverberation time and the frequency below which single modes dominate. Turn it with Rotation, or the handle by its back wall on the map: it turns about the stack, which keeps its place in the room and faces another way (in a corner, along a side wall). Drag its walls on the map to move it. The map then shows the room, and the mics hear its modes: expect deep, narrow dips. Cabinets must be inside it; a mic outside is named and left out. Maps are computed on a background thread: coarse while you change things, fine once you stop.</li>
      <li><b>Mics</b>: double-click the map, or Add a mic, then drag it; the left panel sets its position and height exactly. The charts beside the map show the SPL, phase and group delay at each mic over the Cabinet tab's frequency range, the map's frequency marked. Phase and group delay leave out the time sound takes from the nearest opening, as a measurement's delay compensation does.</li>
      <li><b>Model</b>: every opening (cone, vent, mouth) radiates as a point source, at the drive level its design had in the Cabinet tab (a copy keeps the one it was copied with); the rigid ground adds its mirror image. The cabinets are solved together, every opening loading every other one, outdoors and in a room; the <b>debug</b> link's Disable coupling solves each design alone, to compare. Left out: directivity, the cabinets' faces as baffles, their shadow and diffraction, air absorption.</li>
      <li>The Cabinet tab's types run in the stack through their enclosure-language ports, which say where each opening is. In your own enclosures, give an open end an <code>at</code> for its position; without one it sits at the front's centre.</li>
    </ul>

    <h3>Units</h3>
    <p>mm, L, cm², Hz. SPL is at 1 m in half-space; impedance is what one cabinet's amplifier channel sees.</p>

    <h3>Licence</h3>
    <p>drevezak is released under MIT No Attribution (MIT-0). It bundles third-party software under permissive licences, listed with their notices in {#if isTauri}<code>THIRD-PARTY-NOTICES</code> next to the app{:else}<a href="THIRD-PARTY-NOTICES.txt" target="_blank">THIRD-PARTY-NOTICES</a>{/if}.</p>
    <div class="buttons"><button class="primary" onclick={onclose}>Close</button></div>
  </article>
</dialog>

<style>
  dialog { border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: var(--ink); max-width: min(680px, 96vw); padding: 0; }
  dialog::backdrop { background: rgba(0, 0, 0, 0.35); }
  article { padding: 16px 22px; line-height: 1.45; }
  h2 { margin: 0 0 6px; font-size: 17px; }
  h3 { margin: 14px 0 4px; font-size: 13px; }
  ul { margin: 0; padding-left: 18px; }
  li { margin: 3px 0; }
  p { margin: 4px 0; }
  .buttons { display: flex; justify-content: flex-end; margin-top: 12px; }
</style>
