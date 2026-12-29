// The landing page's ship: a Stryker corvette (SHIPS.md), rebuilt here as a
// handful of low-poly shapes and drawn with a tiny flat-shaded rasteriser into
// a small pixel grid, so it banks and turns in 3D but stays chunky pixel art.
// Shapes follow crates/game/src/ships/corvette.rs: metres, +Y up, nose along -Z.

type V3 = [number, number, number];
type Mat = "paint" | "hull" | "dark" | "glass" | "glow" | "lamp";
interface Tri {
  p: [V3, V3, V3];
  m: Mat;
}

// Light-to-dark ramps; shading picks a step. Glass, glow and lamp barely shade.
const RAMP: Record<Mat, string[]> = {
  paint: ["#5c1530", "#8c1f33", "#c4362f", "#e8573a", "#ff8a4a", "#ffb36b"],
  hull: ["#3b2a4a", "#5e4d6e", "#8a7d97", "#b3a9bd", "#d8d0dc", "#f4eee8"],
  dark: ["#1a0f24", "#241632", "#2f1f40", "#3a2a4e", "#463656", "#52405f"],
  glass: ["#1d4f6b", "#2b7a94", "#3fa9bf", "#6fd6e0", "#a8f0f0", "#e0ffff"],
  glow: ["#ff9f43", "#ffb35a", "#ffc86e", "#ffd98a", "#ffe9a8", "#fff6d0"],
  lamp: ["#7fe8ff", "#9fefff", "#bff5ff", "#dffaff", "#ffffff", "#ffffff"],
};
const OUTLINE = "#1a0610";

/** The Stryker, built once. */
const MESH: Tri[] = buildStryker();

function quad(out: Tri[], a: V3, b: V3, c: V3, d: V3, m: Mat) {
  out.push({ p: [a, b, c], m }, { p: [a, c, d], m });
}

/** Rings of points joined into a tube, ends capped. */
function loft(out: Tri[], rings: V3[][], m: Mat) {
  for (let i = 0; i + 1 < rings.length; i++) {
    const r0 = rings[i];
    const r1 = rings[i + 1];
    for (let k = 0; k < r0.length; k++) {
      const k1 = (k + 1) % r0.length;
      quad(out, r0[k], r0[k1], r1[k1], r1[k], m);
    }
  }
  for (const r of [rings[0], rings[rings.length - 1]])
    for (let k = 1; k + 1 < r.length; k++) out.push({ p: [r[0], r[k], r[k + 1]], m });
}

/** A bevelled rectangle section: half-width w, half-height h, centred at (x, y, z). */
function rect(x: number, y: number, z: number, w: number, h: number): V3[] {
  const b = Math.min(w, h) * 0.45;
  return [
    [x - w + b, y + h, z],
    [x + w - b, y + h, z],
    [x + w, y + h - b, z],
    [x + w, y - h + b, z],
    [x + w - b, y - h, z],
    [x - w + b, y - h, z],
    [x - w, y - h + b, z],
    [x - w, y + h - b, z],
  ];
}

function ring(x: number, y: number, z: number, rx: number, ry: number, n: number): V3[] {
  return Array.from({ length: n }, (_, k) => {
    const a = (k / n) * Math.PI * 2 + Math.PI / n;
    return [x + Math.cos(a) * rx, y + Math.sin(a) * ry, z] as V3;
  });
}

function box(out: Tri[], c: V3, h: V3, m: Mat) {
  loft(out, [rect(c[0], c[1], c[2] - h[2], h[0], h[1]), rect(c[0], c[1], c[2] + h[2], h[0], h[1])], m);
}

/** A flat slab through four (x, z) points at height y, tilted up outboard by `dihedral` radians. */
function wing(out: Tri[], pts: [number, number][], y: number, t: number, dihedral: number, m: Mat) {
  const x0 = Math.abs(pts[0][0]);
  const lift = (x: number) => y + (Math.abs(x) - x0) * Math.tan(dihedral);
  const top = pts.map(([x, z]) => [x, lift(x) + t / 2, z] as V3);
  const bot = pts.map(([x, z]) => [x, lift(x) - t / 2, z] as V3);
  loft(out, [top, bot], m);
}

/** A vertical fin through four (z, y) points at x, canted outward by `cant` radians. */
function fin(out: Tri[], pts: [number, number][], x: number, t: number, cant: number, m: Mat) {
  const s = Math.sign(x) || 1;
  const y0 = pts[0][1];
  const at = (z: number, y: number, dx: number) => [x + s * (y - y0) * Math.tan(cant) + dx, y, z] as V3;
  loft(out, [pts.map(([z, y]) => at(z, y, -t / 2)), pts.map(([z, y]) => at(z, y, t / 2))], m);
}

