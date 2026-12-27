import { Vector3 } from "three";

/** Number of points that control the shape of the cable. */
export const NODES = 40;
/** The first points move with the plug. The last points do not move. */
const FIXED = 5;
/** Largest distance that the user can pull the cable. */
export const REACH = 2;

const PULL_BACK = 55;
const TENSION = 900;
const GRIP = 12000;

/**
 * Gives the weights of the four points that shape the cable at `along` (0 to 1).
 * This is a uniform cubic B-spline. The shader in `cable.ts` uses the same formula.
 */
function weights(along: number): { first: number; w: [number, number, number, number] } {
  const place = Math.min(Math.max(along, 0), 1) * (NODES - 3);
  const first = Math.min(Math.floor(place), NODES - 4);
  const t = place - first;
  const s = 1 - t;
  return {
    first,
    w: [
      (s * s * s) / 6,
      (3 * t * t * t - 6 * t * t + 4) / 6,
      (3 * s * s * s - 6 * s * s + 4) / 6,
      (t * t * t) / 6,
    ],
  };
}

/**
 * The movement of the cable, as a distance from its initial shape. Each point
 * pulls its neighbors and goes back to its initial position.
 */
export class Rope {
  /** The distance of each point from its initial position. */
  readonly nodes = Array.from({ length: NODES }, () => new Vector3());
  /** The distance of the plug from the port. */
  readonly start = new Vector3();
  readonly #velocities = Array.from({ length: NODES }, () => new Vector3());
  readonly #target = new Vector3();
  readonly #force = new Vector3();
  readonly #held = new Vector3();
  #grip: ReturnType<typeof weights> | null = null;

  /** Holds the cable at `along`. */
  grab(along: number): void {
    this.#grip = weights(along);
    this.offset(along, this.#target);
  }

  /** Moves the point that the user holds. The cable resists more at a larger distance. */
  pull(offset: Vector3): void {
    this.#target.copy(offset).setLength(REACH * Math.tanh(offset.length() / REACH));
  }

  release(): void {
    this.#grip = null;
  }

  /** Gives the distance from the initial shape at `along`. */
  offset(along: number, target = new Vector3()): Vector3 {
    return this.#blend(weights(along), target);
  }

  /** Calculates the next position. A high `damping` stops the swing. */
  step(dt: number, damping = 2.6): void {
    for (let i = 0; i < FIXED; i++) this.nodes[i]!.copy(this.start);
    const slices = Math.max(1, Math.ceil(dt / 0.004));
    const h = dt / slices;
    for (let slice = 0; slice < slices; slice++) {
      const grip = this.#grip;
      if (grip) this.#blend(grip, this.#held).sub(this.#target);
      for (let i = FIXED; i < NODES - FIXED; i++) {
        const node = this.nodes[i]!;
        const velocity = this.#velocities[i]!;
        const weight = grip?.w[i - grip.first] ?? 0;
        this.#force
          .copy(this.nodes[i - 1]!).add(this.nodes[i + 1]!).addScaledVector(node, -2).multiplyScalar(TENSION)
          .addScaledVector(node, -PULL_BACK)
          .addScaledVector(velocity, -damping - weight * 120);
        if (weight > 0) this.#force.addScaledVector(this.#held, -GRIP * weight);
        velocity.addScaledVector(this.#force, h);
      }
      for (let i = FIXED; i < NODES - FIXED; i++) this.nodes[i]!.addScaledVector(this.#velocities[i]!, h);
    }
  }

  #blend({ first, w }: ReturnType<typeof weights>, target: Vector3): Vector3 {
    target.set(0, 0, 0);
    w.forEach((weight, i) => target.addScaledVector(this.nodes[first + i]!, weight));
    return target;
  }
}
