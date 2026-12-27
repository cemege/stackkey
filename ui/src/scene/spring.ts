/** Damped spring, stepped in small slices so it stays stable at any frame rate. */
export class Spring {
  velocity = 0;
  target: number;

  constructor(
    public value = 0,
    private readonly stiffness = 120,
    private readonly damping = 16,
  ) {
    this.target = value;
  }

  step(dt: number): number {
    const slices = Math.max(1, Math.ceil(dt / 0.004));
    const h = dt / slices;
    for (let i = 0; i < slices; i++) {
      const pull = (this.target - this.value) * this.stiffness;
      this.velocity += (pull - this.velocity * this.damping) * h;
      this.value += this.velocity * h;
    }
    return this.value;
  }
}
