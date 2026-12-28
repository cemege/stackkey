import { api } from "./api";
import { openApproval } from "./approval";
import { h } from "./dom";
import { Editor } from "./editor";
import { openGuide } from "./guide";
import { icon, setIcon } from "./icons";
import { LANGUAGES, setLanguage, t } from "./language";
import type { Light } from "./light";
import { openLights } from "./lightWindow";
import { followLights } from "./liveLights";
import { connectPresses } from "./press";
import { LEGEND_FONT } from "./scene/keycap";
import { loadParts } from "./scene/parts";
import { Stage } from "./scene/stage";
import { SwitchSound } from "./sound";
import { PAD_KEYS, type PadKey } from "./types";

const CAPTIONS: Record<PadKey, string> = { logo: "SO", c: "C", v: "V" };

async function start(): Promise<void> {
  // The keycap legends use this font. Thus load the font first.
  const [state, parts] = await Promise.all([
    api.state(),
    loadParts(),
    document.fonts.load(LEGEND_FONT, "CV"),
  ]);
  setLanguage(state.settings.language);
  const ui = document.querySelector<HTMLElement>("#ui")!;
  const canvas = document.querySelector<HTMLCanvasElement>("#stage")!;
  const sound = new SwitchSound(state.settings.sound);

  const select = (key: PadKey | null) => {
    if (key) editor.open(key, state.config[key]);
    else editor.close();
    stage.select(key);
    refresh();
  };

  const light = state.settings.modelLight;
  const stage = new Stage(canvas, parts, light, {
    select,
    press: (key, down) => presses.screen(key, down),
    plug: (connected) => sound.plug(connected),
  });
  followLights(api.readLightColors, (colors) => stage.setLiveLights(colors));
  const presses = connectPresses(stage, sound);
  let save = 0;
  const changeModel = (modelLight: Light) => {
    state.settings.modelLight = modelLight;
    stage.setLight(modelLight);
    // The slider sends many colors. Save only the last one.
    clearTimeout(save);
    save = window.setTimeout(() => api.changeSettings({ modelLight }).catch((error: unknown) => complain(String(error))), 300);
  };
  const lightButton = h("button", { type: "button", className: "chip" });
  /** Shows the light of the model in the open window. */
  let showModelLight: (light: Light) => void = () => {};
  lightButton.onclick = () => {
    showModelLight = openLights({
      model: state.settings.modelLight,
      changeModel,
      request: api.requestLights,
      openSetup: () => void openSetup(),
    });
  };
  const editor = new Editor(state.macos, {
    save: async (key, task) => {
      await api.save(key, task);
      state.config[key] = task;
      stage.react(key, "saved");
    },
    run: (key) => {
      presses.screen(key, true);
      setTimeout(() => presses.screen(key, false), 110);
      void api.run(key);
    },
    stop: () => void api.stop(),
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
    const update = state.device?.outdated ?? false;
    const ready = !update && (working || state.device?.layout === "stackkey");
    status.classList.toggle("ready", ready);
    status.textContent = t(
      update ? "status.update" : ready ? "status.ready" : state.device ? "status.setup" : "status.missing",
    );
  };
  const openSetup = async () => {
    const { device, settings } = await api.state();
    state.device = device;
    state.settings.autostart = settings.autostart;
    showStatus();
    openGuide({
      device: state.device,
      flash: {
        ...api.flash,
        device: async () => {
          state.device = await api.flash.device();
          // The keys possibly send different codes now.
          working = false;
          showStatus();
          return state.device;
        },
      },
      autostart: state.settings.autostart,
      setAutostart: (autostart) => api.changeSettings({ autostart }),
      openFirmwareFolder: () => api.openFirmwareFolder(),
      cli: state.cli,
    });
  };
  status.onclick = openSetup;
  /** Opens the setup if a different program asked for it. */
  const askSetup = async () => {
    if ((await api.takeSetupRequest()) && !document.querySelector("dialog.guide:not(.approval, .lights)")) await openSetup();
  };

  const mute = h("button", { type: "button", className: "chip" });
  const showSound = () =>
    sound.enabled ? setIcon(mute, "soundOn", t("sound.on")) : setIcon(mute, "soundOff", t("sound.off"));
  mute.onclick = () => {
    sound.enabled = !sound.enabled;
    showSound();
    api.changeSettings({ sound: sound.enabled }).catch((error: unknown) => complain(String(error)));
  };
  const reset = h("button", { type: "button", className: "chip" });
  reset.onclick = () => stage.resetView();

  const dock = {} as Record<PadKey, HTMLButtonElement>;
  const dockBar = h("nav", { className: "dock" });
  for (const key of PAD_KEYS) {
    dock[key] = h("button", { type: "button" });
    dock[key].onclick = () => select(editor.key === key ? null : key);
    dockBar.append(dock[key]);
  }
  // The list is transparent and covers the icon. Thus the system shows its usual menu.
  const language = h("select");
  const languageButton = h("div", { className: "chip glyph" }, icon("language"), language);
  language.append(...LANGUAGES.map(({ tag, name }) => h("option", { value: tag }, name)));
  language.onchange = () => {
    const tag = language.value;
    api.changeSettings({ language: tag }).then(
      () => {
        state.settings.language = tag;
        translate();
      },
      (error: unknown) => {
        language.value = state.settings.language;
        complain(String(error));
      },
    );
  };

  /** Sets all texts that are always in the window. */
  const translate = () => {
    language.value = setLanguage(state.settings.language);
    language.setAttribute("aria-label", t("language.label"));
    language.title = t("language.label");
    canvas.setAttribute("aria-label", t("stage.label"));
    dockBar.setAttribute("aria-label", t("dock.label"));
    setIcon(reset, "reset", t("view.reset"));
    showStatus();
    showSound();
    setIcon(lightButton, "light", t("light.button"));
    editor.translate();
  };
  /** Shows the settings that a different program changed. */
  const showSettings = async () => {
    state.settings = (await api.state()).settings;
    sound.enabled = state.settings.sound;
    showModelLight(state.settings.modelLight);
    stage.setLight(state.settings.modelLight);
    translate();
  };
  const refresh = () => {
    for (const key of PAD_KEYS) {
      dock[key].replaceChildren(h("kbd", {}, CAPTIONS[key]), h("span", {}, state.config[key].name));
      dock[key].classList.toggle("dirty", editor.hasDraft(key));
      dock[key].setAttribute("aria-pressed", String(editor.key === key));
    }
    ui.classList.toggle("editing", editor.key !== null);
    stage.panelWidth = editor.element.offsetWidth;
  };

  const toast = h("p", { className: "toast", role: "alert" });
  let hide = 0;
  const complain = (text: string) => {
    toast.textContent = text;
    toast.classList.add("open");
    clearTimeout(hide);
    hide = window.setTimeout(() => toast.classList.remove("open"), 9000);
  };

  /** Shows the open proposals, one after the other. */
  let asking = false;
  const askProposals = async () => {
    // A new list must not replace the proposal that the user reads now.
    if (asking) return;
    asking = true;
    const proposal = await api.proposals().then(
      ([first]) => first,
      (error: unknown) => void complain(String(error)),
    );
    if (!proposal) {
      asking = false;
      return;
    }
    const { id, key, task } = proposal;
    openApproval({
      proposal,
      current: state.config[key],
      macos: state.macos,
      draft: editor.hasDraft(key),
      answer: async (decision) => {
        await api.answer(id, decision);
        if (decision === "rejected") return;
        state.config[key] = task;
        editor.discardDraft(key);
        if (editor.key === key) editor.open(key, task);
        refresh();
        stage.react(key, "saved");
      },
      closed: (answered) => {
        asking = false;
        // Without an answer, the proposal comes back when the window opens.
        if (answered) void askProposals();
      },
    });
  };

  ui.append(
    h("header", { className: "bar" }, h("h1", {}, "StackKey"), h("div", {}, reset, lightButton, mute, languageButton, status)),
    dockBar,
    editor.element,
    toast,
  );
  addEventListener("keydown", (e) => {
    if (e.key === "Escape" && editor.key && !document.querySelector("dialog")) select(null);
  });
  translate();
  refresh();
  if (state.notices.length > 0) complain(state.notices.join("\n"));

  await api.onSettings(() => void showSettings());
  await api.onShown(() => {
    void askProposals();
    void askSetup();
  });
  void askProposals();
  void askSetup();
  await api.onKey(({ key, down }) => {
    presses.keyboard(key, down);
    if (!working) {
      working = true;
      showStatus();
    }
  });
  await api.onTask((event) => {
    if (event.status === "started") return editor.taskStarted();
    editor.taskEnded(event.key, event.scripts);
    stage.react(event.key, event.status);
    if (event.status === "failed") complain(`${state.config[event.key].name}: ${event.message}`);
  });
}

start().catch((error: unknown) => {
  document.querySelector("#ui")!.append(h("p", { className: "toast open", role: "alert" }, t("error.start", { error: String(error) })));
});
