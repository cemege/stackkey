// @vitest-environment happy-dom
import { afterEach, expect, test, vi } from "vitest";
import type { Flash } from "./flash";
import { openGuide } from "./guide";
import type { Device, FlashEvent, FlashJob } from "./types";

const NEW: Device = { model: null, layout: "factory", outdated: false };
const READY: Device = { model: "v2", layout: "stackkey", outdated: false };

function setup(device: Device | null = NEW, start = vi.fn(async (_job: FlashJob) => {})) {
  let send: (event: FlashEvent) => void = () => {};
  const end = vi.fn();
  const flash = {
    start,
    cancel: vi.fn(async () => {}),
    subscribe: async (handler: (event: FlashEvent) => void) => {
      send = handler;
      return end;
    },
    device: vi.fn(async (): Promise<Device | null> => READY),
  } satisfies Flash;
  openGuide({ device, flash, autostart: false, setAutostart: async () => {}, openFirmwareFolder: async () => {}, cli: null });
  const dialog = document.querySelector("dialog")!;
  const panel = dialog.querySelector(".flash")!;
  const click = (text: string) => {
    const button = [...panel.querySelectorAll("button")].find((b) => b.textContent === text);
    if (!button) throw new Error(`no button "${text}" in: ${panel.textContent}`);
    button.click();
  };
  /** Selects the model, starts, and waits until the app gets the job. */
  const install = async () => {
    panel.querySelector<HTMLInputElement>("input[value=v2]")!.click();
    click("Install on the keyboard");
    await vi.waitFor(() => expect(start).toHaveBeenCalled());
  };
  const close = dialog.querySelector<HTMLButtonElement>("header button")!;
  return { flash, end, dialog, panel, click, install, close, send: (event: FlashEvent) => send(event) };
}

afterEach(() => document.body.replaceChildren());

test("the user must select the model of a new keyboard before the installation", async () => {
  const { flash, panel, install } = setup();
  const button = panel.querySelector<HTMLButtonElement>("button.primary")!;
  expect(button.disabled).toBe(true);
  await install();
  expect(flash.start.mock.calls).toEqual([[{ model: "v2", layout: "stackkey", confirmed: false }]]);
});

test("the click handler of the window does not block its checkboxes", () => {
  // A browser cancels a click if the handler returns `false`. happy-dom does not.
  const { dialog } = setup();
  const click = new MouseEvent("click");
  expect(dialog.onclick!.call(dialog, click as PointerEvent)).not.toBe(false);
});

test("a keyboard with the firmware can go back to its factory keys", async () => {
  const { flash, panel, click } = setup(READY);
  expect(panel.querySelector("input")).toBeNull();
  click("Go back to Ctrl, C and V");
  await vi.waitFor(() => expect(flash.start).toHaveBeenCalled());
  expect(flash.start.mock.calls).toEqual([[{ model: "v2", layout: "factory", confirmed: false }]]);
});

test("the app offers an update for an old firmware", async () => {
  const { flash, panel, click } = setup({ ...READY, outdated: true });
  expect(panel.textContent).toContain("A new version of the keyboard firmware is available.");
  click("Update the keyboard");
  await vi.waitFor(() => expect(flash.start).toHaveBeenCalled());
  expect(flash.start.mock.calls).toEqual([[{ model: "v2", layout: "stackkey", confirmed: false }]]);
});

test("the user cannot close the window while the app writes", async () => {
  const { dialog, panel, install, close, send, click } = setup();
  await install();
  send({ stage: "waiting" });
  expect(panel.querySelectorAll("li")).toHaveLength(3);
  expect(close.disabled).toBe(false);

  send({ stage: "erasing" });
  send({ stage: "writing", percent: 50 });
  expect(panel.querySelector("progress")!.value).toBe(35);
  expect(close.disabled).toBe(true);
  dialog.click();
  expect(dialog.dispatchEvent(new Event("cancel", { cancelable: true }))).toBe(false);
  expect(document.querySelector("dialog")).not.toBeNull();

  send({ stage: "checking", percent: 100 });
  expect(panel.querySelector("progress")!.value).toBe(100);
  send({ stage: "done" });
  await vi.waitFor(() => expect(panel.textContent).toContain("The firmware is installed."));
  expect(close.disabled).toBe(false);
  click("OK");
  expect(panel.textContent).toContain("Your keyboard has the StackKey firmware.");
});

test("a closed window stops a flash that waits, and ends the connection", async () => {
  const { flash, end, install, close, send } = setup();
  await install();
  send({ stage: "waiting" });
  close.click();
  await vi.waitFor(() => expect(end).toHaveBeenCalled());
  expect(flash.cancel).toHaveBeenCalledOnce();
  expect(document.querySelector("dialog")).toBeNull();
});

test("a stopped flash shows the start again", async () => {
  const { flash, panel, install, send, click } = setup();
  await install();
  send({ stage: "waiting" });
  click("Cancel");
  expect(flash.cancel).toHaveBeenCalledOnce();
  send({ stage: "failed", reason: "cancelled", detail: "" });
  expect(panel.textContent).toContain("Which keyboard do you have?");
});

test("the app writes to an unknown keyboard only after the user confirms it", async () => {
  const { flash, install, send, click } = setup();
  await install();
  send({ stage: "failed", reason: "unconfirmed", detail: "" });
  click("Yes, this is The Key");
  await vi.waitFor(() => expect(flash.start).toHaveBeenCalledTimes(2));
  expect(flash.start.mock.lastCall![0].confirmed).toBe(true);
});

test("a second try after an interruption continues with the same keyboard", async () => {
  const { flash, panel, install, close, send, click } = setup();
  await install();
  send({ stage: "erasing" });
  send({ stage: "failed", reason: "interrupted", detail: "<b>usb</b>" });
  expect(panel.querySelector(".failed")!.textContent).toContain("not damaged");
  expect(panel.querySelector("code")!.textContent).toBe("<b>usb</b>");
  expect(close.disabled).toBe(false);
  click("Try again");
  await vi.waitFor(() => expect(flash.start).toHaveBeenCalledTimes(2));
  expect(flash.start.mock.lastCall![0]).toEqual({ model: "v2", layout: "stackkey", confirmed: true });
});

test("a second try after a driver problem does not ask about the keyboard again", async () => {
  for (const reason of ["permission", "driver"] as const) {
    const { flash, install, send, click } = setup();
    await install();
    send({ stage: "failed", reason, detail: "" });
    click("Try again");
    await vi.waitFor(() => expect(flash.start).toHaveBeenCalledTimes(2));
    expect(flash.start.mock.lastCall![0].confirmed).toBe(true);
    document.body.replaceChildren();
  }
});

test("each other problem needs a new confirmation", async () => {
  const { flash, install, send, click } = setup();
  await install();
  send({ stage: "failed", reason: "timeout", detail: "" });
  click("Try again");
  await vi.waitFor(() => expect(flash.start).toHaveBeenCalledTimes(2));
  expect(flash.start.mock.lastCall![0].confirmed).toBe(false);
});

test("the window shows an error if the flash cannot start", async () => {
  const { panel, install } = setup(NEW, vi.fn(async () => Promise.reject("a flash is already in progress")));
  await install();
  await vi.waitFor(() => expect(panel.querySelector(".failed")!.textContent).toBe("a flash is already in progress"));
});
