import { chordFromEvent, chordLabels } from "./capture";
import { h } from "./dom";
import { t } from "./language";
import { MEDIA_KEYS, needsFocus, NEW_STEP, scriptLanguages, STEP_TYPES, type StepType } from "./steps";
import type { MediaKey, PadKey, ScriptLanguage, ScriptReport, Step, Task } from "./types";

/** Time in which the user can click a different window before a test. */
const HEAD_START = 2500;
/** Most tasks end sooner. Then the "Stop" button does not appear. */
const STOP_DELAY = 400;

interface Handlers {
  save(key: PadKey, task: Task): Promise<void>;
  run(key: PadKey): void;
  /** Stops the task that runs now. */
  stop(): void;
  pickPath(): Promise<string | null>;
  close(): void;
  /** There is a new draft, or a draft is gone. */
  changed(): void;
}

/** The panel for the task of one key. */
export class Editor {
  readonly element = h("aside", { className: "panel", inert: true });
  readonly #handlers: Handlers;
  readonly #macos: boolean;
  /** Changes that are not saved, for each key. They stay when the key changes. */
  readonly #drafts = new Map<PadKey, Task>();
  /** What the scripts of each key wrote in the last run. */
  readonly #reports = new Map<PadKey, ScriptReport[]>();
  #saved!: Task;
  #key: PadKey | null = null;
  /** A task runs, and the user can stop it. */
  #running = false;
  #stopTimer = 0;
  /** A test waits for its start. */
  #waiting = false;
  #status = h("p", { className: "status", role: "status" });
  #save = h("button", { className: "primary", type: "submit" });
  #test = h("button", { type: "button" });

  constructor(macos: boolean, handlers: Handlers) {
    this.#macos = macos;
    this.#handlers = handlers;
    this.#test.onclick = () => (this.#running ? this.#handlers.stop() : void this.#runTest());
  }

  get key(): PadKey | null {
    return this.#key;
  }

  open(key: PadKey, saved: Task): void {
    this.#key = key;
    this.#saved = saved;
    this.element.inert = false;
    this.element.classList.add("open");
    this.#say("");
    this.#render();
  }

