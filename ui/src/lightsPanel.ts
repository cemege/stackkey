import { ColorPicker } from "./colorPicker";
import { h } from "./dom";
import {
  DIRECTIONS,
  EFFECTS,
  defaults,
  toColor,
  toHue,
  type LightChange,
  type LightRequest,
  type Lights,
  type LightsProblem,
} from "./keyboardLights";
import { t } from "./language";

/** Time from the last change to the message, in milliseconds. A slider sends many changes. */
const SEND_DELAY = 200;
/** Time between two looks at the keyboard, in milliseconds. */
const READ_INTERVAL = 2000;

interface Options {
  /** Fails with a `LightsProblem`. */
  request(request: LightRequest): Promise<Lights>;
  openSetup(): void;
  /** Tells if the lights of the keyboard are known. */
  connected(connected: boolean): void;
}

/** Shows and changes the lights of the real keyboard. */
export class LightsPanel {
  readonly element = h("section", { className: "lights-panel" });
  readonly #options: Options;
  readonly #problem = h("p", { className: "lights-problem", role: "status" });
  readonly #setup = h("button", { type: "button", className: "primary" }, t("light.setup"));
  readonly #power = h("input", { type: "checkbox", id: "light-power" });
  readonly #powerRow = h("div", { className: "setting" }, h("label", { htmlFor: "light-power" }, t("light.power")), this.#power);
  readonly #effects = EFFECTS.map((effect) => {
    const button = h(
      "button",
      { type: "button" },
      h("strong", {}, t(`effect.${effect.name}`)),
      h("small", {}, t(`effect.${effect.name}.about`)),
    );
    button.onclick = () => this.#select(defaults(effect));
    return { effect, button };
  });
  readonly #list = h(
    "div",
    { className: "effects", role: "group", aria: { label: t("light.effect") } },
    ...this.#effects.map((e) => e.button),
  );

  readonly #speed = slider("light.speed", (speed) => this.#adjust({ speed }));
  readonly #range = slider("light.range", (range) => this.#adjust({ range }));
  readonly #brightness = slider("light.brightness", (brightness) => this.#adjust({ brightness }));
  readonly #directions = DIRECTIONS.map((direction) => {
    const button = h("button", { type: "button" }, t(`light.${direction}`));
    button.onclick = () => this.#adjust({ direction });
    return { direction, button };
  });
  readonly #directionRow = h(
    "div",
    { className: "modes", role: "group", aria: { label: t("light.direction") } },
    ...this.#directions.map((d) => d.button),
  );
  readonly #random = h("input", { type: "checkbox", id: "light-random" });
  readonly #randomRow = h("div", { className: "setting" }, h("label", { htmlFor: "light-random" }, t("light.random")), this.#random);
  readonly #picker = new ColorPicker((hue) => this.#adjust({ color: toColor(hue) }));
  readonly #controls = h(
    "div",
    { className: "light-options" },
    this.#speed.row,
    this.#directionRow,
    this.#range.row,
    this.#randomRow,
    this.#picker.element,
    this.#brightness.row,
  );

  #lights: Lights | null = null;
  /** The last values that the user saw. An effect that does not use them does not tell them. */
  #color = toColor(0);
  #level: number | undefined;
  #waiting: LightRequest | null = null;
  #busy = false;
  #timer = 0;
  readonly #reader: number;

  constructor(options: Options) {
    this.#options = options;
    this.#setup.onclick = () => options.openSetup();
    this.#power.onchange = () => this.#send(this.#power.checked ? { on: {} } : "off", 0);
    this.#random.onchange = () => this.#adjust({ randomColors: this.#random.checked });
    this.element.append(this.#problem, this.#setup, this.#powerRow, this.#list, this.#controls);
    this.#show(null);
    this.#send("read", 0);
    // The keys and the command line can also change the lights.
    this.#reader = window.setInterval(() => {
      if (!this.#busy && !this.#waiting) this.#send("read", 0);
    }, READ_INTERVAL);
  }

  /** Stops the communication. A change that waits goes to the keyboard immediately. */
  dispose(): void {
    clearInterval(this.#reader);
    clearTimeout(this.#timer);
    void this.#flush();
  }

  /** Changes one value of the current effect. */
  #adjust(change: LightChange): void {
    if (this.#lights?.power !== "on") return;
    const { power: _, ...current } = this.#lights;
    this.#select({ ...current, ...change });
  }

  /** Sends all values that the effect uses. */
  #select(light: LightChange): void {
    const effect = EFFECTS.find(({ name }) => name === light.effect);
    this.#color = light.color ?? this.#color;
    this.#level = light.brightness ?? this.#level;
    const on = { ...light };
    delete on.color;
    delete on.brightness;
    if (!effect || (effect.color && !light.randomColors)) on.color = this.#color;
    if ((!effect || effect.brightness) && this.#level !== undefined) on.brightness = this.#level;
    this.#show({ power: "on", ...on });
    this.#send({ on }, SEND_DELAY);
  }

  #send(request: LightRequest, delay: number): void {
    this.#waiting = request;
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => {
      this.#timer = 0;
      void this.#flush();
    }, delay);
  }

  /** Sends the last request. Only one request is active at a time. */
  async #flush(): Promise<void> {
    if (this.#busy || !this.#waiting) return;
    const request = this.#waiting;
    this.#waiting = null;
    this.#busy = true;
    const answer = await this.#options.request(request).then(
      (lights) => ({ lights, problem: undefined }),
      (problem: LightsProblem) => ({ lights: null, problem }),
    );
    this.#busy = false;
    // The user possibly changed a value during the request. Then this answer is too old.
    if (!this.#waiting) this.#show(answer.lights, answer.problem);
    else if (this.#timer === 0) void this.#flush();
  }

  #show(lights: Lights | null, problem?: LightsProblem): void {
    this.#lights = lights;
    this.#options.connected(lights !== null);
    this.#problem.hidden = lights !== null;
    this.#problem.textContent = t(problem ? `light.problem.${problem}` : "light.reading");
    this.#setup.hidden = problem !== "noFirmware" && problem !== "oldFirmware";
    this.#powerRow.hidden = this.#list.hidden = lights === null;
    this.#power.checked = lights?.power === "on";
    const on: LightChange = lights?.power === "on" ? lights : {};
    this.#color = on.color ?? this.#color;
    this.#level = on.brightness ?? this.#level;

    const current = EFFECTS.find(({ name }) => name === on.effect);
    for (const { effect, button } of this.#effects) {
      const isNew = effect === current && button.getAttribute("aria-pressed") !== "true";
      button.setAttribute("aria-pressed", String(effect === current));
      // The list shows only some of the effects at the same time.
      if (isNew) button.scrollIntoView({ block: "nearest" });
    }
    this.#controls.hidden = lights?.power !== "on";
    this.#speed.set(on.speed, current?.speeds ?? 1);
    this.#range.set(on.range, current?.ranges ?? 1);
    this.#brightness.set(on.brightness, 100);
    this.#directionRow.hidden = on.direction === undefined;
    for (const { direction, button } of this.#directions) {
      button.setAttribute("aria-pressed", String(direction === on.direction));
    }
    this.#randomRow.hidden = on.randomColors === undefined;
    this.#random.checked = on.randomColors ?? false;
    this.#picker.element.hidden = on.color === undefined;
    if (on.color !== undefined) this.#picker.set(toHue(on.color));
  }
}

/** Makes a slider with a label. The slider is hidden without a value. */
function slider(key: "light.speed" | "light.range" | "light.brightness", changed: (value: number) => void) {
  const id = key.replace(".", "-");
  const input = h("input", { type: "range", min: "1", id });
  const row = h("div", { className: "slider" }, h("label", { htmlFor: id }, t(key)), input);
  input.oninput = () => changed(Number(input.value));
  return {
    row,
    set(value: number | undefined, max: number) {
      row.hidden = value === undefined;
      if (value === undefined) return;
      input.max = String(max);
      input.value = String(value);
    },
  };
}
