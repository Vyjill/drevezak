<script lang="ts">
  // The stack in 3D: each cabinet's model (lib/model3d, closed, as the Cabinet tab draws it)
  // outlined in its design's colour, the mics on stems, the ground or the room's walls, and
  // the map's plane coloured by the field (`shown`, the map FieldMap computed). Drag to orbit,
  // scroll to zoom towards the pointer, right-drag to pan; click a cabinet to select it,
  // double-click to frame everything again. The camera is kept while the stack changes, and
  // reframed when it moves into or out of a room.
  import { onMount } from "svelte";
  import * as THREE from "three";
  import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

  import { cabinetModel, disposeModel, disposePalette, palette, themeColour, type Palette } from "../lib/model3d";
  import type { StackCabinet } from "../lib/solver";
  import { BAND_COLOURS, BAND_DB, box, fromRoom, micName, place, roomCorners, roomOf, type ShownMap, type StackItem } from "../lib/stack";
  import { app } from "../lib/state.svelte";

  let {
    shapes,
    shown,
    top,
    selected = $bindable(),
  }: { shapes: StackCabinet[]; shown: ShownMap | null; top: number; selected: number | null } = $props();

  const stack = $derived(app.project.stack);
  const field = $derived(stack.field);
  const room = $derived(roomOf(field));

  let host: HTMLDivElement;
  let renderer: THREE.WebGLRenderer | null = null;
  let camera: THREE.PerspectiveCamera;
  let controls: OrbitControls;
  const scene = new THREE.Scene();
  const ground = new THREE.Group();
  const cabinets = new THREE.Group();
  const marks = new THREE.Group();
  const plane = new THREE.Group();
  scene.add(ground, cabinets, marks, plane);
  let failed = $state(false);
  let framed: boolean | null = null;

  const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

  /** Disposes the geometries, materials and textures under `g`, and empties it. */
  function empty(g: THREE.Group) {
    g.traverse((o) => {
      if (o instanceof THREE.Mesh || o instanceof THREE.LineSegments || o instanceof THREE.Line || o instanceof THREE.Sprite) {
        o.geometry.dispose();
        const m = o.material as THREE.Material & { map?: THREE.Texture | null };
        m.map?.dispose();
        m.dispose();
      }
    });
    g.clear();
  }

  /** Returns lines through `points` taken in pairs, in `color`. */
  function segments(points: number[][], color: THREE.Color, opacity = 1): THREE.LineSegments {
    const geo = new THREE.BufferGeometry().setFromPoints(points.map(([x, y, z]) => new THREE.Vector3(x, y, z)));
    return new THREE.LineSegments(geo, new THREE.LineBasicMaterial({ color, transparent: true, opacity }));
  }

  /** Returns `text` as a sprite of constant size on screen, in `color`, its bottom centre at `at`. */
  function label(text: string, color: string, at: THREE.Vector3): THREE.Sprite {
    const c = document.createElement("canvas");
    [c.width, c.height] = [96, 48];
    const g = c.getContext("2d")!;
    g.font = `600 30px ${css("--font") || "sans-serif"}`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.lineWidth = 6;
    g.strokeStyle = css("--surface");
    g.strokeText(text, 48, 26);
    g.fillStyle = color;
    g.fillText(text, 48, 26);
    const map = new THREE.CanvasTexture(c);
    map.colorSpace = THREE.SRGBColorSpace;
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map, sizeAttenuation: false, depthTest: false }));
    s.center.set(0.5, 0);
    s.scale.set(0.06, 0.03, 1);
    s.position.copy(at);
    return onTop(s, 1);
  }

  /** The render order of what is drawn after the map's plane (its own is 1). */
  const ON_TOP = 3;

  /**
   * Returns `o` and its children drawn after the map's plane, `above` later still: three.js
   * draws transparent objects (their materials must be) after opaque ones, in render order.
   * The plane writes no depth, so what comes after it covers it.
   */
  function onTop<T extends THREE.Object3D>(o: T, above = 0): T {
    o.traverse((x) => (x.renderOrder = ON_TOP + above));
    return o;
  }

  /** Builds the ground: a grid over the map, with a floor over a rigid ground; or the room's floor and edges. */
  function buildGround() {
    empty(ground);
    const ink = themeColour("--ink");
    const r = room;
    if (r) {
      const cs = roomCorners(r);
      const floor = new THREE.Shape(cs.map(([x, z]) => new THREE.Vector2(x, -z)));
      const mesh = new THREE.Mesh(new THREE.ShapeGeometry(floor), new THREE.MeshStandardMaterial({ color: themeColour("--grid"), side: THREE.DoubleSide, roughness: 1 }));
      mesh.rotation.x = -Math.PI / 2;
      mesh.position.y = -0.002;
      ground.add(mesh);
      const edges: number[][] = [];
      for (let k = 0; k < 4; k++) {
        const [a, b] = [cs[k], cs[(k + 1) % 4]];
        edges.push([a[0], 0, a[1]], [b[0], 0, b[1]], [a[0], r.height, a[1]], [b[0], r.height, b[1]], [a[0], 0, a[1]], [a[0], r.height, a[1]]);
      }
      ground.add(segments(edges, ink, 0.7));
      return;
    }
    const [x0, x1, z0, z1] = shown ? [shown.view.x[0], shown.view.x[1], shown.view.z[0], shown.view.z[1]] : [-10, 10, -5, 15];
    // a line every metre, every 5 m on a large map
    const step = Math.max(x1 - x0, z1 - z0) > 40 ? 5 : 1;
    const grid: number[][] = [];
    for (let x = Math.ceil(x0 / step) * step; x <= x1; x += step) grid.push([x, 0, z0], [x, 0, z1]);
    for (let z = Math.ceil(z0 / step) * step; z <= z1; z += step) grid.push([x0, 0, z], [x1, 0, z]);
    ground.add(segments(grid, themeColour("--axis")));
    if (field.ground === "rigid") {
      const floor = new THREE.Mesh(new THREE.PlaneGeometry(x1 - x0, z1 - z0), new THREE.MeshStandardMaterial({ color: themeColour("--grid"), roughness: 1 }));
      floor.rotation.x = -Math.PI / 2;
      floor.position.set((x0 + x1) / 2, -0.002, (z0 + z1) / 2);
      ground.add(floor);
    }
  }

  /**
   * How a cabinet is drawn: as it is, muted (see-through), selected (lit), or both. Each look
   * has its palette, made when first needed, all drawn after the map's plane.
   */
  type Look = "plain" | "muted" | "lit" | "muted lit";
  const palettes = new Map<Look, Palette>();
  function paletteOf(look: Look): Palette {
    let p = palettes.get(look);
    if (!p) {
      p = palette(look.startsWith("muted") ? 0.35 : 1, look.endsWith("lit") ? themeColour("--accent") : null);
      for (const m of Object.values(p) as THREE.Material[]) m.transparent = true;
      palettes.set(look, p);
    }
    return p;
  }

  /**
   * Each design's model in each look, in its section's coordinates, built when first needed;
   * cabinets draw clones, which share their geometry and materials. Emptied when the designs
   * change (`modelsOf`).
   */
  const models = new Map<string, THREE.Group>();
  let modelsOf: StackCabinet[] | null = null;
  function modelOf(design: number, look: Look): THREE.Group | null {
    const sh = shapes[design];
    if (!sh?.section || !sh.frame) return null;
    const key = `${design} ${look}`;
    let m = models.get(key);
    if (!m) {
      m = onTop(cabinetModel(sh.section, paletteOf(look), true));
      models.set(key, m);
    }
    return m;
  }

  /** Returns the transform that takes cabinet `c`'s section coordinates into the stack frame: its section's frame, then its placement. */
  function placing(c: StackItem, sh: StackCabinet): THREE.Matrix4 {
    const f = sh.frame!;
    const toCabinet = new THREE.Matrix4().set(f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9], f[10], f[11], 0, 0, 0, 1);
    const at = (p: number[]) => new THREE.Vector3(...place(c, sh.size, p));
    const o = at([0, 0, 0]);
    const [x, y, z] = [at([1, 0, 0]).sub(o), at([0, 1, 0]).sub(o), at([0, 0, 1]).sub(o)];
    const toStack = new THREE.Matrix4().set(x.x, y.x, z.x, o.x, x.y, y.y, z.y, o.y, x.z, y.z, z.z, o.z, 0, 0, 0, 1);
    return toStack.multiply(toCabinet);
  }

  /** Builds the cabinets: each design's model, placed, outlined in its design's colour; ink for the selected one. */
  function buildCabinets() {
    if (modelsOf !== shapes) {
      models.forEach(disposeModel);
      models.clear();
      modelsOf = shapes;
    }
    // the outlines are the cabinets' own; the models' clones share their geometry with the cache
    cabinets.traverse((o) => {
      if (o instanceof THREE.LineSegments) (o.geometry.dispose(), (o.material as THREE.Material).dispose());
    });
    cabinets.clear();
    const ink = themeColour("--ink");
    for (const c of stack.cabinets) {
      const sh = shapes[c.design];
      const lit = c.id === selected;
      const look: Look = c.muted ? (lit ? "muted lit" : "muted") : lit ? "lit" : "plain";
      const model = sh && !sh.error ? modelOf(c.design, look) : null;
      if (!sh || !model) continue;
      const g = model.clone();
      g.matrixAutoUpdate = false;
      g.matrix.copy(placing(c, sh));
      g.userData.id = c.id;
      const b = box(c, sh.size);
      const tint = themeColour(`--series-${stack.designs[c.design]?.slot ?? 1}`);
      const edges = new THREE.LineSegments(
        new THREE.EdgesGeometry(new THREE.BoxGeometry(b.x1 - b.x0, b.y1 - b.y0, b.z1 - b.z0)),
        new THREE.LineBasicMaterial({ color: lit ? ink : tint, transparent: true }),
      );
      edges.position.set((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, (b.z0 + b.z1) / 2);
      cabinets.add(g, onTop(edges, 1));
    }
  }

  /** Builds the mics: a ball on a stem at the plane's height, and its name. */
  function buildMarks() {
    empty(marks);
    for (const m of stack.mics) {
      const c = css(`--series-${m.slot}`);
      const tint = themeColour(c);
      const ball = new THREE.Mesh(new THREE.SphereGeometry(0.09, 20, 12), new THREE.MeshStandardMaterial({ color: tint, roughness: 0.5, transparent: true }));
      ball.position.set(m.x, field.height, m.z);
      marks.add(onTop(ball), onTop(segments([[m.x, 0, m.z], [m.x, field.height, m.z]], tint)));
      marks.add(label(micName(m), c, new THREE.Vector3(m.x, field.height + 0.15, m.z)));
    }
  }

  /**
   * Colours the map's plane as the map does: the level interpolated between the cells of
   * `spl` (nx × nz, NaN stored as −1e9 and left clear), then banded below `top`. Per pixel,
   * so the bands' edges stay smooth however close the camera gets.
   */
  const FIELD_SHADER = {
    vertex: `
      out vec2 vUv;
      void main() {
        vUv = uv;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }`,
    fragment: `
      uniform sampler2D spl;
      uniform vec2 cells;
      uniform float top;
      uniform float opacity;
      uniform vec3 colours[${BAND_COLOURS.length}];
      in vec2 vUv;
      out vec4 colour;
      void main() {
        vec2 g = clamp(vUv * cells - 0.5, vec2(0.0), cells - 1.0);
        ivec2 i = ivec2(min(floor(g), cells - 2.0));
        vec2 f = g - vec2(i);
        float a = texelFetch(spl, i, 0).r, b = texelFetch(spl, i + ivec2(1, 0), 0).r;
        float c = texelFetch(spl, i + ivec2(0, 1), 0).r, d = texelFetch(spl, i + ivec2(1, 1), 0).r;
        if (min(min(a, b), min(c, d)) < -1e8) discard;
        float db = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
        int k = clamp(int(floor((top - db) / ${BAND_DB.toFixed(1)})), 0, ${BAND_COLOURS.length - 1});
        colour = vec4(colours[k], opacity);
      }`,
  };

  /** Lays the map's field on its plane, at its height: its cells' grid, turned with the room if in one. */
  function lay() {
    emptyPlane();
    if (!shown || !Number.isFinite(top)) return;
    const { nx, nz, x, z, height } = shown.plane;
    if (nx < 2 || nz < 2) return;
    const levels = Float32Array.from(shown.map.spl, (v) => (v === v ? v : -1e9));
    const spl = new THREE.DataTexture(levels, nx, nz, THREE.RedFormat, THREE.FloatType);
    spl.needsUpdate = true;
    // the grid's corners, in the room's frame if in one: u across, w forward, cell row 0 at w = z[0]
    const r = shown.room;
    const at = (u: number, w: number) => (r ? fromRoom(r, u, w) : [u, w]);
    const corners = [at(x[0], z[0]), at(x[1], z[0]), at(x[1], z[1]), at(x[0], z[1])];
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.Float32BufferAttribute(corners.flatMap(([cx, cz]) => [cx, height, cz]), 3));
    geo.setAttribute("uv", new THREE.Float32BufferAttribute([0, 0, 1, 0, 1, 1, 0, 1], 2));
    geo.setIndex([0, 1, 2, 0, 2, 3]);
    // band colours as they are written (sRGB): the shader writes them unconverted
    const colours = BAND_COLOURS.map((c) => new THREE.Vector3(...[1, 3, 5].map((k) => parseInt(c.slice(k, k + 2), 16) / 255)));
    const mat = new THREE.ShaderMaterial({
      glslVersion: THREE.GLSL3,
      vertexShader: FIELD_SHADER.vertex,
      fragmentShader: FIELD_SHADER.fragment,
      uniforms: { spl: { value: spl }, cells: { value: new THREE.Vector2(nx, nz) }, top: { value: top }, opacity: { value: 0.8 }, colours: { value: colours } },
      transparent: true,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(geo, mat);
    mesh.renderOrder = 1;
    plane.add(mesh);
  }

  /** Disposes the field's data texture with the plane (a uniform, which `empty` does not see). */
  function emptyPlane() {
    plane.traverse((o) => {
      if (o instanceof THREE.Mesh && o.material instanceof THREE.ShaderMaterial) o.material.uniforms.spl.value.dispose();
    });
    empty(plane);
  }

  const render = () => renderer?.render(scene, camera);

  /** Points the camera from in front, right and above at everything: the room, or the cabinets and mics. */
  function frame() {
    const pts: number[][] = [];
    if (room) {
      for (const [x, z] of roomCorners(room)) pts.push([x, 0, z], [x, room.height, z]);
    } else {
      for (const c of stack.cabinets) {
        const b = box(c, shapes[c.design]?.size ?? [0, 0, 0]);
        pts.push([b.x0, b.y0, b.z0], [b.x1, b.y1, b.z1]);
      }
      for (const m of stack.mics) pts.push([m.x, 0, m.z], [m.x, field.height, m.z]);
      if (!pts.length) pts.push([-2, 0, -1], [2, 2, 3]);
    }
    const bounds = new THREE.Box3().setFromPoints(pts.map(([x, y, z]) => new THREE.Vector3(x, y, z)));
    const sphere = bounds.getBoundingSphere(new THREE.Sphere());
    const radius = Math.max(sphere.radius, 1.5);
    const half = THREE.MathUtils.degToRad(camera.fov / 2);
    const fit = Math.min(Math.tan(half), Math.tan(half) * camera.aspect);
    const distance = radius / Math.sin(Math.atan(fit));
    camera.position.copy(sphere.center).add(new THREE.Vector3(0.75, 0.8, 1.4).normalize().multiplyScalar(distance));
    camera.near = distance / 200;
    camera.far = distance * 20;
    camera.updateProjectionMatrix();
    controls.target.copy(sphere.center);
    controls.update();
  }

  function resize() {
    if (!renderer) return;
    const [w, h] = [host.clientWidth, host.clientHeight];
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(h, 1);
    camera.updateProjectionMatrix();
    render();
  }

  $effect(() => {
    void [room, field.ground, shown?.view];
    if (!renderer) return;
    buildGround();
    render();
  });

  $effect(() => {
    void [$state.snapshot(stack.cabinets), stack.designs.map((d) => d.slot), shapes, selected];
    if (!renderer) return;
    buildCabinets();
    render();
  });

  $effect(() => {
    void [$state.snapshot(stack.mics), field.height];
    if (!renderer) return;
    buildMarks();
    render();
  });

  $effect(() => {
    // reframed when the stack goes into a room or out of one
    const inside = room !== null;
    if (!renderer || framed === inside) return;
    framed = inside;
    frame();
    render();
  });

  $effect(() => {
    void [shown, top];
    if (!renderer) return;
    lay();
    render();
  });

  /** Selects the cabinet under a click that did not orbit (pointer moved under 4 px). */
  let down: [number, number] | null = null;
  function pick(e: PointerEvent) {
    if (!down || Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 4 || !renderer) return;
    const r = renderer.domElement.getBoundingClientRect();
    const ray = new THREE.Raycaster();
    ray.setFromCamera(new THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1), camera);
    let o: THREE.Object3D | null = ray.intersectObjects(cabinets.children.filter((x) => x.userData.id !== undefined))[0]?.object ?? null;
    while (o && o.userData.id === undefined) o = o.parent;
    if (o) selected = o.userData.id;
  }

  onMount(() => {
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      failed = true;
      return;
    }
    renderer.setPixelRatio(devicePixelRatio);
    host.appendChild(renderer.domElement);
    camera = new THREE.PerspectiveCamera(40, 1, 0.01, 1000);
    controls = new OrbitControls(camera, renderer.domElement);
    // the stack is small in a large field: zoom towards what the pointer is on
    controls.zoomToCursor = true;
    controls.addEventListener("change", render);
    scene.add(new THREE.HemisphereLight(0xffffff, 0x777777, 1.7));
    const sun = new THREE.DirectionalLight(0xffffff, 1.4);
    sun.position.set(3, 6, 4);
    scene.add(sun);
    renderer.domElement.addEventListener("pointerdown", (e) => (down = [e.clientX, e.clientY]));
    renderer.domElement.addEventListener("pointerup", pick);
    renderer.domElement.addEventListener("dblclick", () => (frame(), render()));
    resize();
    buildGround();
    buildCabinets();
    buildMarks();
    lay();
    framed = room !== null;
    frame();
    render();
    const ro = new ResizeObserver(resize);
    ro.observe(host);
    return () => {
      ro.disconnect();
      controls.dispose();
      empty(ground);
      empty(marks);
      emptyPlane();
      models.forEach(disposeModel);
      cabinets.traverse((o) => {
        if (o instanceof THREE.LineSegments) (o.geometry.dispose(), (o.material as THREE.Material).dispose());
      });
      palettes.forEach(disposePalette);
      renderer?.dispose();
      renderer = null;
    };
  });
</script>

<div class="host" bind:this={host} role="img" aria-label="The stack in 3D: drag to orbit, scroll to zoom, right-drag to pan, click a cabinet to select it, double-click to frame it all">
  {#if failed}<p class="muted">WebGL is not available.</p>{/if}
</div>

<style>
  .host { position: absolute; inset: 0; }
  .host :global(canvas) { width: 100%; height: 100%; display: block; }
  p { margin: 0; position: absolute; inset: 0; display: grid; place-items: center; }
</style>
