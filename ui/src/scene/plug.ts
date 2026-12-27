import { Vector3 } from "three";

/** The pointer must be this far from the port to pull the plug out. */
const PULL_OUT = 0.55;
/** The port pulls the plug in when the pointer is nearer than this distance. */
const PULL_IN = 0.3;
/** Largest distance from the port. */
export const PLUG_REACH = 3;
/** The position behind the port where the metal part does not touch the case. */
const CLEAR = -0.35;

/**
 * The movement of the USB-C plug, as a distance from its position in the port.
 * The negative z direction goes away from the case.
 */
export class Plug {
  readonly offset = new Vector3();
  readonly #velocity = new Vector3();
  readonly #target = new Vector3();
  readonly #force = new Vector3();
  readonly #changed: (connected: boolean) => void;
  #state: "in" | "out" | "returning" = "in";

  constructor(changed: (connected: boolean) => void) {
    this.#changed = changed;
  }

  get connected(): boolean {
    return this.#state === "in";
  }

  /**
   * Moves the plug that the user holds. `miss` is the distance between the pointer
   * and the position of the plug in the port. It does not contain the depth, because
   * the user cannot control the depth with a mouse.
   */
  pull(offset: Vector3, miss: number): void {
    if (miss > PULL_OUT) {
      if (this.#state === "in") this.#changed(false);
      this.#state = "out";
      this.#target.copy(offset).setLength(PLUG_REACH * Math.tanh(offset.length() / PLUG_REACH));
      this.#target.z = Math.min(this.#target.z, CLEAR);
    } else if (this.#state === "in") {
      // A small movement shows that the plug can come out.
      this.#target.set(0, 0, -0.15 * miss);
    } else if (miss < PULL_IN) {
      this.connect();
    }
  }

  /** The user releases the plug. A plug that is out stays where it is. */
  release(): void {
    if (this.#state === "in") this.#target.set(0, 0, 0);
  }

  /** Moves the plug back into the port. */
  connect(): void {
    if (this.#state === "out") this.#state = "returning";
  }

  step(dt: number): void {
    if (this.#state === "returning") {
      // First align the plug with the port. If not, it goes through the case.
      const aligned = Math.hypot(this.offset.x, this.offset.y) < 0.03;
      this.#target.set(0, 0, aligned ? 0 : CLEAR);
    }
    const slices = Math.max(1, Math.ceil(dt / 0.004));
    const h = dt / slices;
    for (let i = 0; i < slices; i++) {
      this.#force.copy(this.#target).sub(this.offset).multiplyScalar(260).addScaledVector(this.#velocity, -30);
      this.#velocity.addScaledVector(this.#force, h);
      this.offset.addScaledVector(this.#velocity, h);
    }
    if (this.#state === "returning" && this.offset.length() < 0.04) {
      this.#state = "in";
      this.#target.set(0, 0, 0);
      this.#changed(true);
    }
  }
}
