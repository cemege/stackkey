import { h } from "./dom";
import type { Device } from "./types";

interface Options {
  device: Device | null;
  autostart: boolean;
  setAutostart(enabled: boolean): Promise<void>;
  openFirmwareFolder(): Promise<void>;
}

/** One-time keyboard setup and the few app settings. */
export function openGuide(options: Options): void {
  const problem = h("p", { className: "status failed", role: "status" });
  const attempt = (action: () => Promise<void>) =>
    action().then(
      () => (problem.textContent = ""),
      (error: unknown) => (problem.textContent = String(error)),
    );

  const folder = h("button", { type: "button", className: "primary" }, "Yazılım klasörünü aç");
  folder.onclick = () => attempt(options.openFirmwareFolder);

  const autostart = h("input", { type: "checkbox", id: "autostart", checked: options.autostart });
  autostart.onchange = () =>
    attempt(() =>
      options.setAutostart(autostart.checked).catch((error: unknown) => {
        autostart.checked = !autostart.checked;
        throw error;
      }),
    );

  const close = h("button", { type: "button", className: "icon", aria: { label: "Kapat" } }, "×");
  const intro =
    options.device === "v1" || options.device === "v2"
      ? "Klavyen yeni yazılımı çalıştırıyor. Bir tuşa basınca modelde de basılıyorsa kurulum tamam."
      : "Klavye fabrikadan Ctrl, C ve V gönderecek şekilde çıkıyor. Görev atamak için içine bir kez küçük bir yazılım yüklemen gerekiyor. İstediğinde fabrika tuşlarına dönebilirsin.";

  const dialog = h(
    "dialog",
    { className: "guide" },
    h("header", {}, h("h2", {}, "Klavye kurulumu"), close),
    h("p", {}, intro),
    h(
      "ol",
      {},
      h("li", {}, "QMK Toolbox'ı kur ve aç: ", h("code", {}, "github.com/qmk/qmk_toolbox/releases")),
      h("li", {}, "Aşağıdan yazılım klasörünü aç, Toolbox'ta ", h("code", {}, "thekey_v2_stackkey.hex"), " dosyasını seç. Siyah metal kasalı V1 için adı v1 olanı kullan."),
      h("li", {}, "Klavyenin kablosunu çıkar. Stack Overflow tuşunu basılı tutarak geri tak. Işıklar yanmıyorsa doğru yerdesin."),
      h("li", {}, "Olmazsa klavye takılıyken altındaki küçük delikten bir ataşla reset düğmesine bas."),
      h("li", {}, "Toolbox cihazı görünce Flash'a bas, bitince klavyeyi çıkarıp tak."),
    ),
    folder,
    problem,
    h("div", { className: "setting" }, h("label", { htmlFor: "autostart" }, "Bilgisayar açılınca arka planda başlat"), autostart),
  );
  close.onclick = () => dialog.close();
  dialog.onclick = (e) => e.target === dialog && dialog.close();
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
}
