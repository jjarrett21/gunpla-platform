import { describe, expect, it } from "vitest";
import { clampStep, preloadTargets, swipeDirection, tapZone } from "./viewer";

describe("clampStep", () => {
  it("clamps valid, low, high, bad, and null input", () => {
    expect(clampStep("5", 10)).toBe(5);
    expect(clampStep("0", 10)).toBe(1);
    expect(clampStep("99", 10)).toBe(10);
    expect(clampStep("abc", 10)).toBe(1);
    expect(clampStep(null, 10)).toBe(1);
  });
});

describe("preloadTargets", () => {
  it("returns in-range neighbors", () => {
    expect(preloadTargets(1, 3)).toEqual([2, 3]);
  });
});

describe("swipeDirection", () => {
  it("detects horizontal swipes", () => {
    expect(swipeDirection(-80, 10)).toBe(-1);
    expect(swipeDirection(30, 0)).toBe(0);
    expect(swipeDirection(60, 90)).toBe(0);
  });
});

describe("tapZone", () => {
  it("splits the width into thirds", () => {
    expect(tapZone(10, 300)).toBe("prev");
    expect(tapZone(150, 300)).toBe("none");
    expect(tapZone(290, 300)).toBe("next");
  });
});