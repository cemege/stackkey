import type { Chord, Modifier } from "./types";

const NAMED = new Set([
  "Enter", "Tab", "Escape", "Backspace", "Delete",
  "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
  "Home", "End", "PageUp", "PageDown",
]);

type Pressed = Pick<
  KeyboardEvent,
  "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey"
>;

/** Turns a key press into a shortcut, or null if it is not one we can send. */
export function chordFromEvent(event: Pressed, macos: boolean): Chord | null {
  const key = keyName(event);
  if (!key) return null;
  const modifiers: Modifier[] = [];
  if (event.ctrlKey) modifiers.push(macos ? "control" : "primary");
  if (event.metaKey) modifiers.push(macos ? "primary" : "meta");
  if (event.altKey) modifiers.push("alt");
  if (event.shiftKey) modifiers.push("shift");
  return { modifiers, key };
}

function keyName({ key, code }: Pressed): string | null {
  if (NAMED.has(key)) return key;
  if (code === "Space") return "Space";
  if (/^F([1-9]|1[0-2])$/.test(key)) return key;
  // What the key types matters more than where it sits, so shortcuts are right
  // on Turkish F and Q. The position is the fallback for keys such as "ı".
  if (/^[a-z0-9]$/i.test(key)) return key.toUpperCase();
  return /^(?:Key([A-Z])|Digit([0-9]))$/.exec(code)?.slice(1).find(Boolean) ?? null;
}

const SYMBOLS: Record<string, string> = {
  ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
  Escape: "Esc", Space: "Boşluk", PageUp: "PgUp", PageDown: "PgDn",
};

/** The keys of a shortcut as they are printed on this computer's keyboard. */
export function chordLabels(chord: Chord, macos: boolean): string[] {
  const names: Record<Modifier, string> = macos
    ? { primary: "⌘", control: "⌃", alt: "⌥", shift: "⇧", meta: "⌘" }
    : { primary: "Ctrl", control: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win" };
  return [...chord.modifiers.map((m) => names[m]), SYMBOLS[chord.key] ?? chord.key];
}
