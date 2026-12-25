// Settings live in localStorage (the one piece of state TS owns) and are
// handed to Rust at startup and whenever they change.

export interface Settings {
  invert_pitch: boolean;
  speed_blur: number;
}

const KEY = "phoenix-rising.settings";
const DEFAULTS: Settings = { invert_pitch: false, speed_blur: 0.5 };

export function loadSettings(): Settings {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? { ...DEFAULTS, ...(JSON.parse(raw) as Partial<Settings>) } : { ...DEFAULTS };
  } catch {
    return { ...DEFAULTS };
  }
}

export function saveSettings(s: Settings): void {
  localStorage.setItem(KEY, JSON.stringify(s));
}
