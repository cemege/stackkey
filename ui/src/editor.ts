import { chordFromEvent, chordLabels } from "./capture";
import { h } from "./dom";
import { KINDS, MEDIA, needsFocus, type StepType } from "./steps";
import type { MediaKey, PadKey, Step, Task } from "./types";

const TITLES: Record<PadKey, string> = {
  logo: "Stack Overflow tuşu",
  c: "C tuşu",
  v: "V tuşu",
};
/** Time to click into another window before a tested shortcut is pressed. */
const HEAD_START = 2500;

interface Handlers {
  save(key: PadKey, task: Task): Promise<void>;
  run(key: PadKey): void;
  pickPath(): Promise<string | null>;
  close(): void;
  /** A draft was started, saved or undone. */
  changed(): void;
}

/** The panel in which one key's task is edited. */
export class Editor {
  readonly element = h("aside", { className: "panel", inert: true });
  readonly #handlers: Handlers;
  readonly #macos: boolean;
  /** Unsaved work per key, so switching keys never loses anything. */
  readonly #drafts = new Map<PadKey, Task>();
  #saved!: Task;
  #key: PadKey | null = null;
  #status = h("p", { className: "status", role: "status" });
  #save = h("button", { className: "primary", type: "submit" }, "Kaydet");
  #test = h("button", { type: "button" }, "Dene");

  constructor(macos: boolean, handlers: Handlers) {
    this.#macos = macos;
    this.#handlers = handlers;
    this.#test.onclick = () => this.#runTest();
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

  close(): void {
    this.#key = null;
    this.element.inert = true;
    this.element.classList.remove("open");
  }

  hasDraft(key: PadKey): boolean {
    return this.#drafts.has(key);
  }

  get #task(): Task {
    return this.#drafts.get(this.#key!) ?? this.#saved;
  }

