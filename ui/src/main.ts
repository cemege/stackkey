import { api } from "./api";
import { openApproval } from "./approval";
import { h } from "./dom";
import { Editor } from "./editor";
import { openGuide } from "./guide";
import { icon, setIcon } from "./icons";
import { LANGUAGES, setLanguage, t } from "./language";
import { loadLight, saveLight } from "./light";
import { LightMenu } from "./lightMenu";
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
  setLanguage(state.config.language);
  const ui = document.querySelector<HTMLElement>("#ui")!;
  const canvas = document.querySelector<HTMLCanvasElement>("#stage")!;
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

  const light = loadLight();
  const stage = new Stage(canvas, parts, light, {
    select,
    press,
    plug: (connected) => sound.plug(connected),
  });
  const lightMenu = new LightMenu(light, (changed) => {
    stage.setLight(changed);
    saveLight(changed);
  });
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
  status.onclick = async () => {
    Object.assign(state, await api.state());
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
      autostart: state.autostart,
      setAutostart: (enabled) => api.setAutostart(enabled),
      openFirmwareFolder: () => api.openFirmwareFolder(),
      cli: state.cli,
    });
  };

  const mute = h("button", { type: "button", className: "chip" });
  const showSound = () =>
    sound.enabled ? setIcon(mute, "soundOn", t("sound.on")) : setIcon(mute, "soundOff", t("sound.off"));
  mute.onclick = () => {
    sound.toggle();
    showSound();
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
    api.setLanguage(tag).then(
      () => {
        state.config.language = tag;
        translate();
      },
      (error: unknown) => {
        language.value = state.config.language;
        complain(String(error));
      },
    );
  };

  /** Sets all texts that are always in the window. */
  const translate = () => {
    language.value = setLanguage(state.config.language);
    language.setAttribute("aria-label", t("language.label"));
    language.title = t("language.label");
    canvas.setAttribute("aria-label", t("stage.label"));
    dockBar.setAttribute("aria-label", t("dock.label"));
    setIcon(reset, "reset", t("view.reset"));
    showStatus();
    showSound();
    lightMenu.translate();
    editor.translate();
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
    h("header", { className: "bar" }, h("h1", {}, "StackKey"), h("div", {}, reset, lightMenu.element, mute, languageButton, status)),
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

  await api.onShown(() => void askProposals());
  void askProposals();
  await api.onKey(({ key, down }) => {
    press(key, down);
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
