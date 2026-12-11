import { describe, expect, it } from "vitest";
import {
  draftForProgrammaticQ,
  emptyStateRecovery,
  enqueueUrlWrite,
  mergeFilterPatch,
  parseQueryGradeTokens,
  reactToUrlChange,
  removeFirstGradeTokenFromQuery,
} from "./homeState";
import { writeSearchState } from "./search";

const key = (s: {
  q: string;
  grade: string | null;
  manual: boolean;
}) => writeSearchState(s);

describe("enqueueUrlWrite", () => {
  it("appends each serialized write in order", () => {
    let pending: string[] = [];
    pending = enqueueUrlWrite(
      pending,
      key({ q: "wing zer", grade: null, manual: true }),
    );
    pending = enqueueUrlWrite(
      pending,
      key({ q: "wing zero", grade: null, manual: true }),
    );
    expect(pending).toEqual([
      "q=wing+zer",
      "q=wing+zero",
    ]);
  });
});

describe("reactToUrlChange — delayed acknowledgement (original finding 1)", () => {
  it("keeps draft ahead when an older pending write commits", () => {
    const kOld = key({ q: "wing zer", grade: null, manual: true });
    const kNew = key({ q: "wing zero", grade: null, manual: true });
    const pending = [kOld, kNew];
    const effect = reactToUrlChange(kOld, "wing zer", "wing zero", pending, []);
    expect(effect.state.draftQ).toBe("wing zero");
    expect(effect.state.pendingWrites).toEqual([kNew]);
    expect(effect.cancelDebounce).toBe(false);
  });

  it("keeps draft when the latest pending write commits", () => {
    const kOld = key({ q: "wing zer", grade: null, manual: true });
    const kNew = key({ q: "wing zero", grade: null, manual: true });
    const pending = [kOld, kNew];
    const effect = reactToUrlChange(kNew, "wing zero", "wing zero", pending, []);
    expect(effect.state.draftQ).toBe("wing zero");
    expect(effect.state.pendingWrites).toEqual([]);
    expect(effect.state.supersededWrites).toEqual([kOld]);
  });
});

describe("reactToUrlChange — two in-flight writes acknowledged out of order", () => {
  it("ignores a late stale commit after a newer write was acknowledged first", () => {
    const kOld = key({ q: "wing zer", grade: null, manual: true });
    const kNew = key({ q: "wing zero", grade: null, manual: true });
    const first = reactToUrlChange(
      kNew,
      "wing zero",
      "wing zero",
      [kOld, kNew],
      [],
    );
    expect(first.state.pendingWrites).toEqual([]);
    expect(first.state.supersededWrites).toEqual([kOld]);

    const late = reactToUrlChange(
      kOld,
      "wing zer",
      "wing zero",
      first.state.pendingWrites,
      first.state.supersededWrites,
    );
    expect(late.state.draftQ).toBe("wing zero");
    expect(late.cancelDebounce).toBe(false);
  });
});

describe("reactToUrlChange — wordmark from a deep link", () => {
  it("syncs draft to empty URL and cancels debounce", () => {
    const effect = reactToUrlChange("", "", "wing", [], []);
    expect(effect.state.draftQ).toBe("");
    expect(effect.state.pendingWrites).toEqual([]);
    expect(effect.cancelDebounce).toBe(true);
  });
});

describe("reactToUrlChange — Forward to a history entry matching an old write", () => {
  it("syncs draft when URL is not a pending or superseded acknowledgement", () => {
    const k = key({ q: "unicorn", grade: null, manual: true });
    const effect = reactToUrlChange(k, "unicorn", "wing", [], []);
    expect(effect.state.draftQ).toBe("unicorn");
    expect(effect.cancelDebounce).toBe(true);
  });

  it("does not treat Forward as acknowledgement when the same key was written earlier", () => {
    const k = key({ q: "unicorn", grade: null, manual: true });
    const afterAck = reactToUrlChange(k, "unicorn", "unicorn", [k], []);
    expect(afterAck.state.pendingWrites).toEqual([]);

    const forward = reactToUrlChange(
      k,
      "unicorn",
      "wing",
      afterAck.state.pendingWrites,
      afterAck.state.supersededWrites,
    );
    expect(forward.state.draftQ).toBe("unicorn");
    expect(forward.cancelDebounce).toBe(true);
  });
});

describe("reactToUrlChange — filter-only write, search, then wordmark", () => {
  it("treats wordmark home as external after filter and search acks", () => {
    const kHg = key({ q: "", grade: "HG", manual: true });
    const kWingHg = key({ q: "wing", grade: "HG", manual: true });
    const kEmpty = key({ q: "", grade: null, manual: true });

    let pending = enqueueUrlWrite([], kHg);
    const ackHg = reactToUrlChange(kHg, "", "wing", pending, []);
    expect(ackHg.state.draftQ).toBe("wing");

    pending = enqueueUrlWrite(ackHg.state.pendingWrites, kWingHg);
    const ackWing = reactToUrlChange(
      kWingHg,
      "wing",
      "wing",
      pending,
      ackHg.state.supersededWrites,
    );
    expect(ackWing.state.draftQ).toBe("wing");

    const wordmark = reactToUrlChange(
      kEmpty,
      "",
      "wing",
      ackWing.state.pendingWrites,
      ackWing.state.supersededWrites,
    );
    expect(wordmark.state.draftQ).toBe("");
    expect(wordmark.cancelDebounce).toBe(true);
    expect(wordmark.state.pendingWrites).toEqual([]);
  });
});

describe("mergeFilterPatch", () => {
  it("keeps pending draft when only the grade changes", () => {
    const next = mergeFilterPatch(
      { q: "", grade: null, manual: true },
      "wing zero",
      { grade: "HG" },
    );
    expect(next).toEqual({ q: "wing zero", grade: "HG", manual: true });
  });
});

describe("draftForProgrammaticQ — Search all grades", () => {
  it("sets draft to the stripped query before the URL write", () => {
    const nextQ = removeFirstGradeTokenFromQuery("mg zzzzqq");
    expect(draftForProgrammaticQ(nextQ)).toBe("zzzzqq");

    const k = key({ q: "zzzzqq", grade: null, manual: true });
    let pending: string[] = [];
    pending = enqueueUrlWrite(pending, k);
    const ack = reactToUrlChange(k, "zzzzqq", "zzzzqq", pending, []);
    expect(ack.state.draftQ).toBe("zzzzqq");
    expect(ack.state.pendingWrites).toEqual([]);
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