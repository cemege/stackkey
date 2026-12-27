import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { LANGUAGES, setLanguage, t, withNodes } from "./language";

beforeEach(() => vi.stubGlobal("document", { documentElement: { lang: "" } }));
afterEach(() => {
  setLanguage("en");
  vi.unstubAllGlobals();
});

test("the user can select each language file by its name", () => {
  expect(LANGUAGES).toContainEqual({ tag: "en", name: "English" });
  expect(LANGUAGES).toContainEqual({ tag: "tr", name: "Türkçe" });
});

test("the texts and the page follow the selected language", () => {
  expect(t("editor.save")).toBe("Save");
  expect(setLanguage("tr")).toBe("tr");
  expect(t("editor.save")).toBe("Kaydet");
  expect(document.documentElement.lang).toBe("tr");
});

test("an unknown language is English", () => {
  expect(setLanguage("xx")).toBe("en");
  expect(t("editor.save")).toBe("Save");
});

test("values replace their placeholders one time", () => {
  expect(t("editor.stepAction", { number: 2, action: "{number}" })).toBe("Step 2: {number}");
});

test("elements replace their placeholders", () => {
  const link = {} as Node;
  const parts = withNodes("guide.manualSteps", { link });
  expect(parts).toHaveLength(3);
  expect(parts[1]).toBe(link);
});
