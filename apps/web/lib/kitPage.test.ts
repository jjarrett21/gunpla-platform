import { describe, expect, it } from "vitest";
import { buildCta, continueStepNumber, kitBuildAvailable } from "./kitPage";

describe("buildCta", () => {
  const id = 42;

  it("(true, null) → Start building", () => {
    expect(buildCta(id, true, null)).toEqual({
      label: "Start building",
      href: "/kits/42/build",
    });
  });

  it("(true, 4) → Continue — step 5", () => {
    expect(buildCta(id, true, 4)).toEqual({
      label: "Continue — step 5",
      href: "/kits/42/build?step=5",
    });
  });

  it("(false, _) → null", () => {
    expect(buildCta(id, false, null)).toBeNull();
    expect(buildCta(id, false, 4)).toBeNull();
  });

  it("clamps Continue step to stepCount", () => {
    expect(buildCta(id, true, 99, 12)).toEqual({
      label: "Continue — step 12",
      href: "/kits/42/build?step=12",
    });
  });

  it("returns null when stepCount is zero", () => {
    expect(buildCta(id, true, null, 0)).toBeNull();
  });
});

describe("kitBuildAvailable", () => {
  it("requires manual and positive step count", () => {
    expect(kitBuildAvailable({ has_manual: true, step_count: 3 })).toBe(true);
    expect(kitBuildAvailable({ has_manual: false, step_count: 3 })).toBe(
      false,
    );
    expect(kitBuildAvailable({ has_manual: true, step_count: 0 })).toBe(false);
  });
});

describe("continueStepNumber", () => {
  it("is seq + 1 clamped to step_count", () => {
    expect(continueStepNumber(4, 10)).toBe(5);
    expect(continueStepNumber(99, 5)).toBe(5);
  });
});