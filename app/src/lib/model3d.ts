// A cabinet's 3D model, from its section: the section extruded along z. Panels and walls
// become slabs of their real thickness, vents translucent volumes, drivers a basket and a
// magnet behind a black disc, their front. Shared by the Cabinet tab's view (View3D: open on
// the near side, so the inside shows) and the stack's (Stack3D: closed).
import * as THREE from "three";

import type { Section, Shape } from "./solver";

/** The materials a model is drawn with, by role. */
export interface Palette {
  panel: THREE.Material;
  wall: THREE.Material;
  warn: THREE.Material;
  port: THREE.Material;
  basket: THREE.Material;
  magnet: THREE.Material;
  cone: THREE.Material;
  lit: THREE.Material;
  litAir: THREE.Material;
}

const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const probe = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");

/**
 * Returns CSS colour `color` (a value or a `--variable`) as a THREE.Color, opaque. Goes through
 * a canvas because the minifier rewrites rgba() as #rrggbbaa, which three.js rejects.
 */
export function themeColour(color: string): THREE.Color {
  const value = color.startsWith("--") ? css(color) : color;
  if (!probe) return new THREE.Color().setStyle(value);
  probe.fillStyle = value;
  return new THREE.Color().setStyle(String(probe.fillStyle).replace(/rgba\(([^)]+),\s*[\d.]+\)/, "rgb($1)"));
}

/**
 * Returns the theme's palette. `fade` multiplies every opacity: below 1, solid parts turn
 * see-through and stop hiding what is behind them. `glow`, if given, lights every part but
 * the drivers' fronts in that colour, a little.
 */
export function palette(fade = 1, glow: THREE.Color | null = null): Palette {
  const material = (color: string, opacity = 1, lights = true) => {
    const o = opacity * fade;
    return new THREE.MeshStandardMaterial({
      color: themeColour(color),
      transparent: o < 1,
      opacity: o,
      roughness: 0.8,
      metalness: 0.05,
      depthWrite: o === 1,
      emissive: (lights && glow) || 0x000000,
      emissiveIntensity: lights && glow ? 0.35 : 0,
    });
  };
  return {
    panel: material("--panel"),
    wall: material("--wall"),
    warn: material("--critical"),
    port: material("--air-port", 0.45),
    basket: material("--basket", 0.9),
    magnet: material("--magnet"),
    // black in both themes, even lit: where each driver's front is
    cone: material("#111111", 1, false),
    lit: material("--accent"),
    litAir: material("--accent", 0.5),
  };
}

/** Disposes every material of `p`. */
export const disposePalette = (p: Palette) => Object.values(p).forEach((m: THREE.Material) => m.dispose());

/** Returns the z ranges of `sh`: its own, or the whole depth. */
const ranges = (sh: Shape, depth: number): [number, number][] => (sh.z?.length ? (sh.z as [number, number][]) : [[0, depth]]);

/** Returns a slab of `thickness` from `a` to `b` in the section's plane, over `z`. */
function slab(a: number[], b: number[], thickness: number, z: [number, number], mat: THREE.Material): THREE.Mesh {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(Math.hypot(dx, dy), thickness, z[1] - z[0]), mat);
  mesh.position.set((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (z[0] + z[1]) / 2);
  mesh.rotation.z = Math.atan2(dy, dx);
  return mesh;
}

/** Returns polygon `points` extruded over `z`. */
function prism(points: number[][], z: [number, number], mat: THREE.Material): THREE.Mesh {
  const shape = new THREE.Shape(points.map(([x, y]) => new THREE.Vector2(x, y)));
  const mesh = new THREE.Mesh(new THREE.ExtrudeGeometry(shape, { depth: z[1] - z[0], bevelEnabled: false }), mat);
  mesh.position.z = z[0];
  return mesh;
}

/** Returns a side panel over the panels' outline, at `z0` (its far face). */
function side(s: Section, z0: number, mat: THREE.Material): THREE.Mesh {
  const [x0, y0, x1, y1] = outline(s);
  const t = s.thickness;
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(x1 - x0, y1 - y0, t), mat);
  mesh.position.set((x0 + x1) / 2, (y0 + y1) / 2, z0 + t / 2);
  return mesh;
}

/**
 * Returns the model of section `s`, in section coordinates (z along the extrusion), in the
 * materials of `mats`: the panels and walls, the far side panel, and each driver's basket,
 * magnet and front (a disc of its cutout on the mount's face). If `closed`, also the near
 * side panel, and no air; else the vents' air. Part `highlight` is drawn in `lit`, its air
 * in `litAir`.
 */
export function cabinetModel(s: Section, mats: Palette, closed = false, highlight: string | null = null): THREE.Group {
  const g = new THREE.Group();
  const t = s.thickness;
  for (const sh of s.shapes) {
    const lit = highlight !== null && sh.part === highlight;
    if (sh.kind === "panel" || sh.kind === "wall") {
      const mat = lit ? mats.lit : sh.warn ? mats.warn : mats[sh.kind];
      for (const z of ranges(sh, s.depth)) {
        for (let i = 1; i < sh.points.length; i++) g.add(slab(sh.points[i - 1], sh.points[i], t, z, mat));
      }
    } else if (!closed && (sh.kind === "port" || (lit && (sh.kind === "front" || sh.kind === "rear")))) {
      for (const z of ranges(sh, s.depth)) g.add(prism(sh.points, z, lit ? mats.litAir : mats.port));
    }
  }
  g.add(side(s, -t, mats.panel));
  if (closed) g.add(side(s, s.depth, mats.panel));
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
      // the driver's front, on the baffle's face (the mount's centre), facing away from the magnet
      const front = new THREE.Mesh(new THREE.CircleGeometry(r, 40), lit ? mats.lit : mats.cone);
      front.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), n.clone().negate());
      front.position.copy(base.clone().addScaledVector(n, -0.001));
      g.add(basket, magnet, front);
    }
  }
  return g;
}

/** Disposes the geometries under `g`; its materials belong to a palette. */
export function disposeModel(g: THREE.Object3D) {
  g.traverse((o) => {
    if (o instanceof THREE.Mesh) o.geometry.dispose();
  });
}

/**
 * Returns the outer outline of `s`: x0, y0, x1, y1. As the solver's box: panels and walls at
 * their thickness, and the air and its vents; not the drivers.
 */
export function outline(s: Section): [number, number, number, number] {
  const h = s.thickness / 2;
  const points: number[][] = [];
  for (const sh of s.shapes) {
    if (sh.kind === "panel" || sh.kind === "wall") {
      for (let i = 1; i < sh.points.length; i++) {
        const [a, b] = [sh.points[i - 1], sh.points[i]];
        const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
        if (len === 0) continue;
        const n = [(-(b[1] - a[1]) / len) * h, ((b[0] - a[0]) / len) * h];
        for (const p of [a, b]) points.push([p[0] + n[0], p[1] + n[1]], [p[0] - n[0], p[1] - n[1]]);
      }
    } else if (sh.kind !== "basket" && sh.kind !== "magnet" && sh.kind !== "cone") points.push(...sh.points);
  }
  if (!points.length) return [0, 0, 0, 0];
  const [xs, ys] = [points.map((q) => q[0]), points.map((q) => q[1])];
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
}
