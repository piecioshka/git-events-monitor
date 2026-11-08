import { describe, expect, it } from "vitest";
import { t } from "./i18n";

describe("i18n", () => {
  it("interpolates variables", () => {
    expect(t("lastCheck", { date: "2026-11-07 10:00" })).toBe(
      "Last check: 2026-11-07 10:00",
    );
  });
});
