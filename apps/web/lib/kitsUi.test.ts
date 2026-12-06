import { describe, expect, it } from "vitest";
import { hasMoreItems, shouldApplyFetchResult } from "./kitsUi";

describe("hasMoreItems", () => {
  it("returns true when more kits exist beyond the first page", () => {
    expect(hasMoreItems(24, 50)).toBe(true);
  });

  it("returns false when all kits are loaded", () => {
    expect(hasMoreItems(24, 24)).toBe(false);
  });
});

describe("shouldApplyFetchResult", () => {
  it("accepts only the latest in-flight request", () => {
    expect(shouldApplyFetchResult(2, 2)).toBe(true);
    expect(shouldApplyFetchResult(1, 2)).toBe(false);
  });
});