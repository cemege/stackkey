/** The limits of the zoom. 1 is the initial distance. */
export const ZOOM = { min: 0.5, max: 1.25 };

/** Pixels in one line of a mouse wheel, for browsers that count lines. */
const LINE = 33;

/** Gives the zoom after a movement of the wheel. A movement up makes the pad larger. */
export function zoomBy(zoom: number, wheel: Pick<WheelEvent, "deltaY" | "deltaMode">): number {
  const pixels = wheel.deltaMode === 0 ? wheel.deltaY : wheel.deltaY * LINE;
  // One event of a fast wheel must not go from one limit to the other.
  const step = Math.min(Math.max(pixels, -120), 120);
  return Math.min(Math.max(zoom * Math.exp(-step * 0.0011), ZOOM.min), ZOOM.max);
}
