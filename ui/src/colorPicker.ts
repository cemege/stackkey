import { h } from "./dom";
import { t } from "./language";
import { COLORS } from "./light";

const SWATCHES = [...COLORS, { name: "white", hue: null }] as const;

/** Color buttons and a slider for the hue. */
export class ColorPicker {
  readonly element = h("div", { className: "colors" });
  readonly #swatches = SWATCHES.map(({ name, hue }) => {
    const label = t(`color.${name}`);
    const button = h("button", { type: "button", className: "swatch", title: label, aria: { label } });
    button.style.background = hue === null ? "#fff" : `hsl(${hue} 100% 50%)`;
    button.onclick = () => this.#change(hue);
    return { hue, button };
  });
  readonly #slider = h("input", {
    type: "range",
    min: "0",
    max: "359",
    className: "hue",
    aria: { label: t("light.hue") },
  });
  readonly #changed: (hue: number | null) => void;

  /** `changed` gets the hue in degrees, or `null` for white. */
  constructor(changed: (hue: number | null) => void) {
    this.#changed = changed;
    this.#slider.oninput = () => this.#change(Number(this.#slider.value));
    this.element.append(h("div", { className: "swatches" }, ...this.#swatches.map((s) => s.button)), this.#slider);
  }

  set(hue: number | null): void {
    for (const s of this.#swatches) s.button.setAttribute("aria-pressed", String(s.hue === hue));
    if (hue !== null) this.#slider.value = String(hue);
  }

  #change(hue: number | null): void {
    this.set(hue);
    this.#changed(hue);
  }
}
