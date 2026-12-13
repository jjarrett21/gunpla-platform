import { describe, expect, it } from "vitest";
import type { Kit } from "./api";
import { shelfEntries } from "./shelf";

function kit(id: number): Kit {
  return {
    id,
    name: `Kit ${id}`,
    name_en: null,
    product_code: "",
    brand: "",
    series: "",
    grade: "HG",
    is_gunpla: true,
    release_date: null,
    image_url: "",
    pdf_url: null,
    page_count: null,
    crawled_at: "",
    has_manual: true,
    step_count: 10,
  };
}

describe("shelfEntries", () => {
  it("keeps progress order", () => {
    const progress = [
      { kitId: 3, seq: 1, at: 300 },
      { kitId: 1, seq: 0, at: 100 },
      { kitId: 2, seq: 4, at: 200 },
    ];
    const kits = [kit(1), kit(2), kit(3)];
    const entries = shelfEntries(progress, kits);
    expect(entries.map((e) => e.kit.id)).toEqual([3, 1, 2]);
  });

  it("drops progress whose kit is missing from kits", () => {
    const progress = [
      { kitId: 1, seq: 0, at: 100 },
      { kitId: 99, seq: 2, at: 200 },
    ];
    const kits = [kit(1)];
    const entries = shelfEntries(progress, kits);
    expect(entries).toHaveLength(1);
    expect(entries[0]!.kit.id).toBe(1);
  });

  it("sets step = seq + 1", () => {
    const progress = [{ kitId: 5, seq: 7, at: 1 }];
    const kits = [kit(5)];
    expect(shelfEntries(progress, kits)[0]!.step).toBe(8);
  });

  it("drops kits without a manual or zero steps", () => {
    const progress = [
      { kitId: 1, seq: 0, at: 1 },
      { kitId: 2, seq: 2, at: 2 },
    ];
    const noManual = { ...kit(1), has_manual: false };
    const noSteps = { ...kit(2), step_count: 0 };
    expect(shelfEntries(progress, [noManual, noSteps])).toEqual([]);
  });

  it("clamps step to step_count", () => {
    const progress = [{ kitId: 1, seq: 99, at: 1 }];
    const kits = [{ ...kit(1), step_count: 5 }];
    expect(shelfEntries(progress, kits)[0]!.step).toBe(5);
  });
});