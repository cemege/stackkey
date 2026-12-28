import { ColorPicker } from "./colorPicker";
import { h } from "./dom";
import type { LightRequest, Lights } from "./keyboardLights";
import { t } from "./language";
import type { Light } from "./light";
import { LightsPanel } from "./lightsPanel";

const MODES = ["cycle", "single"] as const;

interface Options {
  /** The lights of the model on the screen. */
  model: Light;
  changeModel(light: Light): void;
  /** Reads or changes the lights of the real keyboard. */
  request(request: LightRequest): Promise<Lights>;
  openSetup(): void;
}

/**
 * Opens the window for the lights of the keyboard and of the model. Returns a function
 * that shows a light of the model that a different program selected.
 */
export function openLights(options: Options): (light: Light) => void {
  const model = modelPanel(options.model, options.changeModel);
  const own = h("section", {}, h("h3", {}, t("light.model")), model.element);
  const keyboard = new LightsPanel({
    request: options.request,
    openSetup: () => {
      dialog.close();
      options.openSetup();
    },
    // The model shows the real lights if there are some. Then it needs no light of its own.
    connected: (connected) => (own.hidden = connected),
  });
  const close = h("button", { type: "button", className: "icon", aria: { label: t("guide.close") } }, "×");
  const dialog = h(
    "dialog",
    { className: "guide lights" },
    h("header", {}, h("h2", {}, t("light.title")), close),
    keyboard.element,
    own,
  );
  close.onclick = () => dialog.close();
  dialog.onclick = (e) => {
    if (e.target === dialog) dialog.close();
  };
  dialog.onclose = () => {
    keyboard.dispose();
    dialog.remove();
  };
  document.body.append(dialog);
  dialog.showModal();
  return model.set;
}

/** The lights of the model on the screen without a keyboard. */
function modelPanel(light: Light, changed: (light: Light) => void) {
  const change = (next: Light) => {
    set(next);
    changed(next);
  };
  const modes = MODES.map((mode) => {
    const button = h("button", { type: "button" }, t(`light.${mode}`));
    button.onclick = () => change({ ...light, mode });
    return { mode, button };
  });
  const picker = new ColorPicker((hue) => change({ mode: "single", hue }));
  const set = (next: Light) => {
    light = next;
    for (const m of modes) m.button.setAttribute("aria-pressed", String(m.mode === light.mode));
    picker.element.hidden = light.mode !== "single";
    picker.set(light.hue);
  };
  set(light);
  const element = h(
    "section",
    { className: "model-light" },
    h("div", { className: "modes" }, ...modes.map((m) => m.button)),
    picker.element,
  );
  return { element, set };
}
