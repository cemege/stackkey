import { api } from "./api";
import { h } from "./dom";
import { Editor } from "./editor";
import { openGuide } from "./guide";
import { LEGEND_FONT } from "./scene/keycap";
import { loadParts } from "./scene/parts";
import { Stage } from "./scene/stage";
import { SwitchSound } from "./sound";
import { PAD_KEYS, type PadKey } from "./types";

const CAPTIONS: Record<PadKey, string> = { logo: "SO", c: "C", v: "V" };

async function start(): Promise<void> {
  // The legends are painted with this font, so it has to be there first.
  const [state, parts] = await Promise.all([
    api.state(),
    loadParts(),
    document.fonts.load(LEGEND_FONT, "CV"),
  ]);
  const ui = document.querySelector<HTMLElement>("#ui")!;
  const sound = new SwitchSound();

  const press = (key: PadKey, down: boolean) => {
    stage.press(key, down);
    if (down) sound.down();
    else sound.up();
  };
  const select = (key: PadKey | null) => {
    if (key) editor.open(key, state.config[key]);
    else editor.close();
    stage.select(key);
    refresh();
  };

  const stage = new Stage(document.querySelector<HTMLCanvasElement>("#stage")!, parts, { select, press });
  const editor = new Editor(state.macos, {
    save: async (key, task) => {
      await api.save(key, task);
      state.config[key] = task;
      stage.react(key, "saved");
    },
    run: (key) => {
      press(key, true);
      setTimeout(() => press(key, false), 110);
      void api.run(key);
    },
    pickPath: () => api.pickPath(),
    close: () => {
      const key = editor.key;
      select(null);
      if (key) dock[key].focus();
    },
    changed: () => refresh(),
  });

  const status = h("button", { type: "button", className: "chip" });
  let working = false;
  const showStatus = () => {
    const ready = working || state.device === "v1" || state.device === "v2";
    status.classList.toggle("ready", ready);
    status.textContent = ready
      ? "Klavye bağlı"
      : state.device === "factory"
        ? "Klavye bağlı, kurulum gerekiyor"
        : "Klavye bulunamadı";
  };
  status.onclick = async () => {
    Object.assign(state, await api.state());
    showStatus();
    openGuide({
      device: state.device,
      autostart: state.autostart,
      setAutostart: (enabled) => api.setAutostart(enabled),
      openFirmwareFolder: () => api.openFirmwareFolder(),
    });
  };

  const mute = h("button", { type: "button", className: "chip" });
  const showSound = () => (mute.textContent = sound.enabled ? "Ses açık" : "Ses kapalı");
  mute.onclick = () => {
    sound.toggle();
    showSound();
  };
  const reset = h("button", { type: "button", className: "chip" }, "Düzelt");
  reset.title = "Klavyeyi ilk duruşuna döndür";
  reset.onclick = () => stage.faceFront();

  const dock = {} as Record<PadKey, HTMLButtonElement>;
  const dockBar = h("nav", { className: "dock", aria: { label: "Tuşlar" } });
  for (const key of PAD_KEYS) {
    dock[key] = h("button", { type: "button" });
    dock[key].onclick = () => select(editor.key === key ? null : key);
    dockBar.append(dock[key]);
  }
  const refresh = () => {
    for (const key of PAD_KEYS) {
      dock[key].replaceChildren(h("kbd", {}, CAPTIONS[key]), h("span", {}, state.config[key].name));
      dock[key].classList.toggle("dirty", editor.hasDraft(key));
      dock[key].setAttribute("aria-pressed", String(editor.key === key));
    }
    ui.classList.toggle("editing", editor.key !== null);
  };

  const toast = h("p", { className: "toast", role: "alert" });
  let hide = 0;
  const complain = (text: string) => {
    toast.textContent = text;
    toast.classList.add("open");
    clearTimeout(hide);
    hide = window.setTimeout(() => toast.classList.remove("open"), 9000);
  };

  ui.append(
    h("header", { className: "bar" }, h("h1", {}, "StackKey"), h("div", {}, reset, mute, status)),
    dockBar,
    editor.element,
    toast,
  );
  addEventListener("keydown", (e) => {
    if (e.key === "Escape" && editor.key && !document.querySelector("dialog")) select(null);
  });
  showStatus();
  showSound();
  refresh();
  if (state.notices.length > 0) complain(state.notices.join("\n"));

  await api.onKey(({ key, down }) => {
    press(key, down);
    if (!working) {
      working = true;
      showStatus();
    }
  });
  await api.onTask((event) => {
    if (event.status === "started") return;
    stage.react(event.key, event.status);
    if (event.status === "failed") complain(`${state.config[event.key].name}: ${event.message}`);
  });
}

start().catch((error: unknown) => {
  document.querySelector("#ui")!.append(h("p", { className: "toast open", role: "alert" }, `StackKey açılamadı: ${String(error)}`));
});
