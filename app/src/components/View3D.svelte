<script lang="ts">
  // Cheap 3D: the section extruded along z (lib/model3d), the near side panel left off so the
  // inside shows. A top view (section.plan) is stood up: its z becomes the height, and the
  // open side the top. Part `highlight` is drawn in the accent colour, its air as a
  // translucent volume. Rebuilt on every change; the camera is kept unless the enclosure type
  // changes.
  import { onMount } from "svelte";
  import * as THREE from "three";
  import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

  import { cabinetModel, disposeModel, disposePalette, outline, palette, type Palette } from "../lib/model3d";
  import type { Section } from "../lib/solver";

  let { section, kind, highlight = null }: { section: Section; kind: string; highlight?: string | null } = $props();

  let host: HTMLDivElement;
  let renderer: THREE.WebGLRenderer | null = null;
  let camera: THREE.PerspectiveCamera;
  let controls: OrbitControls;
  const scene = new THREE.Scene();
  const content = new THREE.Group();
  scene.add(content);
  let framed = "";
  let failed = $state(false);

  /** The palette of the current build, disposed with it. */
  let mats: Palette | null = null;

  function rebuild(s: Section, highlight: string | null) {
    disposeModel(content);
    content.clear();
    if (mats) disposePalette(mats);
    mats = palette();
    // a top view's y runs from the front to the back: turn it so z points up and y away
    content.rotation.x = s.plan ? -Math.PI / 2 : 0;
    content.add(cabinetModel(s, mats, false, highlight));
  }

  function frame(s: Section) {
    const [x0, y0, x1, y1] = outline(s);
    const centre = new THREE.Vector3((x0 + x1) / 2, (y0 + y1) / 2, s.depth / 2).applyEuler(content.rotation);
    const radius = Math.hypot(x1 - x0, y1 - y0, s.depth) / 2;
    const half = THREE.MathUtils.degToRad(camera.fov / 2);
    const fit = Math.min(Math.tan(half), Math.tan(half) * camera.aspect);
    const distance = (0.85 * radius) / Math.sin(Math.atan(fit));
    camera.position.copy(centre).add(new THREE.Vector3(0.9, 0.6, 1.6).normalize().multiplyScalar(distance));
    camera.near = distance / 100;
    camera.far = distance * 10;
    camera.updateProjectionMatrix();
    controls.target.copy(centre);
    controls.update();
  }

  const render = () => renderer?.render(scene, camera);

  function resize() {
    if (!renderer) return;
    const w = host.clientWidth;
    const h = host.clientHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(h, 1);
    camera.updateProjectionMatrix();
    render();
  }

  $effect(() => {
    const [s, k, h] = [section, kind, highlight];
    if (!renderer) return;
    rebuild(s, h);
    if (framed !== k) {
      framed = k;
      frame(s);
    }
    render();
  });

  onMount(() => {
    try {
      // the drawing stays readable between frames, for its PNG export
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
    } catch {
      failed = true;
      return;
    }
    renderer.setPixelRatio(devicePixelRatio);
    host.appendChild(renderer.domElement);
    camera = new THREE.PerspectiveCamera(35, 1, 0.01, 100);
    controls = new OrbitControls(camera, renderer.domElement);
    controls.addEventListener("change", render);
    scene.add(new THREE.HemisphereLight(0xffffff, 0x666666, 1.6));
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    sun.position.set(2, 3, 4);
    scene.add(sun);
    rebuild(section, highlight);
    resize();
    framed = kind;
    frame(section);
    const ro = new ResizeObserver(resize);
    ro.observe(host);
    return () => {
      ro.disconnect();
      controls.dispose();
      disposeModel(content);
      if (mats) disposePalette(mats);
      renderer?.dispose();
      renderer = null;
    };
  });
</script>

<figure class="panel">
  <figcaption>3D: the section extruded, near side open. Drag to orbit, scroll to zoom, right-drag to pan.</figcaption>
  <div class="host" bind:this={host}>
    {#if failed}<p class="muted">WebGL is not available.</p>{/if}
  </div>
</figure>

<style>
  figure { margin: 0; display: flex; flex-direction: column; height: 100%; min-height: 0; }
  figcaption { font-size: 12px; color: var(--ink-2); margin-bottom: 4px; }
  .host { flex: 1; min-height: 0; position: relative; }
  .host :global(canvas) { width: 100%; height: 100%; display: block; }
</style>