  /** Applies an edit to the draft; the draft disappears once it matches. */
  #edit(change: (task: Task) => void, redraw = true): void {
    const task = structuredClone(this.#task);
    change(task);
    if (JSON.stringify(task) === JSON.stringify(this.#saved)) this.#drafts.delete(this.#key!);
    else this.#drafts.set(this.#key!, task);
    this.#say("");
    if (redraw) this.#render();
    else this.#refreshButtons();
  }

  #refreshButtons(): void {
    const dirty = this.hasDraft(this.#key!);
    this.#save.disabled = !dirty;
    this.#test.disabled = dirty || this.#saved.steps.length === 0;
    this.#test.title = dirty ? "Önce kaydet" : "";
    this.#handlers.changed();
  }

  #say(text: string, failed = false): void {
    this.#status.textContent = text;
    this.#status.classList.toggle("failed", failed);
  }

  #render(): void {
    const key = this.#key!;
    const { name, steps } = this.#task;
    const scroll = this.element.querySelector(".steps")?.scrollTop ?? 0;

    const close = h("button", { type: "button", className: "icon", aria: { label: "Paneli kapat" } }, "×");
    close.onclick = () => this.#handlers.close();

    const nameInput = h("input", { value: name, maxLength: 40, id: "task-name", autocomplete: "off" });
    nameInput.oninput = () => this.#edit((t) => (t.name = nameInput.value), false);

    const list = h("ol", { className: "steps" }, ...steps.map((step, i) => this.#row(step, i, steps.length)));

    const adder = h(
      "select",
      { className: "adder", aria: { label: "Adım ekle" }, disabled: steps.length >= 20 },
      h("option", { value: "" }, "+ Adım ekle"),
      ...Object.entries(KINDS).map(([value, kind]) => h("option", { value }, kind.label)),
    );
    adder.onchange = () => {
      const type = adder.value as StepType;
      this.#edit((t) => t.steps.push(KINDS[type].create()));
      const row = this.element.querySelector(".steps > li:last-child");
      row?.scrollIntoView({ block: "nearest" });
      row?.querySelector<HTMLElement>("input, textarea, select, .chord, .pick")?.focus();
    };

    const form = h(
      "form",
      { noValidate: true },
      h("header", {}, h("h2", {}, TITLES[key]), close),
      h("label", { htmlFor: "task-name" }, "Görev adı"),
      nameInput,
      h("h3", {}, "Basınca sırayla"),
      steps.length > 0 ? list : h("p", { className: "empty" }, "Bu tuş şu an hiçbir şey yapmıyor. Aşağıdan bir adım ekle."),
      adder,
      h("footer", {}, this.#status, h("div", { className: "actions" }, this.#test, this.#save)),
    );
    form.onsubmit = (e) => {
      e.preventDefault();
      void this.#submit(key);
    };
    this.element.replaceChildren(form);
    list.scrollTop = scroll;
    this.#refreshButtons();
  }

  async #submit(key: PadKey): Promise<void> {
    const task = this.#drafts.get(key);
    if (!task) return;
    this.#save.disabled = true;
    try {
      await this.#handlers.save(key, task);
      // Typing goes on while the file is written; keep what came after.
      if (this.#drafts.get(key) === task) this.#drafts.delete(key);
      if (this.#key !== key) return;
      this.#saved = task;
      this.#say("Kaydedildi.");
    } catch (error) {
      if (this.#key === key) this.#say(String(error), true);
    }
    if (this.#key) this.#refreshButtons();
  }

  #runTest(): void {
    const key = this.#key!;
    if (!needsFocus(this.#saved.steps)) {
      this.#handlers.run(key);
      return;
    }
    this.#test.disabled = true;
    this.#say("Denemek istediğin pencereye tıkla, 2 saniye sonra basılacak.");
    setTimeout(() => {
      this.#handlers.run(key);
      if (!this.#key) return;
      this.#say("");
      this.#refreshButtons();
    }, HEAD_START);
  }

  #row(step: Step, index: number, count: number): HTMLLIElement {
    const button = (label: string, text: string, disabled: boolean, edit: (t: Task) => void) => {
      const b = h("button", { type: "button", className: "icon", disabled, title: label, aria: { label: `${index + 1}. adım: ${label}` } }, text);
      b.onclick = () => this.#edit(edit);
      return b;
    };
    const move = (by: number) => (t: Task) => t.steps.splice(index + by, 0, ...t.steps.splice(index, 1));
    return h(
      "li",
      {},
      h(
        "div",
        { className: "step-head" },
        h("span", {}, KINDS[step.type].label),
        count > 1 && button("yukarı taşı", "↑", index === 0, move(-1)),
        count > 1 && button("aşağı taşı", "↓", index === count - 1, move(1)),
        button("sil", "×", false, (t) => void t.steps.splice(index, 1)),
      ),
      this.#fields(step, index),
    );
  }

  /** Replaces one step without redrawing, so the caret stays where it is. */
  #set(index: number, step: Step, redraw = false): void {
    this.#edit((t) => (t.steps[index] = step), redraw);
  }

  #fields(step: Step, index: number): HTMLElement {
    switch (step.type) {
      case "shortcut":
        return this.#chordField(step, index);
      case "typeText": {
        const area = h("textarea", { value: step.text, rows: 3, placeholder: "Yazılacak metin", aria: { label: "Yazılacak metin" } });
        area.oninput = () => this.#set(index, { ...step, text: area.value });
        return h("div", {}, area, h("small", {}, "Şifre yazma: metin bu bilgisayarda açık olarak saklanır."));
      }
      case "openUrl": {
        const input = h("input", { type: "url", value: step.url, spellcheck: false, aria: { label: "Web adresi" } });
        input.oninput = () => this.#set(index, { ...step, url: input.value.trim() });
        return input;
      }
      case "openPath":
        return this.#pathField(step.path, (path) => this.#set(index, { ...step, path }, true));
      case "runProgram": {
        const args = h("textarea", {
          value: step.args.join("\n"), rows: 2, spellcheck: false,
          placeholder: "Her satıra bir parametre", aria: { label: "Parametreler, her satıra bir tane" },
        });
        const parse = () => args.value.split("\n").filter((line) => line !== "");
        args.oninput = () => this.#set(index, { ...step, args: parse() });
        const path = this.#pathField(step.program, (program) => this.#set(index, { ...step, program, args: parse() }, true));
        return h("div", { className: "stack" }, path, args);
      }
      case "media": {
        const select = h("select", { aria: { label: "Medya tuşu" } }, ...Object.entries(MEDIA).map(([value, label]) => h("option", { value }, label)));
        select.value = step.key;
        select.onchange = () => this.#set(index, { ...step, key: select.value as MediaKey });
        return select;
      }
      case "wait": {
        const input = h("input", { type: "number", min: "0", max: "60", step: "0.1", value: String(step.ms / 1000), aria: { label: "Saniye" } });
        input.oninput = () => {
          const seconds = input.valueAsNumber;
          if (seconds >= 0) this.#set(index, { ...step, ms: Math.round(seconds * 1000) });
        };
        return h("div", { className: "inline" }, input, "saniye");
      }
    }
  }

  #pathField(path: string, set: (path: string) => void): HTMLElement {
    const button = h("button", { type: "button", className: "pick", title: path }, path.split(/[\\/]/).pop() || "Dosya seç…");
    button.onclick = async () => {
      const key = this.#key;
      const picked = await this.#handlers.pickPath();
      // The dialog may stay open while another key is selected.
      if (picked && this.#key === key) set(picked);
    };
    return button;
  }

  #chordField(step: Extract<Step, { type: "shortcut" }>, index: number): HTMLElement {
    const idle = () => chordLabels(step.chord, this.#macos).map((label) => h("kbd", {}, label));
    const button = h("button", { type: "button", className: "chord", title: "Değiştirmek için tıkla" }, ...idle());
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
      button.replaceChildren("Kısayola şimdi bas…");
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
    // Enter and Space click a button on key up; not while they are being recorded.
    button.onkeyup = (event) => event.preventDefault();
    return button;
  }
}
