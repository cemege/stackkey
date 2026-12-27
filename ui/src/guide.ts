import { h } from "./dom";
import { t, withNodes } from "./language";
import type { Device } from "./types";

interface Options {
  device: Device | null;
  autostart: boolean;
  setAutostart(enabled: boolean): Promise<void>;
  openFirmwareFolder(): Promise<void>;
}

/** Shows the instructions for the keyboard setup. */
export function openGuide(options: Options): void {
  const problem = h("p", { className: "status failed", role: "status" });
  const attempt = (action: () => Promise<void>) =>
    action().then(
      () => (problem.textContent = ""),
      (error: unknown) => (problem.textContent = String(error)),
    );

  const folder = h("button", { type: "button", className: "primary" }, t("guide.openFolder"));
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
  const intro =
    options.device === "v1" || options.device === "v2"
      ? t("guide.done")
      : t("guide.intro");

  const dialog = h(
    "dialog",
    { className: "guide" },
    h("header", {}, h("h2", {}, t("guide.title")), close),
    h("p", {}, intro),
    h(
      "ol",
      {},
      h("li", {}, ...withNodes("guide.step1", { link: h("code", {}, "github.com/qmk/qmk_toolbox/releases") })),
      h("li", {}, ...withNodes("guide.step2", { file: h("code", {}, "thekey_v2_stackkey.hex") })),
      h("li", {}, t("guide.step3")),
      h("li", {}, t("guide.step4")),
      h("li", {}, t("guide.step5")),
    ),
    folder,
    problem,
    h("div", { className: "setting" }, h("label", { htmlFor: "autostart" }, t("guide.autostart")), autostart),
  );
  close.onclick = () => dialog.close();
  dialog.onclick = (e) => e.target === dialog && dialog.close();
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
}
