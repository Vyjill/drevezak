<script lang="ts">
  // Cheap 3D: the section extruded along z. Panels and walls become slabs of their real
  // thickness, vents translucent volumes, drivers a basket and a magnet; the near side panel
  // is left off so the inside shows. A top view (section.plan) is stood up: its z becomes the
  // height, and the open side the top. Part `highlight` is drawn in the accent colour, its air
  // as a translucent volume. Rebuilt on every change; the camera is kept unless the enclosure
  // type changes.
  import { onMount } from "svelte";
  import * as THREE from "three";
  import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

  import type { Section, Shape } from "../lib/solver";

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

  const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

  const probe = document.createElement("canvas").getContext("2d");

  /** Returns CSS colour `color` as an opaque rgb() or #rrggbb that three.js parses. Goes through
   * a canvas because the minifier rewrites rgba() as #rrggbbaa, which three.js rejects. */
  function opaque(color: string): string {
    if (!probe) return color;
    probe.fillStyle = color;
    return String(probe.fillStyle).replace(/rgba\(([^)]+),\s*[\d.]+\)/, "rgb($1)");
  }

  /** The materials of the current build, disposed with it. */
  let materials: THREE.Material[] = [];

  function material(color: string, opacity = 1): THREE.Material {
    const c = new THREE.Color().setStyle(opaque(color));
    const m = new THREE.MeshStandardMaterial({ color: c, transparent: opacity < 1, opacity, roughness: 0.8, metalness: 0.05, depthWrite: opacity === 1 });
    materials.push(m);
    return m;
  }

  /** Returns the z ranges of `sh`: its own, or the whole depth. */
  const ranges = (sh: Shape, depth: number): [number, number][] => (sh.z?.length ? (sh.z as [number, number][]) : [[0, depth]]);

  function slab(a: number[], b: number[], thickness: number, z: [number, number], mat: THREE.Material): THREE.Mesh {
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const mesh = new THREE.Mesh(new THREE.BoxGeometry(Math.hypot(dx, dy), thickness, z[1] - z[0]), mat);
    mesh.position.set((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (z[0] + z[1]) / 2);
    mesh.rotation.z = Math.atan2(dy, dx);
    return mesh;
  }

  function prism(points: number[][], z: [number, number], mat: THREE.Material): THREE.Mesh {
    const shape = new THREE.Shape(points.map(([x, y]) => new THREE.Vector2(x, y)));
    const geo = new THREE.ExtrudeGeometry(shape, { depth: z[1] - z[0], bevelEnabled: false });
    const mesh = new THREE.Mesh(geo, mat);
    mesh.position.z = z[0];
    return mesh;
  }

  function rebuild(s: Section, highlight: string | null) {
    content.traverse((o) => {
      if (o instanceof THREE.Mesh) o.geometry.dispose();
    });
    content.clear();
    materials.forEach((m) => m.dispose());
    materials = [];
    // a top view's y runs from the front to the back: turn it so z points up and y away
    content.rotation.x = s.plan ? -Math.PI / 2 : 0;
    const mats = {
      panel: material(css("--panel")),
      wall: material(css("--wall")),
      warn: material(css("--critical")),
      port: material(css("--air-port"), 0.45),
      basket: material(css("--basket"), 0.9),
      magnet: material(css("--magnet")),
      lit: material(css("--accent")),
      litAir: material(css("--accent"), 0.5),
    };
    const t = s.thickness;
    for (const sh of s.shapes) {
      const lit = highlight !== null && sh.part === highlight;
      if (sh.kind === "panel" || sh.kind === "wall") {
        const mat = lit ? mats.lit : sh.warn ? mats.warn : mats[sh.kind];
        for (const z of ranges(sh, s.depth)) {
          for (let i = 1; i < sh.points.length; i++) content.add(slab(sh.points[i - 1], sh.points[i], t, z, mat));
        }
      } else if (sh.kind === "port" || (lit && (sh.kind === "front" || sh.kind === "rear"))) {
        for (const z of ranges(sh, s.depth)) content.add(prism(sh.points, z, lit ? mats.litAir : mats.port));
      }
    }
    // the far side panel, over the outer outline
    const [x0, y0, x1, y1] = outline(s);
    const back = new THREE.Mesh(new THREE.BoxGeometry(x1 - x0, y1 - y0, t), mats.panel);
    back.position.set((x0 + x1) / 2, (y0 + y1) / 2, -t / 2);
    content.add(back);
    for (const m of s.mounts) {
      const lit = highlight !== null && m.part === highlight;
      const n = new THREE.Vector3(m.normal[0], m.normal[1], 0).normalize();
      const q = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), n);
      const r = m.cutout / 2;
      for (const z of m.z) {
        const base = new THREE.Vector3(m.centre[0], m.centre[1], z);
        const basket = new THREE.Mesh(new THREE.CylinderGeometry(0.38 * r, r, 0.6 * m.depth, 32, 1, true), lit ? mats.lit : mats.basket);
        basket.quaternion.copy(q);
        basket.position.copy(base.clone().addScaledVector(n, 0.3 * m.depth));
        const magnet = new THREE.Mesh(new THREE.CylinderGeometry(0.47 * r, 0.47 * r, 0.4 * m.depth, 32), lit ? mats.lit : mats.magnet);
        magnet.quaternion.copy(q);
        magnet.position.copy(base.clone().addScaledVector(n, 0.8 * m.depth));
        content.add(basket, magnet);
      }
    }
  }

  /** The outer outline of the panels: x0, y0, x1, y1. */
  function outline(s: Section): [number, number, number, number] {
    const p = s.shapes.filter((x) => x.kind === "panel").flatMap((x) => x.points);
    const xs = p.map((q) => q[0]);
    const ys = p.map((q) => q[1]);
    const h = s.thickness / 2;
    return [Math.min(...xs) - h, Math.min(...ys) - h, Math.max(...xs) + h, Math.max(...ys) + h];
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
      materials.forEach((m) => m.dispose());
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
