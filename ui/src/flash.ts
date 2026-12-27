import { h } from "./dom";
import { t } from "./language";
import { MODELS, type Device, type FlashEvent, type FlashJob, type FlashProblem, type Model } from "./types";

/** The connection to the app. */
export interface Flash {
  start(job: FlashJob): Promise<void>;
  /** Stops a flash that did not start to write. */
  cancel(): Promise<void>;
  /** Calls `handler` for each event. Returns a function that ends this. */
  subscribe(handler: (event: FlashEvent) => void): Promise<() => void>;
  /** Returns the keyboard that is connected now. */
  device(): Promise<Device | null>;
}

/** In the state "writing", the keyboard has no complete firmware. */
export type PanelState = "idle" | "busy" | "writing";

/**
 * After these problems, the bootloader that is connected is The Key: the user confirms
 * it with the button, or the app already saw the keyboard start its bootloader.
 */
const SURE: FlashProblem[] = ["unconfirmed", "permission", "driver", "interrupted"];

/** The part of the setup window that writes the firmware to the keyboard. */
export class FlashPanel {
  readonly element = h("section", { className: "flash", aria: { live: "polite" } });
  private job: FlashJob | null = null;
  private state: PanelState = "idle";
  private readonly subscription: Promise<() => void>;

  constructor(
    private device: Device | null,
    private readonly flash: Flash,
    private readonly changed: (state: PanelState) => void,
  ) {
    this.subscription = flash.subscribe((event) => this.receive(event));
    this.showStart();
  }

  /** Ends the connection to the app. A flash that waits for the user stops. */
  dispose(): void {
    if (this.state === "busy") void this.flash.cancel();
    void this.subscription.then((end) => end());
  }

  private show(state: PanelState, ...content: (Node | string | false)[]): void {
    this.state = state;
    this.element.replaceChildren(...content.filter((part) => part !== false));
    this.changed(state);
  }

  private showStart(): void {
    const known = this.device?.model ?? null;
    if (this.device?.layout === "stackkey" && known) {
      const install = () => this.start({ model: known, layout: "stackkey", confirmed: false });
      this.show(
        "idle",
        h("p", {}, t(this.device.outdated ? "flash.outdated" : "flash.installed")),
        !this.device.outdated && h("p", {}, t("flash.lights")),
        !this.device.outdated && h("p", {}, t("flash.alone")),
        actions(
          button("flash.factory", () => this.start({ model: known, layout: "factory", confirmed: false })),
          this.device.outdated ? button("flash.update", install, "primary") : button("flash.again", install),
        ),
      );
      return;
    }
    let model = known;
    const install = button(
      "flash.install",
      () => model && this.start({ model, layout: "stackkey", confirmed: false }),
      "primary",
    );
    install.disabled = !model;
    const choose = (value: Model) => {
      model = value;
      install.disabled = false;
    };
    this.show(
      "idle",
      h("p", {}, t("flash.intro")),
      !known && models(choose),
      actions(install),
    );
  }

  private async start(job: FlashJob): Promise<void> {
    this.job = job;
    this.show("busy", h("p", {}, t("flash.preparing")));
    try {
      // An early event must not be lost.
      await this.subscription;
      await this.flash.start(job);
    } catch (error) {
      this.showProblem(String(error), "");
    }
  }

  private receive(event: FlashEvent): void {
    // The panel shows only the flash that it started.
    if (!this.job) return;
    switch (event.stage) {
      case "preparing":
      case "permission":
        return this.show("busy", h("p", {}, t(`flash.${event.stage}`)));
      case "waiting":
        return this.show(
          "busy",
          h("p", {}, t("flash.waiting")),
          h("ol", {}, h("li", {}, t("flash.step1")), h("li", {}, t("flash.step2")), h("li", {}, t("flash.step3"))),
          h("p", {}, t("flash.resetButton")),
          actions(button("flash.cancel", () => this.flash.cancel())),
        );
      case "erasing":
        return this.showProgress(0);
      case "writing":
        return this.showProgress(event.percent * 0.7);
      case "checking":
        return this.showProgress(70 + event.percent * 0.3);
      case "starting":
        return this.showProgress(100);
      case "done":
        return void this.showDone(this.job);
      case "failed":
        return this.showFailure(this.job, event);
    }
  }

  private showProgress(value: number): void {
    const bar = this.element.querySelector("progress");
    if (bar) {
      bar.value = value;
      return;
    }
    this.show(
      "writing",
      h("p", {}, t("flash.writing")),
      h("progress", { max: 100, value, aria: { label: t("flash.progress") } }),
    );
  }

  private async showDone({ layout }: FlashJob): Promise<void> {
    this.job = null;
    this.device = await this.flash.device().catch(() => this.device);
    this.show(
      "busy",
      h("p", { className: "status" }, t(layout === "stackkey" ? "flash.done" : "flash.doneFactory")),
      actions(button("flash.close", () => this.showStart(), "primary")),
    );
  }

  private showFailure(job: FlashJob, { reason, detail }: Extract<FlashEvent, { stage: "failed" }>): void {
    if (reason === "cancelled") {
      this.job = null;
      this.showStart();
      return;
    }
    this.showProblem(
      t(`flash.failed.${reason}`),
      detail,
      { ...job, confirmed: SURE.includes(reason) },
      reason === "unconfirmed",
    );
  }

  private showProblem(text: string, detail: string, job = this.job!, question = false): void {
    this.job = null;
    this.show(
      "busy",
      h("p", { className: question ? "" : "status failed" }, text),
      detail !== "" && h("p", {}, h("code", {}, detail)),
      actions(
        button("flash.back", () => this.showStart()),
        button(question ? "flash.confirm" : "flash.retry", () => this.start(job), "primary"),
      ),
    );
  }
}

/** The keyboard cannot tell its version. Thus the user selects it. */
function models(choose: (model: Model) => void): HTMLElement {
  const choice = (model: Model) => {
    const input = h("input", { type: "radio", name: "model", value: model });
    input.onchange = () => choose(model);
    return h("label", {}, input, h("span", {}, t(`flash.model.${model}`)));
  };
  return h("fieldset", {}, h("legend", {}, t("flash.model")), ...MODELS.map(choice));
}

type ButtonText = `flash.${"install" | "update" | "again" | "factory" | "cancel" | "close" | "back" | "retry" | "confirm"}`;

function button(text: ButtonText, action: () => unknown, className = ""): HTMLButtonElement {
  const element = h("button", { type: "button", className }, t(text));
  element.onclick = () => void action();
  return element;
}

const actions = (...buttons: HTMLButtonElement[]) => h("div", { className: "actions" }, ...buttons);
