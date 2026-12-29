import { NOZZLES, project, renderCorvette, type Pose } from "./corvette-sprite";

// The landing page's pixel-art scene: a dusk sky, a striped sun, scrolling
// mountains and a corvette cruising across it, trailing engine sparks. Drawn at a low
// resolution (180 pixels tall) and scaled up with no smoothing.

const H = 180;
const SW = 120; // the ship's drawing grid
const SH = 80;

const SKY = ["#0b1020", "#151638", "#26194d", "#40205e", "#652a66", "#933766", "#c44c5c", "#e8694f", "#ff8f4a"];
const MOUNTAINS = [
  { color: "#4a1f4f", base: 128, amp: 22, speed: 4, seed: 1 },
  { color: "#2c1438", base: 142, amp: 16, speed: 9, seed: 2 },
  { color: "#170a22", base: 156, amp: 10, speed: 18, seed: 3 },
];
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

    // The corvette, bobbing and banking gently as it cruises.
    const narrow = W < H * 1.1;
    const bx = Math.round(narrow ? W * 0.55 : W * 0.72);
    const tt = reduced ? 0.6 : t;
    const by = Math.round((narrow ? 40 : 60) + Math.sin(tt * 1.3) * 4);
    const pose: Pose = {
      yaw: 0.28 + Math.sin(tt * 0.4) * 0.06,
      pitch: 0.03 + Math.sin(tt * 1.3 + 1.2) * 0.03,
      roll: 0.2 + Math.sin(tt * 0.7) * 0.1,
      view: 0.58,
      scale: narrow ? 2.6 : 3.4,
    };
    const ship = renderCorvette(pose, SW, SH, SW / 2, SH / 2);
    for (let y = 0; y < SH; y++)
      for (let x = 0; x < SW; x++) {
        const c = ship[y][x];
        if (c) put(bx + x - SW / 2, by + y - SH / 2, c);
      }

    // Sparks shed from the engines drift back, cooling as they go.
    if (!reduced) {
      for (const n of NOZZLES) {
        if (Math.random() > 0.35) continue;
        const [nx, ny] = project(n, pose);
        embers.push({
          x: bx + nx + Math.random() * 2 - 1,
          y: by + ny + Math.random() * 2 - 1,
          vx: -30 - Math.random() * 25,
          vy: -2 + Math.random() * 4,
          life: 1,
        });
      }
      for (const e of embers) {
        e.x += e.vx * dt;
        e.y += e.vy * dt;
        e.life -= dt * 0.9;
        put(e.x, e.y, e.life > 0.75 ? "#fff1a8" : e.life > 0.45 ? "#ffab52" : "#d7263d");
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
