import { describe, expect, it } from "vitest";
import {
  emptyStateRecovery,
  parseQueryGradeTokens,
  removeFirstGradeTokenFromQuery,
  shouldUrlQOverwriteDraft,
} from "./homeState";

describe("shouldUrlQOverwriteDraft", () => {
  it("does not overwrite when draft already matches url", () => {
    expect(shouldUrlQOverwriteDraft("wing", "wing", null)).toBe(false);
  });

  it("does not overwrite when url reflects our own last write but draft moved ahead", () => {
    expect(shouldUrlQOverwriteDraft("wing zer", "wing zero", "wing zer")).toBe(
      false,
    );
  });

  it("overwrites on external navigation", () => {
    expect(shouldUrlQOverwriteDraft("zaku", "wing", "wing zer")).toBe(true);
  });

  it("does not overwrite while lastWritten is unset and url unchanged from draft", () => {
    expect(shouldUrlQOverwriteDraft("", "wing", null)).toBe(false);
  });

});

describe("parseQueryGradeTokens", () => {
  it("parses mg zaku like the API", () => {
    expect(parseQueryGradeTokens("mg zaku")).toEqual({
      grade: "MG",
      tokens: ["zaku"],
    });
  });

  it("parses re/100", () => {
    expect(parseQueryGradeTokens("RE/100 hammer")).toEqual({
      grade: "RE/100",
      tokens: ["hammer"],
    });
  });
});

describe("removeFirstGradeTokenFromQuery", () => {
  it("strips leading grade token", () => {
    expect(removeFirstGradeTokenFromQuery("mg zzzzqq")).toBe("zzzzqq");
  });
});

describe("emptyStateRecovery", () => {
  it("hides Search all grades when a grade chip is set", () => {
    const r = emptyStateRecovery({
      q: "mg zzzzqq",
      grade: "HG",
      manual: true,
    });
    expect(r.showClearFilters).toBe(true);
    expect(r.showSearchAllGrades).toBe(false);
  });

  it("shows Search all grades when query embeds a grade token", () => {
    const r = emptyStateRecovery({
      q: "mg zzzzqq",
      grade: null,
      manual: true,
    });
    expect(r.showSearchAllGrades).toBe(true);
    expect(r.showClearFilters).toBe(false);
  });
});