  /** Shows the texts again after the language changed. */
  translate(): void {
    if (!this.#key) return;
    this.#say("");
    this.#render();
  }

  close(): void {
    this.#key = null;
    this.element.inert = true;
    this.element.classList.remove("open");
  }

  hasDraft(key: PadKey): boolean {
    return this.#drafts.has(key);
  }

  /** Removes the changes that are not saved and the output of the old task. Does not draw the panel again. */
  discardDraft(key: PadKey): void {
    this.#drafts.delete(key);
    this.#reports.delete(key);
  }

  /** Call this when a task starts, also after a press on the real key. */
  taskStarted(): void {
    clearTimeout(this.#stopTimer);
    this.#stopTimer = window.setTimeout(() => this.#setRunning(true), STOP_DELAY);
  }

  taskEnded(key: PadKey, scripts: ScriptReport[]): void {
    clearTimeout(this.#stopTimer);
    this.#reports.set(key, scripts);
    this.#setRunning(false);
    if (this.#key !== key) return;
    this.#showReports();
    this.element.querySelector(".report:not(:empty)")?.scrollIntoView({ block: "nearest" });
  }

  #setRunning(running: boolean): void {
    this.#running = running;
    if (this.#key) this.#refreshButtons();
  }

  get #task(): Task {
    return this.#drafts.get(this.#key!) ?? this.#saved;
  }

  /** Changes the draft. Removes it if it is equal to the saved task. */
  #edit(change: (task: Task) => void, redraw = true): void {
    const task = structuredClone(this.#task);
    change(task);
    if (JSON.stringify(task) === JSON.stringify(this.#saved)) this.#drafts.delete(this.#key!);
    else this.#drafts.set(this.#key!, task);
    this.#say("");
    // The reports belong to positions, and this change can move the steps.
    if (redraw) this.#reports.delete(this.#key!);
    if (redraw) this.#render();
    else this.#refreshButtons();
  }

  #refreshButtons(): void {
    const dirty = this.hasDraft(this.#key!);
    this.#save.disabled = !dirty;
    this.#test.disabled = !this.#running && (this.#waiting || this.#task.steps.length === 0);
    this.#test.textContent = t(this.#running ? "editor.stop" : dirty ? "editor.saveAndTest" : "editor.test");
    this.#handlers.changed();
  }

  #say(text: string, failed = false): void {
    this.#status.textContent = text;
    this.#status.classList.toggle("failed", failed);
  }

  #render(): void {
    const key = this.#key!;
    const { name, steps } = this.#task;
    this.#save.textContent = t("editor.save");
    const scroll = this.element.querySelector(".steps")?.scrollTop ?? 0;

    const close = h("button", { type: "button", className: "icon", aria: { label: t("editor.close") } }, "×");
    close.onclick = () => this.#handlers.close();

    const nameInput = h("input", { value: name, maxLength: 40, id: "task-name", autocomplete: "off" });
    nameInput.oninput = () => this.#edit((task) => (task.name = nameInput.value), false);

    const list = h("ol", { className: "steps" }, ...steps.map((step, i) => this.#row(step, i, steps.length)));

    const adder = h(
      "select",
      { className: "adder", aria: { label: t("editor.add") }, disabled: steps.length >= 20 },
      h("option", { value: "" }, `+ ${t("editor.add")}`),
      ...STEP_TYPES.map((type) => h("option", { value: type }, t(`step.${type}`))),
    );
    adder.onchange = () => {
      const type = adder.value as StepType;
      this.#edit((task) => task.steps.push(NEW_STEP[type](this.#macos)));
      const row = this.element.querySelector(".steps > li:last-child");
      row?.scrollIntoView({ block: "nearest" });
      row?.querySelector<HTMLElement>("input, textarea, select, .chord, .pick")?.focus();
    };

    const form = h(
      "form",
      { noValidate: true },
      h("header", {}, h("h2", {}, key === "logo" ? t("editor.titleLogo") : t("editor.titleKey", { key: key.toUpperCase() })), close),
      h("label", { htmlFor: "task-name" }, t("editor.name")),
      nameInput,
      h("h3", {}, t("editor.steps")),
      steps.length > 0 ? list : h("p", { className: "empty" }, t("editor.empty")),
      adder,
      h("footer", {}, this.#status, h("div", { className: "actions" }, this.#test, this.#save)),
    );
    form.onsubmit = (e) => {
      e.preventDefault();
      void this.#submit(key);
    };
    this.element.replaceChildren(form);
    this.#showReports();
    list.scrollTop = scroll;
    this.#refreshButtons();
  }

  /** Saves the draft. Returns `true` if the panel shows the saved task. */
  async #submit(key: PadKey): Promise<boolean> {
    const task = this.#drafts.get(key);
    if (!task) return false;
    this.#save.disabled = true;
    try {
      await this.#handlers.save(key, task);
      // The user can type while the app writes the file. Keep these changes.
      if (this.#drafts.get(key) === task) this.#drafts.delete(key);
      if (this.#key !== key) return false;
      this.#saved = task;
      this.#say(t("editor.saved"));
    } catch (error) {
      if (this.#key === key) this.#say(String(error), true);
      if (this.#key) this.#refreshButtons();
      return false;
    }
    this.#refreshButtons();
    return true;
  }

  /** The app runs only saved tasks. Thus this function saves a draft first. */
  async #runTest(): Promise<void> {
    const key = this.#key!;
    if (this.hasDraft(key) && !(await this.#submit(key))) return;
    if (!needsFocus(this.#saved.steps)) {
      this.#handlers.run(key);
      return;
    }
    this.#waiting = true;
    this.#refreshButtons();
    this.#say(t("editor.testCountdown"));
    setTimeout(() => {
      this.#waiting = false;
      this.#handlers.run(key);
      if (!this.#key) return;
      this.#say("");
      this.#refreshButtons();
    }, HEAD_START);
  }

  #row(step: Step, index: number, count: number): HTMLLIElement {
    const button = (label: string, text: string, disabled: boolean, edit: (task: Task) => void) => {
      const b = h("button", { type: "button", className: "icon", disabled, title: label, aria: { label: t("editor.stepAction", { number: index + 1, action: label }) } }, text);
      b.onclick = () => this.#edit(edit);
      return b;
    };
    const move = (by: number) => (task: Task) => task.steps.splice(index + by, 0, ...task.steps.splice(index, 1));
    return h(
      "li",
      {},
      h(
        "div",
        { className: "step-head" },
        h("span", {}, t(`step.${step.type}`)),
        count > 1 && button(t("editor.moveUp"), "↑", index === 0, move(-1)),
        count > 1 && button(t("editor.moveDown"), "↓", index === count - 1, move(1)),
        button(t("editor.delete"), "×", false, (task) => void task.steps.splice(index, 1)),
      ),
      this.#fields(step, index),
    );
  }

  /** Replaces one step. Does not draw the panel again, because the text cursor moves then. */
  #set(index: number, step: Step, redraw = false): void {
    this.#edit((task) => (task.steps[index] = step), redraw);
  }

  #fields(step: Step, index: number): HTMLElement {
    switch (step.type) {
      case "shortcut":
        return this.#chordField(step, index);
      case "typeText": {
        const area = h("textarea", { value: step.text, rows: 3, placeholder: t("field.text"), aria: { label: t("field.text") } });
        area.oninput = () => this.#set(index, { ...step, text: area.value });
        return h("div", {}, area, h("small", {}, t("field.textWarning")));
      }
      case "openUrl": {
        const input = h("input", { type: "url", value: step.url, spellcheck: false, aria: { label: t("field.url") } });
        input.oninput = () => this.#set(index, { ...step, url: input.value.trim() });
        return input;
      }
      case "openPath":
        return this.#pathField(step.path, (path) => this.#set(index, { ...step, path }, true));
      case "runProgram": {
        const args = h("textarea", {
          value: step.args.join("\n"), rows: 2, spellcheck: false,
          placeholder: t("field.arguments"), aria: { label: t("field.arguments") },
        });
        const parse = () => args.value.split("\n").filter((line) => line !== "");
        args.oninput = () => this.#set(index, { ...step, args: parse() });
        const path = this.#pathField(step.program, (program) => this.#set(index, { ...step, program, args: parse() }, true));
        return h("div", { className: "stack" }, path, args);
      }
      case "runScript":
        return this.#scriptFields(step, index);
      case "media": {
        const select = h("select", { aria: { label: t("field.media") } }, ...MEDIA_KEYS.map((key) => h("option", { value: key }, t(`media.${key}`))));
        select.value = step.key;
        select.onchange = () => this.#set(index, { ...step, key: select.value as MediaKey });
        return select;
      }
      case "wait": {
        const input = h("input", { type: "number", min: "0", max: "60", step: "0.1", value: String(step.ms / 1000), aria: { label: t("field.seconds") } });
        input.oninput = () => {
          const seconds = input.valueAsNumber;
          if (seconds >= 0) this.#set(index, { ...step, ms: Math.round(seconds * 1000) });
        };
        return h("div", { className: "inline" }, input, t("field.seconds"));
      }
    }
  }

  #scriptFields(step: Extract<Step, { type: "runScript" }>, index: number): HTMLElement {
    const change = (values: Partial<typeof step>) => {
      step = { ...step, ...values };
      this.#set(index, step);
    };
    const languages = scriptLanguages(this.#macos);
    // The settings can come from a different system.
    if (!languages.includes(step.language)) languages.push(step.language);
    const language = h("select", { aria: { label: t("field.scriptLanguage") } }, ...languages.map((name) => h("option", { value: name }, t(`script.${name}`))));
    language.value = step.language;
    language.onchange = () => change({ language: language.value as ScriptLanguage });

    const source = h("textarea", {
      className: "source", value: step.source, rows: 8, wrap: "off", spellcheck: false, autocapitalize: "off",
      placeholder: t("field.script"), aria: { label: t("field.script") },
    });
    source.oninput = () => change({ source: source.value });
    source.onkeydown = (event) => {
      // Shift+Tab goes to the previous field. Thus the keyboard is not caught here.
      if (event.key !== "Tab" || event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) return;
      event.preventDefault();
      source.setRangeText("    ", source.selectionStart, source.selectionEnd, "end");
      change({ source: source.value });
    };

    const limit = h("input", { type: "number", min: "1", max: "600", step: "1", value: String(step.timeoutSeconds), aria: { label: t("field.scriptLimit") } });
    limit.oninput = () => {
      if (limit.valueAsNumber >= 0) change({ timeoutSeconds: Math.round(limit.valueAsNumber) });
    };
    return h(
      "div",
      { className: "stack script" },
      language,
      source,
      h("div", { className: "report" }),
      h("div", { className: "inline" }, t("field.scriptLimit"), limit, t("field.seconds")),
      h("small", {}, t("field.scriptWarning")),
    );
  }

  /** Shows the output of the last run below each script. */
  #showReports(): void {
    const reports = this.#reports.get(this.#key!) ?? [];
    this.element.querySelectorAll(".report").forEach((place, i) => {
      const report = reports[i];
      if (!report) return place.replaceChildren();
      const { stdout, stderr, cut } = report;
      const output = h(
        "pre",
        { tabIndex: 0, aria: { label: t("script.output") } },
        stdout,
        stderr !== "" && h("span", { className: "failed" }, stderr),
      );
      place.replaceChildren(
        h("small", {}, t(stdout || stderr ? "script.output" : "script.noOutput")),
        ...(stdout || stderr ? [output] : []),
        ...(cut ? [h("small", {}, t("script.cut"))] : []),
      );
      output.scrollTop = output.scrollHeight;
    });
  }

  #pathField(path: string, set: (path: string) => void): HTMLElement {
    const button = h("button", { type: "button", className: "pick", title: path }, path.split(/[\\/]/).pop() || t("field.pick"));
    button.onclick = async () => {
      const key = this.#key;
      const picked = await this.#handlers.pickPath();
      // The user can select a different key while the dialog is open.
      if (picked && this.#key === key) set(picked);
    };
    return button;
  }

  #chordField(step: Extract<Step, { type: "shortcut" }>, index: number): HTMLElement {
    const idle = () => chordLabels(step.chord, this.#macos).map((label) => h("kbd", {}, label));
    const button = h("button", { type: "button", className: "chord", title: t("field.chordHint") }, ...idle());
    let listening = false;
    const stop = () => {
      listening = false;
      button.classList.remove("listening");
      button.replaceChildren(...idle());
    };
    button.onclick = () => {
      if (listening) return;
      listening = true;
      button.classList.add("listening");
      button.replaceChildren(t("field.chordListening"));
    };
    button.onblur = stop;
    button.onkeydown = (event) => {
      if (!listening) return;
      event.preventDefault();
      event.stopPropagation();
      const chord = chordFromEvent(event, this.#macos);
      if (!chord) return;
      step = { ...step, chord };
      this.#set(index, step);
      stop();
    };
    // Enter and Space click a button when the user releases them. Prevent this here.
    button.onkeyup = (event) => event.preventDefault();
    return button;
  }
}
