/** Red, green and blue of one light, from 0 to 255. */
export type Rgb = [number, number, number];

/** Time between two reads, in milliseconds. The fastest effect has a new picture each 5 ms. */
const READ_PAUSE = 16;
/** Time to the next try if the keyboard does not tell its colors, in milliseconds. */
const RETRY_PAUSE = 1000;

/**
 * Reads the colors of the real lights again and again while the window is visible, and
 * gives them to `show`. `null` tells that there is no keyboard that can tell its colors.
 * Returns a function that stops this.
 */
export function followLights(read: () => Promise<Rgb[] | null>, show: (colors: Rgb[] | null) => void): () => void {
  let stopped = false;
  let timer = 0;
  const next = async () => {
    // A hidden window needs no colors. The first look after it becomes visible comes soon.
    if (document.hidden) {
      timer = window.setTimeout(next, RETRY_PAUSE);
      return;
    }
    const colors = await read().catch(() => null);
    if (stopped) return;
    show(colors);
    timer = window.setTimeout(next, colors ? READ_PAUSE : RETRY_PAUSE);
  };
  void next();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}

/**
 * Converts the colors of the lights to the colors of `count` lamps of the model, which are
 * from 0 to 1. The values of a light are linear, the same as in the model.
 */
export function toLamps(colors: Rgb[], count: number): Rgb[] {
  return Array.from({ length: count }, (_, i) => {
    const color = colors[Math.floor((i * colors.length) / count)] ?? [0, 0, 0];
    // White uses the three parts of a light. Thus decrease it to the brightness of a color.
    const scale = 1 / (255 + Math.min(...color));
    return color.map((part) => part * scale) as Rgb;
  });
}
