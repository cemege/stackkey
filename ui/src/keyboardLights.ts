// The same types as in crates/stackkey-device.
import effects from "./effects.json";
import { COLORS } from "./light";

export type EffectName =
  | "solid"
  | "breathing"
  | "rainbow-mood"
  | "rainbow-swirl"
  | "snake"
  | "knight"
  | "christmas"
  | "gradient"
  | "rgb-test"
  | "alternating"
  | "twinkle";

/** What the user can select for an effect. An option with one value is not available. */
export interface Effect {
  name: EffectName;
  color: boolean;
  brightness: boolean;
  speeds: number;
  directions: number;
  ranges: number;
  randomColors: boolean;
}

/** A Rust test compares this list with the effects of the firmware. */
export const EFFECTS = effects as Effect[];

export const DIRECTIONS = ["forward", "reverse"] as const;

export interface LightChange {
  effect?: EffectName;
  /** 1 is the slowest. */
  speed?: number;
  direction?: (typeof DIRECTIONS)[number];
  /** The part of all colors. The highest value is all colors. */
  range?: number;
  randomColors?: boolean;
  /** `rrggbb`. */
  color?: string;
  /** From 1 to 100. */
  brightness?: number;
}

export type LightRequest = "read" | "off" | { on: LightChange };

/** The lights of the keyboard. A value is missing if the effect does not use it. */
export type Lights = { power: "off" } | ({ power: "on" } & LightChange);

export type LightsProblem = "notConnected" | "noFirmware" | "oldFirmware" | "failed";

/** The values that an effect uses if the user does not select them. */
export function defaults({ name, speeds, directions, ranges, randomColors }: Effect): LightChange {
  return {
    effect: name,
    ...(speeds > 1 && { speed: 1 }),
    ...(directions > 1 && { direction: "forward" as const }),
    ...(ranges > 1 && { range: ranges }),
    ...(randomColors && { randomColors: false }),
  };
}

/** Makes `rrggbb` from a hue in degrees. `null` is white. */
export function toColor(hue: number | null): string {
  if (hue === null) return "ffffff";
  const part = (offset: number) => {
    const place = (offset + hue / 60) % 6;
    const value = Math.min(Math.max(Math.abs(place - 3) - 1, 0), 1);
    return Math.round(value * 255).toString(16).padStart(2, "0");
  };
  return part(0) + part(4) + part(2);
}

/** Gets the hue of `rrggbb`. White has no hue. */
export function toHue(color: string): number | null {
  const [red, green, blue] = [0, 2, 4].map((i) => parseInt(color.slice(i, i + 2), 16)) as [number, number, number];
  const highest = Math.max(red, green, blue);
  const range = highest - Math.min(red, green, blue);
  if (range === 0) return null;
  const sector =
    highest === red ? (green - blue) / range : highest === green ? 2 + (blue - red) / range : 4 + (red - green) / range;
  const hue = Math.round(sector * 60 + 360) % 360;
  // The firmware has only 256 hues. Thus a color comes back slightly different.
  return COLORS.find((known) => Math.abs(((hue - known.hue + 540) % 360) - 180) <= 2)?.hue ?? hue;
}
