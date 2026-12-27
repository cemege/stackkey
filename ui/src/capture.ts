import { t } from "./language";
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

/** Changes a key press into a shortcut. Returns null if a task cannot send it. */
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
  // The letter is more important than the position of the key. Thus shortcuts
  // are correct on all keyboard layouts. For other letters, such as the Turkish
  // dotless i, use the position.
  if (/^[a-z0-9]$/i.test(key)) return key.toUpperCase();
  return /^(?:Key([A-Z])|Digit([0-9]))$/.exec(code)?.slice(1).find(Boolean) ?? null;
}

const SYMBOLS: Record<string, string> = {
  ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
  Escape: "Esc", PageUp: "PgUp", PageDown: "PgDn",
};

/** Returns the names of the keys, as they are on the keyboard of the user. */
export function chordLabels(chord: Chord, macos: boolean): string[] {
  const names: Record<Modifier, string> = macos
    ? { primary: "⌘", control: "⌃", alt: "⌥", shift: "⇧", meta: "⌘" }
    : { primary: "Ctrl", control: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win" };
  return [...chord.modifiers.map((m) => names[m]), chord.key === "Space" ? t("key.space") : (SYMBOLS[chord.key] ?? chord.key)];
}
