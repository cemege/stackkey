import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Flash } from "./flash";
import { EFFECTS, defaults, toColor, type LightChange, type LightRequest, type Lights } from "./keyboardLights";
import type { Rgb } from "./liveLights";
import type { Decision, FlashEvent, KeyEvent, PadKey, Proposal, Settings, Snapshot, Task, TaskEvent } from "./types";

export interface Api {
  state(): Promise<Snapshot>;
  save(key: PadKey, task: Task): Promise<void>;
  run(key: PadKey): Promise<void>;
  /** Stops the task that runs now. */
  stop(): Promise<void>;
  pickPath(): Promise<string | null>;
  changeSettings(change: Partial<Settings>): Promise<void>;
  /** Reads or changes the lights of the keyboard. Fails with a `LightsProblem`. */
  requestLights(request: LightRequest): Promise<Lights>;
  /** Reads the present color of each light, or `null` without a keyboard that can tell them. */
  readLightColors(): Promise<Rgb[] | null>;
  /** Tells one time if a different program asked for the keyboard setup. */
  takeSetupRequest(): Promise<boolean>;
  openFirmwareFolder(): Promise<void>;
  flash: Flash;
  proposals(): Promise<Proposal[]>;
  answer(id: string, decision: Decision): Promise<void>;
  onShown(handler: () => void): Promise<unknown>;
  /** A different program changed the settings. */
  onSettings(handler: () => void): Promise<unknown>;
  onKey(handler: (event: KeyEvent) => void): Promise<unknown>;
  onTask(handler: (event: TaskEvent) => void): Promise<unknown>;
}

const desktop: Api = {
  state: () => invoke("get_state"),
  save: (key, task) => invoke("save_task", { key, task }),
  run: (key) => invoke("run_key", { key }),
  stop: () => invoke("stop_task"),
  pickPath: () => invoke("pick_path"),
  changeSettings: (change) => invoke("change_settings", { change }),
  requestLights: (request) => invoke("request_lights", { request }),
  readLightColors: () => invoke("read_light_colors"),
  takeSetupRequest: () => invoke("take_setup_request"),
  openFirmwareFolder: () => invoke("open_firmware_folder"),
  flash: {
    start: (job) => invoke("start_flash", { job }),
    cancel: () => invoke("cancel_flash"),
    subscribe: (handler) => listen<FlashEvent>("flash", (e) => handler(e.payload)),
    device: async () => (await desktop.state()).device,
  },
  proposals: () => invoke("show_proposals"),
  answer: (id, decision) => invoke("answer_proposal", { id, decision }),
  onShown: (handler) => listen("window-shown", handler),
  onSettings: (handler) => listen("settings-changed", handler),
  onKey: (handler) => listen<KeyEvent>("pad-key", (e) => handler(e.payload)),
  onTask: (handler) => listen<TaskEvent>("pad-task", (e) => handler(e.payload)),
};

const SAMPLE_PROPOSAL: Proposal = {
  id: "sample",
  key: "c",
  task: {
    name: "Start work",
    steps: [
      { type: "runProgram", program: "C:\\Program Files\\Example\\example.exe", args: ["--open", "C:\\Projects\\my app"] },
      { type: "wait", ms: 1500 },
      { type: "shortcut", chord: { modifiers: ["primary", "shift"], key: "P" } },
      { type: "typeText", text: "Good morning" },
    ],
  },
};

/** Shows each step of a flash, without a keyboard. */
function previewFlash(): Flash {
  let handle: (event: FlashEvent) => void = () => {};
  let device: Snapshot["device"] = { model: null, layout: "factory", outdated: false };
  let timer = 0;
  return {
    start: async ({ model, layout }) => {
      const parts = Array.from({ length: 21 }, (_, i) => i * 5);
      const events: FlashEvent[] = [
        { stage: "erasing" },
        ...parts.map((percent) => ({ stage: "writing" as const, percent })),
        ...parts.map((percent) => ({ stage: "checking" as const, percent })),
        { stage: "done" },
      ];
      const next = () => {
        const event = events.shift();
        if (!event) return;
        if (event.stage === "done") device = { model, layout, outdated: false };
        handle(event);
        timer = window.setTimeout(next, 60);
      };
      handle({ stage: "waiting" });
      timer = window.setTimeout(next, 4000);
    },
    cancel: async () => {
      clearTimeout(timer);
      handle({ stage: "failed", reason: "cancelled", detail: "" });
    },
    subscribe: async (handler) => {
      handle = handler;
      return () => (handle = () => {});
    },
    device: async () => device,
  };
}

/** Keeps the lights in the memory, without a keyboard. */
function previewLights(): Pick<Api, "requestLights" | "readLightColors"> {
  let on = true;
  let light: LightChange = { ...defaults(EFFECTS[4]!), color: "ff0000", brightness: 60 };
  return {
    requestLights: async (request) => {
      if (request !== "read") on = request !== "off";
      if (typeof request === "object") light = request.on.effect ? request.on : { ...light, ...request.on };
      return on ? { power: "on", ...light } : { power: "off" };
    },
    // The preview does not simulate the effects. Without a color, it shows a rainbow.
    readLightColors: async () =>
      Array.from({ length: 5 }, (_, i) => {
        const color = light.color ?? toColor((performance.now() / 20 + i * 72) % 360);
        const level = on ? (light.brightness ?? 100) / 100 : 0;
        return [0, 2, 4].map((at) => parseInt(color.slice(at, at + 2), 16) * level) as Rgb;
      }),
  };
}

/** Sample data. `npm run dev` shows the page in a browser, without the app. */
function preview(): Api {
  const chord = (key: string): Task["steps"] => [
    { type: "shortcut", chord: { modifiers: ["primary"], key } },
  ];
  const config: Snapshot["config"] = {
    logo: {
      name: "Stack Overflow",
      steps: [{ type: "openUrl", url: "https://stackoverflow.com" }],
    },
    c: { name: "Copy", steps: chord("C") },
    v: { name: "Paste", steps: chord("V") },
  };
  const settings: Settings = { language: "en", autostart: false, sound: true, modelLight: { mode: "cycle", hue: 200 } };
  let task: (event: TaskEvent) => void = () => {};
  const flash = previewFlash();
  return {
    state: async () => ({
      config,
      notices: [],
      settings: { ...settings },
      device: await flash.device(),
      macos: false,
      cli: "C:\\Program Files\\StackKey\\stackkey-cli.exe",
    }),
    save: async (key, value) => {
      config[key] = value;
    },
    run: async (key) => {
      task({ status: "started", key });
      const scripts = config[key].steps
        .filter((step) => step.type === "runScript")
        .map(() => ({ stdout: "Sample output. A browser does not run scripts.\n", stderr: "", cut: false }));
      setTimeout(() => task({ status: "done", key, scripts }), 300);
    },
    stop: async () => {},
    pickPath: async () => "C:\\Program Files\\Example\\example.exe",
    changeSettings: async (change) => void Object.assign(settings, change),
    ...previewLights(),
    takeSetupRequest: async () => false,
    openFirmwareFolder: async () => {},
    flash,
    // `npm run dev` with ?proposal in the address shows the approval dialog.
    proposals: async () =>
      new URLSearchParams(location.search).has("proposal") ? [SAMPLE_PROPOSAL] : [],
    answer: async () => history.replaceState(null, "", location.pathname),
    onShown: async () => {},
    onSettings: async () => {},
    onKey: async () => {},
    onTask: async (handler) => {
      task = handler;
    },
  };
}

export const api: Api = isTauri() ? desktop : preview();
