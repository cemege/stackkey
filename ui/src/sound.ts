/** Makes the switch sounds. There is no recording. */
export class SwitchSound {
  #context: AudioContext | null = null;
  enabled = localStorage.getItem("sound") !== "off";

  toggle(): boolean {
    this.enabled = !this.enabled;
    localStorage.setItem("sound", this.enabled ? "on" : "off");
    return this.enabled;
  }

  down(): void {
    this.#hit(210, 1900, 0.5);
  }

  up(): void {
    this.#hit(330, 3000, 0.2);
  }

  /** Plays the click of the USB plug. */
  plug(connected: boolean): void {
    this.#hit(connected ? 150 : 240, connected ? 2600 : 3600, 0.4);
  }

  /** Plays a low tone for the case and short noise for the plastic. */
  #hit(body: number, plastic: number, volume: number): void {
    if (!this.enabled) return;
    const ctx = (this.#context ??= new AudioContext());
    void ctx.resume();
    const now = ctx.currentTime;
    // Change the sound a little each time, because real presses also change.
    const vary = 0.96 + Math.random() * 0.08;

    const out = ctx.createGain();
    out.gain.value = volume;
    out.connect(ctx.destination);

    const thump = ctx.createOscillator();
    thump.frequency.setValueAtTime(body * vary, now);
    thump.frequency.exponentialRampToValueAtTime(body * 0.45, now + 0.06);
    const thumpGain = ctx.createGain();
    thumpGain.gain.setValueAtTime(0.55, now);
    thumpGain.gain.exponentialRampToValueAtTime(0.001, now + 0.09);
    thump.connect(thumpGain).connect(out);
    thump.start(now);
    thump.stop(now + 0.1);

    const length = Math.floor(ctx.sampleRate * 0.03);
    const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < length; i++) {
      data[i] = (Math.random() * 2 - 1) * (1 - i / length) ** 3;
    }
    const noise = ctx.createBufferSource();
    noise.buffer = buffer;
    const filter = ctx.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.value = plastic * vary;
    filter.Q.value = 0.9;
    noise.connect(filter).connect(out);
    noise.start(now);
  }
}
