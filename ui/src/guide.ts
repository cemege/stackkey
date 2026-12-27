import { h } from "./dom";
import { FlashPanel, type Flash } from "./flash";
import { t, withNodes } from "./language";
import type { Device } from "./types";

interface Options {
  device: Device | null;
  flash: Flash;
  autostart: boolean;
  setAutostart(enabled: boolean): Promise<void>;
  openFirmwareFolder(): Promise<void>;
  /** The path of the command line for AI agents. */
  cli: string | null;
}

/** Shows the setup of the keyboard and the other settings. */
export function openGuide(options: Options): void {
  const problem = h("p", { className: "status failed", role: "status" });
  const attempt = (action: () => Promise<void>) =>
    action().then(
      () => (problem.textContent = ""),
      (error: unknown) => (problem.textContent = String(error)),
    );

  const folder = h("button", { type: "button" }, t("guide.openFolder"));
  folder.onclick = () => attempt(options.openFirmwareFolder);

  const autostart = h("input", { type: "checkbox", id: "autostart", checked: options.autostart });
  autostart.onchange = () =>
    attempt(() =>
      options.setAutostart(autostart.checked).catch((error: unknown) => {
        autostart.checked = !autostart.checked;
        throw error;
      }),
    );

  const close = h("button", { type: "button", className: "icon", aria: { label: t("guide.close") } }, "×");
  const others = h(
    "div",
    {},
    h(
      "details",
      {},
      h("summary", {}, t("guide.manual")),
      h("p", {}, ...withNodes("guide.manualSteps", { link: h("code", {}, "github.com/qmk/qmk_toolbox/releases") })),
      folder,
    ),
    problem,
    h("div", { className: "setting" }, h("label", { htmlFor: "autostart" }, t("guide.autostart")), autostart),
    options.cli !== null && agentHelp(options.cli),
  );
  const panel = new FlashPanel(options.device, options.flash, (state) => {
    others.hidden = state !== "idle";
    // Without a complete firmware, the keyboard does not operate. Thus the user
    // must see the end of the flash.
    close.disabled = state === "writing";
  });
  const dialog = h(
    "dialog",
    { className: "guide" },
    h("header", {}, h("h2", {}, t("guide.title")), close),
    panel.element,
    others,
  );
  const leave = () => {
    if (!close.disabled) dialog.close();
  };
  close.onclick = leave;
  dialog.onclick = (e) => {
    // A handler that returns `false` blocks the click, for example on a checkbox.
    if (e.target === dialog) leave();
  };
  dialog.oncancel = (e) => {
    if (close.disabled) e.preventDefault();
  };
  dialog.onclose = () => {
    panel.dispose();
    dialog.remove();
  };
  document.body.append(dialog);
  dialog.showModal();
}

/** The text that the user gives to an AI agent. */
function agentHelp(cli: string): HTMLElement {
  const text = h("textarea", { readOnly: true, rows: 3, value: t("agent.prompt", { path: cli }), aria: { label: t("agent.title") } });
  const copy = h("button", { type: "button" }, t("agent.copy"));
  copy.onclick = () => {
    // If the clipboard is not available, the user can copy the selected text.
    text.select();
    navigator.clipboard?.writeText(text.value).then(
      () => (copy.textContent = t("agent.copied")),
      () => {},
    );
  };
  return h("section", { className: "stack" }, h("h3", {}, t("agent.title")), h("p", {}, t("agent.intro")), text, copy);
}