function buildStryker(): Tri[] {
  const o: Tri[] = [];
  // Spine: a bevelled box lofted from a pointed nose to the tail.
  loft(
    o,
    [
      rect(0, -0.1, -9.6, 0.3, 0.25),
      rect(0, 0, -7.6, 0.9, 0.7),
      rect(0, 0.1, -4.6, 1.3, 1.0),
      rect(0, 0.1, 4.0, 1.2, 1.0),
      rect(0, 0.1, 8.6, 0.9, 0.8),
    ],
    "hull",
  );
  // Canopy.
  loft(
    o,
    [
      ring(0, 0.75, -7.5, 0.05, 0.05, 6),
      ring(0, 0.95, -6.4, 0.75, 0.5, 6),
      ring(0, 1.05, -4.2, 0.8, 0.5, 6),
      ring(0, 0.9, -3.2, 0.05, 0.05, 6),
    ],
    "glass",
  );
  // Spine modules, raised turret and its twin barrels.
  for (const z of [-1.2, 1.4]) box(o, [0, 1.2, z], [0.9, 0.25, 1.1], "paint");
  box(o, [0, 1.75, 3.4], [0.6, 0.35, 0.8], "hull");
  box(o, [0, 2.25, 3.4], [0.75, 0.3, 0.9], "dark");
  for (const x of [-0.3, 0.3]) box(o, [x, 2.25, 1.6], [0.09, 0.09, 1.1], "dark");
  // Spinal slug cannon under the nose.
  box(o, [0, -1.1, -4.0], [0.35, 0.3, 3.5], "hull");
  box(o, [0, -1.1, -8.6], [0.16, 0.16, 1.2], "dark");
  for (const s of [-1, 1]) {
    // Swept main wing, canards, canted tail fin.
    wing(o, [[s * 1.2, -1.8], [s * 8.6, 4.2], [s * 8.6, 5.6], [s * 1.2, 6.0]], 0, 0.25, 0.04, "paint");
    wing(o, [[s * 0.9, -6.6], [s * 3.0, -5.0], [s * 3.0, -4.4], [s * 0.9, -4.0]], 0, 0.12, 0, "hull");
    fin(o, [[4.8, 1.0], [7.0, 3.4], [8.4, 3.4], [8.4, 1.0]], s * 1.0, 0.14, 0.3, "hull");
    // Underwing engine nacelle with a glowing nozzle.
    loft(
      o,
      [
        ring(s * 4.2, -0.8, 3.1, 0.35, 0.35, 8),
        ring(s * 4.2, -0.8, 3.8, 0.7, 0.7, 8),
        ring(s * 4.2, -0.8, 7.2, 0.7, 0.7, 8),
        ring(s * 4.2, -0.8, 7.7, 0.6, 0.6, 8),
      ],
      "hull",
    );
    loft(o, [ring(s * 4.2, -0.8, 7.71, 0.5, 0.5, 8), ring(s * 4.2, -0.8, 7.72, 0.5, 0.5, 8)], "glow");
    loft(o, [ring(s * 0.55, 0.1, 8.61, 0.42, 0.42, 8), ring(s * 0.55, 0.1, 8.62, 0.42, 0.42, 8)], "glow");
    // Wingtip missile pod and nav light.
    loft(o, [ring(s * 8.6, 0.3, 3.6, 0.3, 0.3, 6), ring(s * 8.6, 0.3, 5.2, 0.3, 0.3, 6)], "dark");
    box(o, [s * 8.6, 0.65, 5.3], [0.14, 0.14, 0.14], "lamp");
  }
  return o;
}

/** Where the engines are in model space, for exhaust. */
export const NOZZLES: V3[] = [
  [-4.2, -0.8, 7.8],
  [4.2, -0.8, 7.8],
  [-0.55, 0.1, 8.7],
  [0.55, 0.1, 8.7],
];

export interface Pose {
  /** Turn from flying straight right; positive swings the nose toward the viewer (radians). */
  yaw: number;
  /** Nose up (radians). */
  pitch: number;
  /** Right wing down (radians). */
  roll: number;
  /** How far the camera looks down on the ship (radians). */
  view: number;
  /** Pixels per metre. */
  scale: number;
}

