import { describe, expect, it } from "vitest";
import { dictionaries, setLanguage, t } from "./i18n";

describe("i18n", () => {
  it("has every English key in the Polish dictionary", () => {
    const missing = Object.keys(dictionaries.en).filter(
      (key) => !Object.hasOwn(dictionaries.pl, key),
    );
    expect(missing).toEqual([]);
  });

  it("has no extra Polish keys", () => {
    const extra = Object.keys(dictionaries.pl).filter(
      (key) => !Object.hasOwn(dictionaries.en, key),
    );
    expect(extra).toEqual([]);
  });

  it("interpolates variables", () => {
    setLanguage("en");
    expect(t("lastCheck", { date: "2026-11-07 10:00" })).toBe(
      "Last check: 2026-11-07 10:00",
    );
    setLanguage("pl");
    expect(t("lastCheck", { date: "2026-11-07 10:00" })).toBe(
      "Ostatnie sprawdzenie: 2026-11-07 10:00",
    );
  });
});
