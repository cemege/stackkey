/** The colors that the user can select, in the sequence of the color cycle. */
export const COLORS = [
  { name: "blue", hue: 200 },
  { name: "darkBlue", hue: 235 },
  { name: "purple", hue: 270 },
  { name: "pink", hue: 315 },
  { name: "red", hue: 0 },
  { name: "orange", hue: 25 },
  { name: "yellow", hue: 52 },
  { name: "green", hue: 120 },
] as const;

/** Time from one color of the cycle to the next color, in seconds. */
export const COLOR_TIME = 4;

export interface Light {
  /** `cycle` goes slowly through all colors. `single` shows one color. */
  mode: "cycle" | "single";
  /** The color for `single`, from 0 to 359 degrees. `null` is white. */
  hue: number | null;
}

/**
 * Gives the hue of the cycle at a time. Equal steps of the hue would show green
 * for a long time and orange for a very short time. Thus each color gets the same time.
 */
export function cycleHue(seconds: number): number {
  const place = seconds / COLOR_TIME;
  const index = Math.floor(place) % COLORS.length;
  const from = COLORS[index]!.hue;
  const to = COLORS[(index + 1) % COLORS.length]!.hue;
  // The hue only increases. After 359 degrees it starts again at 0.
  const distance = (to - from + 360) % 360;
  return (from + distance * (place % 1)) % 360;
}

/** Gives the hue that the lights show at a time. `null` is white. */
export function hueAt(light: Light, seconds: number): number | null {
  return light.mode === "cycle" ? cycleHue(seconds) : light.hue;
}

const STORAGE_KEY = "light";

export function saveLight(light: Light): void {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(light));
}

/** Reads the saved light. If there is no correct value, the lights show the cycle. */
export function loadLight(): Light {
  const light: Light = { mode: "cycle", hue: COLORS[0].hue };
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Partial<Light> | null;
    if (saved?.mode === "single") light.mode = "single";
    const hue = saved?.hue;
    if (hue === null || (typeof hue === "number" && hue >= 0 && hue < 360)) light.hue = hue;
  } catch {
    // The saved text is not JSON. Use the default light.
  }
  return light;
}
