import { describe, expect, it } from "vitest";
import { GRADES, readSearchState, writeSearchState } from "./search";

describe("readSearchState / writeSearchState", () => {
  it("round-trips search params", () => {
    const cases = [
      "q=rx-78&grade=HG&manual=0",
      "q=nu&grade=MG",
      "grade=RE%2F100&manual=0",
      "q=test",
    ];
    for (const qs of cases) {
      const params = new URLSearchParams(qs);
      expect(writeSearchState(readSearchState(params))).toBe(qs);
    }
  });

  it("omits defaults in writeSearchState", () => {
    expect(writeSearchState({ q: "", grade: null, manual: true })).toBe("");
    expect(
      writeSearchState({ q: "foo", grade: null, manual: true }),
    ).toBe("q=foo");
    expect(
      writeSearchState({ q: "", grade: "RG", manual: true }),
    ).toBe("grade=RG");
  });

  it("writes manual=0 when manual is false", () => {
    expect(
      writeSearchState({ q: "", grade: null, manual: false }),
    ).toBe("manual=0");
  });

  it("ignores unknown grade on read", () => {
    const state = readSearchState(new URLSearchParams("grade=FOO&q=bar"));
    expect(state.grade).toBeNull();
    expect(state.q).toBe("bar");
    expect(writeSearchState(state)).toBe("q=bar");
  });

  it("defaults manual to true and reads manual=0 as false", () => {
    expect(readSearchState(new URLSearchParams(""))).toEqual({
      q: "",
      grade: null,
      manual: true,
    });
    expect(readSearchState(new URLSearchParams("manual=0")).manual).toBe(false);
  });

  it("accepts every defined grade", () => {
    for (const grade of GRADES) {
      const params = new URLSearchParams(`grade=${encodeURIComponent(grade)}`);
      expect(readSearchState(params).grade).toBe(grade);
    }
  });
});