/** Model space to screen-ish space: x right, y down, z toward the viewer. */
export function project(v: V3, pose: Pose): V3 {
  let [x, y, z] = v;
  // Roll about the nose axis (-Z).
  let c = Math.cos(pose.roll);
  let s = Math.sin(pose.roll);
  [x, y] = [x * c + y * s, -x * s + y * c];
  // Pitch nose up about X.
  c = Math.cos(pose.pitch);
  s = Math.sin(pose.pitch);
  [y, z] = [y * c - z * s, y * s + z * c];
  // Yaw: -90 degrees points the nose (-Z) at screen right; more swings it to the viewer.
  const a = -Math.PI / 2 + pose.yaw;
  c = Math.cos(a);
  s = Math.sin(a);
  [x, z] = [x * c + z * s, -x * s + z * c];
  // Camera looks down on the ship.
  c = Math.cos(pose.view);
  s = Math.sin(pose.view);
  [y, z] = [y * c - z * s, y * s + z * c];
  return [x * pose.scale, -y * pose.scale, z * pose.scale];
}

// Key light from the upper left and toward the viewer, warm glow from below.
const KEY: V3 = norm([-0.45, 0.75, 0.5]);
const UNDER: V3 = norm([0.3, -1, 0.2]);

function norm(v: V3): V3 {
  const l = Math.hypot(v[0], v[1], v[2]);
  return [v[0] / l, v[1] / l, v[2] / l];
}

export type Grid = (string | null)[][];

/** Draw the ship into a w x h grid centred on (cx, cy), with a dark outline. */
export function renderCorvette(pose: Pose, w: number, h: number, cx: number, cy: number): Grid {
  const g: Grid = Array.from({ length: h }, () => Array<string | null>(w).fill(null));
  const depth = new Float32Array(w * h).fill(-Infinity);
  for (const tri of MESH) {
    const p = tri.p.map((v) => project(v, pose));
    // Face normal in view space (screen y is down, so flip it back up).
    const e1: V3 = [p[1][0] - p[0][0], -(p[1][1] - p[0][1]), p[1][2] - p[0][2]];
    const e2: V3 = [p[2][0] - p[0][0], -(p[2][1] - p[0][1]), p[2][2] - p[0][2]];
    let n: V3 = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
    const len = Math.hypot(n[0], n[1], n[2]);
    if (len < 1e-9) continue;
    n = [n[0] / len, n[1] / len, n[2] / len];
    if (n[2] < 0) n = [-n[0], -n[1], -n[2]]; // two-sided: face the viewer
    const key = Math.max(0, n[0] * KEY[0] + n[1] * KEY[1] + n[2] * KEY[2]);
    const under = Math.max(0, n[0] * UNDER[0] + n[1] * UNDER[1] + n[2] * UNDER[2]);
    const lit = tri.m === "glow" || tri.m === "lamp" ? 0.9 : 0.12 + key * 0.8 + under * 0.25;
    const ramp = RAMP[tri.m];
    const colour = ramp[Math.max(0, Math.min(ramp.length - 1, Math.floor(lit * ramp.length)))];

    // Fill the triangle, keeping the nearest surface per pixel.
    const xs = p.map((q) => q[0] + cx);
    const ys = p.map((q) => q[1] + cy);
    const area = (xs[1] - xs[0]) * (ys[2] - ys[0]) - (xs[2] - xs[0]) * (ys[1] - ys[0]);
    if (Math.abs(area) < 1e-9) continue;
    const x0 = Math.max(0, Math.floor(Math.min(...xs)));
    const x1 = Math.min(w - 1, Math.ceil(Math.max(...xs)));
    const y0 = Math.max(0, Math.floor(Math.min(...ys)));
    const y1 = Math.min(h - 1, Math.ceil(Math.max(...ys)));
    for (let y = y0; y <= y1; y++)
      for (let x = x0; x <= x1; x++) {
        const px = x + 0.5;
        const py = y + 0.5;
        const w0 = ((xs[1] - px) * (ys[2] - py) - (xs[2] - px) * (ys[1] - py)) / area;
        const w1 = ((xs[2] - px) * (ys[0] - py) - (xs[0] - px) * (ys[2] - py)) / area;
        const w2 = 1 - w0 - w1;
        if (w0 < 0 || w1 < 0 || w2 < 0) continue;
        // Emissive bits sit a hair in front so they win ties with their housing.
        const z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2] + (tri.m === "glow" ? 0.05 : 0);
        const i = y * w + x;
        if (z <= depth[i]) continue;
        depth[i] = z;
        g[y][x] = colour;
      }
  }
  // Outline every empty pixel that touches the ship.
  const out: Grid = g.map((row) => row.slice());
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      if (g[y][x]) continue;
      if (g[y - 1]?.[x] || g[y + 1]?.[x] || g[y][x - 1] || g[y][x + 1]) out[y][x] = OUTLINE;
    }
  return out;
}
