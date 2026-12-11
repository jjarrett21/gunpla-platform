import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fetchKitsByIds, searchKits } from "./api";

const urls: URL[] = [];

beforeEach(() => {
  urls.length = 0;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (u: string) => {
      urls.push(new URL(u));
      return new Response(
        JSON.stringify({ items: [], total: 0, page: 1, per_page: 24, fuzzy: false }),
      );
    }),
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("searchKits never sends values the API rejects", () => {
  it("clamps q to 200 code points, strips NUL, drops unknown grade, fixes page", async () => {
    await searchKits({ q: "ν".repeat(250) + "\0", grade: "XX\0", manual: true }, 1.5);
    const p = urls[0]!.searchParams;
    expect(Array.from(p.get("q") ?? "")).toHaveLength(200);
    expect(p.has("grade")).toBe(false);
    expect(p.get("page")).toBe("1");
    expect(p.get("manual")).toBe("1");
  });

  it("falls back to page 1 for NaN", async () => {
    await searchKits({ q: "", grade: "HG", manual: false }, Number.NaN);
    const p = urls[0]!.searchParams;
    expect(p.get("page")).toBe("1");
    expect(p.get("grade")).toBe("HG");
    expect(p.has("q")).toBe(false);
    expect(p.has("manual")).toBe(false);
  });
});

describe("fetchKitsByIds", () => {
  it("drops non-integer ids and caps at 50", async () => {
    const ids = [42, 1.5, Number.NaN, ...Array.from({ length: 60 }, (_, i) => i + 100)];
    await fetchKitsByIds(ids);
    const sent = urls[0]!.searchParams.get("ids")!.split(",");
    expect(sent).toHaveLength(50);
    expect(sent[0]).toBe("42");
    expect(sent).not.toContain("1.5");
  });

  it("skips the fetch when no valid id remains", async () => {
    expect(await fetchKitsByIds([1.5, Number.NaN])).toEqual([]);
    expect(urls).toHaveLength(0);
  });
});
