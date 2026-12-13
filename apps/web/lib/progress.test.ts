import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { listProgress, loadProgress, saveProgress } from "./progress";

const storage = new Map<string, string>();

function makeLocalStorage(map: Map<string, string>) {
  const keys = () => [...map.keys()].sort();
  return {
    getItem: (key: string) => map.get(key) ?? null,
    setItem: (key: string, value: string) => {
      map.set(key, value);
    },
    removeItem: (key: string) => {
      map.delete(key);
    },
    clear: () => {
      map.clear();
    },
    key: (index: number) => keys()[index] ?? null,
    get length() {
      return keys().length;
    },
  };
}

beforeEach(() => {
  storage.clear();
  vi.stubGlobal("localStorage", makeLocalStorage(storage));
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

describe("listProgress", () => {
  it("orders by progress-at timestamp descending", () => {
    storage.set("gunpla:progress:1", "0");
    storage.set("gunpla:progress-at:1", "3000");
    storage.set("gunpla:progress:2", "1");
    storage.set("gunpla:progress-at:2", "5000");
    storage.set("gunpla:progress:3", "2");
    storage.set("gunpla:progress-at:3", "1000");

    expect(listProgress()).toEqual([
      { kitId: 2, seq: 1, at: 5000 },
      { kitId: 1, seq: 0, at: 3000 },
      { kitId: 3, seq: 2, at: 1000 },
    ]);
  });

  it("skips keys whose id is not a safe integer", () => {
    storage.set("gunpla:progress:9007199254740993", "1");
    storage.set("gunpla:progress:5", "2");
    expect(listProgress()).toEqual([{ kitId: 5, seq: 2, at: 0 }]);
  });

  it("skips corrupt progress values", () => {
    storage.set("gunpla:progress:1", "abc");
    storage.set("gunpla:progress:2", "-1");
    storage.set("gunpla:progress:3", "4");
    storage.set("gunpla:progress-at:3", "100");

    expect(listProgress()).toEqual([{ kitId: 3, seq: 4, at: 100 }]);
  });

  it("sorts entries without timestamp last", () => {
    storage.set("gunpla:progress:10", "0");
    storage.set("gunpla:progress-at:10", "2000");
    storage.set("gunpla:progress:20", "1");

    expect(listProgress()).toEqual([
      { kitId: 10, seq: 0, at: 2000 },
      { kitId: 20, seq: 1, at: 0 },
    ]);
  });

  it("returns [] when localStorage.key throws", () => {
    storage.set("gunpla:progress:1", "0");
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => {
        storage.set(key, value);
      },
      key: () => {
        throw new Error("denied");
      },
      get length() {
        return storage.size;
      },
    });

    expect(listProgress()).toEqual([]);
  });
});