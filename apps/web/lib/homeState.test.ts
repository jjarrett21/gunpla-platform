import { describe, expect, it } from "vitest";
import {
  draftForProgrammaticQ,
  emptyStateRecovery,
  enqueueUrlWrite,
  parseQueryGradeTokens,
  reactToUrlQChange,
  removeFirstGradeTokenFromQuery,
} from "./homeState";

describe("enqueueUrlWrite", () => {
  it("appends each write in order", () => {
    let pending: string[] = [];
    pending = enqueueUrlWrite(pending, "wing zer");
    pending = enqueueUrlWrite(pending, "wing zero");
    expect(pending).toEqual(["wing zer", "wing zero"]);
  });
});

describe("reactToUrlQChange — delayed acknowledgement (original finding 1)", () => {
  it("keeps draft ahead when an older pending write commits", () => {
    const pending = ["wing zer", "wing zero"];
    const effect = reactToUrlQChange("wing zer", "wing zero", pending, []);
    expect(effect.state.draftQ).toBe("wing zero");
    expect(effect.state.pendingWrites).toEqual(["wing zero"]);
    expect(effect.cancelDebounce).toBe(false);
  });

  it("keeps draft when the latest pending write commits", () => {
    const pending = ["wing zer", "wing zero"];
    const effect = reactToUrlQChange("wing zero", "wing zero", pending, []);
    expect(effect.state.draftQ).toBe("wing zero");
    expect(effect.state.pendingWrites).toEqual([]);
    expect(effect.state.supersededWrites).toEqual(["wing zer"]);
  });
});

describe("reactToUrlQChange — two in-flight writes acknowledged out of order", () => {
  it("ignores a late stale commit after a newer write was acknowledged first", () => {
    const first = reactToUrlQChange(
      "wing zero",
      "wing zero",
      ["wing zer", "wing zero"],
      [],
    );
    expect(first.state.pendingWrites).toEqual([]);
    expect(first.state.supersededWrites).toEqual(["wing zer"]);

    const late = reactToUrlQChange(
      "wing zer",
      "wing zero",
      first.state.pendingWrites,
      first.state.supersededWrites,
    );
    expect(late.state.draftQ).toBe("wing zero");
    expect(late.cancelDebounce).toBe(false);
  });
});

describe("reactToUrlQChange — wordmark from a deep link", () => {
  it("syncs draft to empty URL and cancels debounce", () => {
    const effect = reactToUrlQChange("", "wing", [], []);
    expect(effect.state.draftQ).toBe("");
    expect(effect.state.pendingWrites).toEqual([]);
    expect(effect.cancelDebounce).toBe(true);
  });
});

describe("reactToUrlQChange — Forward to a history entry matching an old write", () => {
  it("syncs draft when URL is not a pending or superseded acknowledgement", () => {
    const effect = reactToUrlQChange("unicorn", "wing", [], []);
    expect(effect.state.draftQ).toBe("unicorn");
    expect(effect.cancelDebounce).toBe(true);
  });

  it("does not treat Forward as acknowledgement when the same q was written earlier", () => {
    const afterAck = reactToUrlQChange("unicorn", "unicorn", ["unicorn"], []);
    expect(afterAck.state.pendingWrites).toEqual([]);

    const forward = reactToUrlQChange(
      "unicorn",
      "wing",
      afterAck.state.pendingWrites,
      afterAck.state.supersededWrites,
    );
    expect(forward.state.draftQ).toBe("unicorn");
    expect(forward.cancelDebounce).toBe(true);
  });
});

describe("draftForProgrammaticQ — Search all grades", () => {
  it("sets draft to the stripped query before the URL write", () => {
    const nextQ = removeFirstGradeTokenFromQuery("mg zzzzqq");
    expect(draftForProgrammaticQ(nextQ)).toBe("zzzzqq");

    let pending: string[] = [];
    pending = enqueueUrlWrite(pending, "zzzzqq");
    const ack = reactToUrlQChange("zzzzqq", "zzzzqq", pending, []);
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