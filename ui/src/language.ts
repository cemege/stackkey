import type english from "../../locales/en.json";

export type TextKey = keyof typeof english;
type Texts = Partial<Record<TextKey, string>>;

const DEFAULT = "en";
const FILES = import.meta.glob<Texts>("../../locales/*.json", { eager: true, import: "default" });
const TEXTS = new Map(
  Object.entries(FILES).map(([path, texts]) => [/([^/]+)\.json$/.exec(path)![1]!, texts]),
);

/** All languages that have a file in `locales`. */
export const LANGUAGES = [...TEXTS].map(([tag, texts]) => ({
  tag,
  name: texts["language.name"] ?? tag,
}));

let current = DEFAULT;

/** Selects a language. Returns its tag, or English if there is no such language. */
export function setLanguage(tag: string): string {
  current = TEXTS.has(tag) ? tag : DEFAULT;
  document.documentElement.lang = current;
  return current;
}

function template(key: TextKey): string {
  return TEXTS.get(current)?.[key] ?? TEXTS.get(DEFAULT)?.[key] ?? key;
}

/** Returns the text for `key`, with a value for each `{name}` in it. */
export function t(key: TextKey, values: Record<string, string | number> = {}): string {
  return template(key).replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}

/** The same as `t`, but the values are elements. */
export function withNodes(key: TextKey, nodes: Record<string, Node>): (string | Node)[] {
  return template(key)
    .split(/\{(\w+)\}/)
    .map((part, i) => (i % 2 === 1 ? (nodes[part] ?? part) : part));
}
