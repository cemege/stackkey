import type { MediaKey, Step } from "./types";

export type StepType = Step["type"];

interface Kind {
  label: string;
  create(): Step;
}

export const KINDS: Record<StepType, Kind> = {
  shortcut: {
    label: "Kısayola bas",
    create: () => ({ type: "shortcut", chord: { modifiers: ["primary"], key: "C" } }),
  },
  openPath: { label: "Uygulama veya dosya aç", create: () => ({ type: "openPath", path: "" }) },
  openUrl: { label: "Web sitesi aç", create: () => ({ type: "openUrl", url: "https://" }) },
  typeText: { label: "Metin yaz", create: () => ({ type: "typeText", text: "" }) },
  runProgram: {
    label: "Programı parametreyle çalıştır",
    create: () => ({ type: "runProgram", program: "", args: [] }),
  },
  media: { label: "Medya tuşuna bas", create: () => ({ type: "media", key: "playPause" }) },
  wait: { label: "Bekle", create: () => ({ type: "wait", ms: 500 }) },
};

export const MEDIA: Record<MediaKey, string> = {
  playPause: "Oynat / duraklat",
  next: "Sonraki parça",
  previous: "Önceki parça",
  mute: "Sesi kapat / aç",
  volumeUp: "Sesi artır",
  volumeDown: "Sesi azalt",
};

/** Steps that act on whichever window is focused, so a test needs a head start. */
export const needsFocus = (steps: Step[]): boolean =>
  steps.some((step) => step.type === "shortcut" || step.type === "typeText");
