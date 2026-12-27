import { h } from "./dom";
import { setIcon } from "./icons";
import { t } from "./language";
import { COLORS, type Light } from "./light";

const SWATCHES = [...COLORS, { name: "white", hue: null }] as const;
const MODES = ["cycle", "single"] as const;

/** Button with a small menu. The user selects the lights of the model in it. */
export class LightMenu {
  readonly element = h("div", { className: "light" });
  readonly #button = h("button", { type: "button", className: "chip", aria: { expanded: "false" } });
  readonly #menu = h("div", { className: "light-menu", hidden: true });
  readonly #modes = MODES.map((mode) => {
    const button = h("button", { type: "button" });
    button.onclick = () => this.#change({ ...this.#light, mode });
    return { mode, button };
  });
  readonly #swatches = SWATCHES.map(({ name, hue }) => {
    const button = h("button", { type: "button", className: "swatch" });
    button.style.background = hue === null ? "#fff" : `hsl(${hue} 100% 50%)`;
    button.onclick = () => this.#change({ mode: "single", hue });
    return { name, hue, button };
  });
  readonly #slider = h("input", { type: "range", min: "0", max: "359", className: "hue" });
  readonly #colors = h("div", { className: "colors" });
  readonly #note = h("small");
  readonly #changed: (light: Light) => void;
  #light: Light;

  constructor(light: Light, changed: (light: Light) => void) {
    this.#light = light;
    this.#changed = changed;
    this.#colors.append(h("div", { className: "swatches" }, ...this.#swatches.map((s) => s.button)), this.#slider);
    this.#menu.append(
      h("div", { className: "modes" }, ...this.#modes.map((m) => m.button)),
      this.#colors,
      this.#note,
    );
    this.element.append(this.#button, this.#menu);

    this.#button.onclick = () => this.#open(this.#menu.hidden === true);
    this.#slider.oninput = () => this.#change({ mode: "single", hue: Number(this.#slider.value) });
    addEventListener("pointerdown", (e) => {
      if (!this.element.contains(e.target as Node)) this.#open(false);
    });
    this.element.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || this.#menu.hidden) return;
      // Close only this menu, not the task editor.
      e.stopPropagation();
      this.#open(false);
      this.#button.focus();
    });
    this.translate();
    this.#show();
  }

  translate(): void {
    setIcon(this.#button, "light", t("light.button"));
    for (const { mode, button } of this.#modes) button.textContent = t(`light.${mode}`);
    for (const { name, button } of this.#swatches) {
      button.title = t(`color.${name}`);
      button.setAttribute("aria-label", button.title);
    }
    this.#slider.setAttribute("aria-label", t("light.hue"));
    this.#note.textContent = t("light.note");
  }

  /** Shows a light that a different program selected. */
  set(light: Light): void {
    this.#light = light;
    this.#show();
  }

  #open(open: boolean): void {
    this.#menu.hidden = !open;
    this.#button.setAttribute("aria-expanded", String(open));
  }

  #change(light: Light): void {
    this.set(light);
    this.#changed(light);
  }

  #show(): void {
    const { mode, hue } = this.#light;
    for (const m of this.#modes) m.button.setAttribute("aria-pressed", String(m.mode === mode));
    for (const s of this.#swatches) s.button.setAttribute("aria-pressed", String(s.hue === hue));
    this.#colors.hidden = mode !== "single";
    if (hue !== null) this.#slider.value = String(hue);
  }
}
