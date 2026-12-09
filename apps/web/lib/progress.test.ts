import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadProgress, saveProgress } from "./progress";

const storage = new Map<string, string>();

beforeEach(() => {
  storage.clear();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => {
      storage.set(key, value);
    },
    removeItem: (key: string) => {
      storage.delete(key);
    },
    clear: () => {
      storage.clear();
    },
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("loadProgress / saveProgress", () => {
  it("progress round-trips", () => {
    saveProgress(42, 7);
    expect(loadProgress(42)).toBe(7);
    expect(storage.get("gunpla:progress:42")).toBe("7");
  });

  it("progress returns null for garbage", () => {
    storage.set("gunpla:progress:1", "nope");
    expect(loadProgress(1)).toBeNull();

    storage.set("gunpla:progress:2", "-1");
    expect(loadProgress(2)).toBeNull();

    storage.set("gunpla:progress:3", "1.5");
    expect(loadProgress(3)).toBeNull();

    storage.set("gunpla:progress:4", "9007199254740993");
    expect(loadProgress(4)).toBeNull();
  });

  it("progress survives throwing localStorage", () => {
    vi.stubGlobal("localStorage", {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
    });

    expect(() => saveProgress(5, 3)).not.toThrow();
    expect(loadProgress(5)).toBeNull();
  });
});