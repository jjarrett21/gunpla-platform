import { describe, expect, it } from "vitest";
import { KEY_SYMBOLS, PART_CODES, PLASTICS, WARNINGS } from "./readingKey";

describe("reading key content", () => {
  it("has the 14 standard symbols in manual order with unique ids", () => {
    expect(KEY_SYMBOLS.map((s) => s.id)).toEqual([
      "glue", "sticker", "decal", "other-side", "both-sides", "direction", "screw",
      "cut", "count", "first", "after", "rotate", "choose", "mirror-move",
    ]);
    expect(new Set(KEY_SYMBOLS.map((s) => s.id)).size).toBe(14);
  });
  it("pairs each symbol with its Japanese caption and English meaning", () => {
    const direction = KEY_SYMBOLS.find((s) => s.id === "direction")!;
    expect(direction.japanese).toBe("向きに注意して取り付ける");
    expect(direction.english).toBe("Watch which way it faces");
    for (const s of KEY_SYMBOLS) {
      expect(s.japanese.length).toBeGreaterThan(0);
      expect(s.english.length).toBeGreaterThan(0);
    }
  });
  it("explains part codes, warnings and plastics", () => {
    expect(PART_CODES.map((p) => p.code)).toEqual(["B⑬", "P.C", "P.C⑤", "5"]);
    expect(WARNINGS).toHaveLength(6);
    expect(PLASTICS.map((p) => p.code)).toEqual(["PS", "ABS", "PE"]);
  });
});
