// The landing page's pixel-art scene: a dusk sky, a striped sun, scrolling
// mountains and a phoenix flapping across it, trailing embers. Drawn at a low
// resolution (180 pixels tall) and scaled up with no smoothing.

const H = 180;

const SKY = ["#0b1020", "#151638", "#26194d", "#40205e", "#652a66", "#933766", "#c44c5c", "#e8694f", "#ff8f4a"];
const MOUNTAINS = [
  { color: "#4a1f4f", base: 128, amp: 22, speed: 4, seed: 1 },
  { color: "#2c1438", base: 142, amp: 16, speed: 9, seed: 2 },
  { color: "#170a22", base: 156, amp: 10, speed: 18, seed: 3 },
];
const OUTLINE = "#2a0a12";
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);

function hash(n: number): number {
  const x = Math.sin(n * 127.1) * 43758.5453;
  return x - Math.floor(x);
}

/** Smooth 1D value noise, deterministic. */
function noise(x: number, seed: number): number {
  const i = Math.floor(x);
  const f = x - i;
  const a = hash(i + seed * 1000);
  const b = hash(i + 1 + seed * 1000);
  return a + (b - a) * f * f * (3 - 2 * f);
}

type Grid = (string | null)[][];

function inTriangle(px: number, py: number, a: number[], b: number[], c: number[]): boolean {
  const d1 = (px - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (py - b[1]);
  const d2 = (px - c[0]) * (b[1] - c[1]) - (b[0] - c[0]) * (py - c[1]);
  const d3 = (px - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (py - a[1]);
  const neg = d1 < 0 || d2 < 0 || d3 < 0;
  const pos = d1 > 0 || d2 > 0 || d3 > 0;
  return !(neg && pos);
}

const BW = 64;
const BH = 60;
const OX = 36; // the bird's body centre inside its grid
const OY = 30;

/** One frame of the phoenix, facing right, as a small grid of colours with an outline. */
function phoenix(t: number): Grid {
  const g: Grid = Array.from({ length: BH }, () => Array<string | null>(BW).fill(null));
  const set = (x: number, y: number, c: string) => {
    const gx = Math.round(x + OX);
    const gy = Math.round(y + OY);
    if (gx >= 0 && gx < BW && gy >= 0 && gy < BH) g[gy][gx] = c;
  };
  const fill = (test: (x: number, y: number) => string | null) => {
    for (let gy = 0; gy < BH; gy++)
      for (let gx = 0; gx < BW; gx++) {
        const c = test(gx - OX, gy - OY);
        if (c) g[gy][gx] = c;
      }
  };

  // Tail: four long flame feathers that fan out and sway, tipped with yellow.
  for (let k = 0; k < 4; k++) {
    for (let u = 0; u <= 1; u += 0.015) {
      const x = -6 - u * (22 + k * 2);
      const y = 1 + k * 0.8 + u * (1 + k * 3.2) + u * u * 3 + Math.sin(t * 4 + u * 5 + k * 1.7) * 1.8 * u;
      const r = 1.1 * (1 - u) + 0.35;
      const c = u > 0.8 ? "#ffd166" : u > 0.5 ? "#ff6b35" : k % 2 ? "#d7263d" : "#b0173a";
      for (let dy = -r; dy <= r; dy += 0.5) set(x, y + dy, c);
    }
  }

  // A wing seen from the side. phase 1 is fully up, -1 fully down; near 0 it
  // points at the viewer and looks short. Primaries split into fingers.
  const wing = (phase: number, dark: boolean) => {
    const len = 6 + 22 * Math.abs(phase);
    const ux0 = -0.42;
    const uy0 = phase >= 0 ? -1 : 0.8;
    const n = Math.hypot(ux0, uy0);
    const u = [ux0 / n, uy0 / n];
    // Chord points toward the tail, at right angles to the span.
    const v = phase >= 0 ? [u[1], -u[0]] : [-u[1], u[0]];
    if (v[0] > 0) {
      v[0] = -v[0];
      v[1] = -v[1];
    }
    const root = [1, -2];
    fill((x, y) => {
      const px = x - root[0];
      const py = y - root[1];
      const s = (px * u[0] + py * u[1]) / len;
      const c = px * v[0] + py * v[1];
      if (s < 0 || s > 1) return null;
      if (c < -1.6 * Math.sin(Math.PI * Math.min(s, 0.9))) return null;
      const chord = 9 * (1 - s) + 3;
      if (c > chord) return null;
      if (s > 0.5) {
        const finger = Math.floor(c / 2.3);
        if (c % 2.3 > 1.5 || s > 1 - finger * 0.09) return null;
      }
      if (dark) return s > 0.75 ? "#8c1530" : s > 0.45 ? "#b52a2f" : "#c4502a";
      return s > 0.8 ? "#d7263d" : s > 0.55 ? "#ff6b35" : s > 0.25 ? "#ff9f43" : "#ffd166";
    });
  };
  wing(Math.sin(t * 5 - 0.7), true);

  // Body, head, beak, crest.
  fill((x, y) => {
    if ((x * x) / 64 + (y * y) / 12 <= 1) return y > 1 ? "#ffb347" : "#ff8a3d";
    if ((x - 8.5) ** 2 + (y + 2.5) ** 2 <= 10) return "#ffd166";
    if (inTriangle(x, y, [11, -3.5], [15.5, -2], [11, -0.5])) return "#fff1b8";
    return null;
  });
  for (let i = 0; i < 5; i++) set(7 - i * 1.2, -5 - i * 0.9 - Math.sin(t * 6 + i) * 0.6, i < 2 ? "#ff6b35" : "#ffd166");
  set(9.5, -3.5, "#1a0610");

  wing(Math.sin(t * 5), false);

  // Outline every empty pixel that touches the bird.
  const out: Grid = g.map((row) => row.slice());
  for (let y = 0; y < BH; y++)
    for (let x = 0; x < BW; x++) {
      if (g[y][x]) continue;
      if (g[y - 1]?.[x] || g[y + 1]?.[x] || g[y][x - 1] || g[y][x + 1]) out[y][x] = OUTLINE;
    }
  return out;
}

interface Ember {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
}

export function startScene(canvas: HTMLCanvasElement): () => void {
  const ctx = canvas.getContext("2d")!;
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const embers: Ember[] = [];
  let W = 320;
  let raf = 0;
  let last = performance.now();
  const t0 = last;

  const resize = () => {
    const aspect = window.innerWidth / Math.max(1, window.innerHeight);
    W = Math.max(120, Math.round(H * aspect));
    canvas.width = W;
    canvas.height = H;
  };
  resize();
  window.addEventListener("resize", resize);

  const draw = (now: number) => {
    const t = (now - t0) / 1000;
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    const img = ctx.createImageData(W, H);
    const px = img.data;
    const put = (x: number, y: number, hex: string) => {
      x = Math.round(x);
      y = Math.round(y);
      if (x < 0 || y < 0 || x >= W || y >= H) return;
      const i = (y * W + x) * 4;
      px[i] = parseInt(hex.slice(1, 3), 16);
      px[i + 1] = parseInt(hex.slice(3, 5), 16);
      px[i + 2] = parseInt(hex.slice(5, 7), 16);
      px[i + 3] = 255;
    };

    // Sky: colour bands, dithered into each other.
    const horizon = 150;
    for (let y = 0; y < H; y++) {
      const f = Math.min(1, y / horizon) * (SKY.length - 1);
      const band = Math.floor(f);
      const frac = f - band;
      for (let x = 0; x < W; x++) {
        const c = frac > BAYER[(y % 4) * 4 + (x % 4)] ? SKY[Math.min(band + 1, SKY.length - 1)] : SKY[band];
        put(x, y, c);
      }
    }

    // Stars in the dark upper sky, twinkling.
    for (let i = 0; i < W * 0.4; i++) {
      const sx = Math.floor(hash(i * 3.1) * W);
      const sy = Math.floor(hash(i * 7.7) * 80);
      const tw = Math.sin(t * (1 + hash(i) * 3) + i);
      if (tw > -0.3) put(sx, sy, tw > 0.8 && hash(i * 1.3) > 0.7 ? "#ffffff" : "#b9b3e0");
    }

    // A striped sun sitting on the mountains.
    const sunX = W * 0.68;
    const sunY = 118;
    const sunR = 30;
    for (let y = sunY - sunR; y <= sunY + sunR; y++) {
      const dy = y - sunY;
      const stripe = dy > 0 && (dy % 7) < Math.max(1, Math.floor(dy / 6));
      if (stripe) continue;
      const half = Math.sqrt(Math.max(0, sunR * sunR - dy * dy));
      const c = dy < -12 ? "#fff1a8" : dy < 0 ? "#ffd166" : dy < 12 ? "#ffab52" : "#ff7a45";
      for (let x = Math.ceil(sunX - half); x <= sunX + half; x++) put(x, y, c);
    }

    // Mountains, nearer layers scrolling faster.
    for (const m of MOUNTAINS) {
      const off = reduced ? 0 : t * m.speed;
      for (let x = 0; x < W; x++) {
        const wx = (x + off) / 40;
        const h = m.base - m.amp * (noise(wx, m.seed) * 0.75 + noise(wx * 3.1, m.seed + 9) * 0.25);
        for (let y = Math.floor(h); y < H; y++) put(x, y, m.color);
      }
    }

    // The phoenix, bobbing as it flies.
    const narrow = W < H * 1.1;
    const bx = Math.round(narrow ? W * 0.55 : W * 0.72);
    const by = Math.round((narrow ? 40 : 62) + Math.sin(t * 1.3) * 5);
    const bird = phoenix(reduced ? 0.3 : t);
    for (let y = 0; y < BH; y++)
      for (let x = 0; x < BW; x++) {
        const c = bird[y][x];
        if (c) put(bx + x - OX, by + y - OY, c);
      }

    // Embers shed from the tail drift back and up, cooling as they go.
    if (!reduced) {
      if (Math.random() < 0.7) {
        embers.push({
          x: bx - 30 + Math.random() * 8,
          y: by + 6 + Math.random() * 8,
          vx: -12 - Math.random() * 18,
          vy: -4 - Math.random() * 8,
          life: 1,
        });
      }
      for (const e of embers) {
        e.x += e.vx * dt;
        e.y += e.vy * dt;
        e.life -= dt * 0.6;
        put(e.x, e.y, e.life > 0.7 ? "#fff1a8" : e.life > 0.4 ? "#ffab52" : "#d7263d");
      }
      while (embers.length > 0 && embers[0].life <= 0) embers.shift();
    }

    ctx.putImageData(img, 0, 0);
    if (!reduced) raf = requestAnimationFrame(draw);
  };
  raf = requestAnimationFrame(draw);

  return () => {
    cancelAnimationFrame(raf);
    window.removeEventListener("resize", resize);
  };
}
