import { describe, expect, it } from "vitest";
import { t } from "./i18n";

describe("i18n", () => {
  it("interpolates variables", () => {
    expect(t("removeWorkspace", { path: "/w" })).toBe("Remove /w");
  });
});
