import type { SearchState } from "./search";

export type UrlDraftSyncState = {
  draftQ: string;
  pendingWrites: string[];
  supersededWrites: string[];
};

export type UrlDraftSyncEffect = {
  state: UrlDraftSyncState;
  cancelDebounce: boolean;
};

export function clearUrlWriteQueues(): Pick<
  UrlDraftSyncState,
  "pendingWrites" | "supersededWrites"
> {
  return { pendingWrites: [], supersededWrites: [] };
}

/** Merge against the latest intended committed search state (not necessarily the URL yet). */
export function mergeFilterPatchOntoIntended(
  intended: SearchState,
  draftQ: string,
  patch: Partial<SearchState>,
): SearchState {
  return { ...intended, q: draftQ, ...patch };
}

/** Record a serialized URL write (FIFO acknowledgements). */
export function enqueueUrlWrite(
  pendingWrites: string[],
  writtenKey: string,
): string[] {
  return [...pendingWrites, writtenKey];
}

/**
 * Apply when the serialized URL search state changes.
 * Pending match → our write acknowledged; stale earlier writes become superseded.
 * Superseded match → ignore a late commit we already skipped past.
 * Otherwise → external navigation: sync draft to URL q and clear queues.
 */
export function reactToUrlChange(
  urlKey: string,
  urlQ: string,
  draftQ: string,
  pendingWrites: string[],
  supersededWrites: string[],
): UrlDraftSyncEffect {
  const pendingIndex = pendingWrites.indexOf(urlKey);
  if (pendingIndex !== -1) {
    const droppedBefore = pendingWrites.slice(0, pendingIndex);
    return {
      state: {
        draftQ,
        pendingWrites: pendingWrites.slice(pendingIndex + 1),
        supersededWrites: droppedBefore,
      },
      cancelDebounce: false,
    };
  }

  if (supersededWrites.includes(urlKey)) {
    return {
      state: {
        draftQ,
        pendingWrites,
        supersededWrites: supersededWrites.filter((key) => key !== urlKey),
      },
      cancelDebounce: false,
    };
  }

  return {
    state: {
      draftQ: urlQ,
      pendingWrites: [],
      supersededWrites: [],
    },
    cancelDebounce: true,
  };
}

/** Merge a filter chip / toggle patch while keeping the in-progress search draft. */
export function mergeFilterPatch(
  urlState: SearchState,
  draftQ: string,
  patch: Partial<SearchState>,
): SearchState {
  return { ...urlState, q: draftQ, ...patch };
}

/** Draft to set when committing a programmatic search change (before URL write). */
export function draftForProgrammaticQ(nextQ: string): string {
  return nextQ;
}

const GRADE_CANONICAL: Record<string, string> = {
  hg: "HG",
  rg: "RG",
  mg: "MG",
  pg: "PG",
  eg: "EG",
  sd: "SD",
  mgsd: "MGSD",
  mgex: "MGEX",
  fm: "FM",
  re100: "RE/100",
  hirm: "HiRM",
};


function nfkcLower(raw: string): string {
  return raw.normalize("NFKC").toLowerCase();
}

function splitQueryParts(lower: string): string[] {
  return lower.split(/[^\p{L}\p{N}]+/u).filter((part) => part.length > 0);
}

export type ParsedQueryText = {
  grade: string | null;
  tokens: string[];
};

/** Mirrors server `parse_query` grade-token rules (first grade token only). */
export function parseQueryGradeTokens(raw: string): ParsedQueryText {
  const lower = nfkcLower(raw);
  const parts = splitQueryParts(lower);

  let grade: string | null = null;
  const tokens: string[] = [];
  let i = 0;
  while (i < parts.length) {
    if (grade === null) {
      if (parts[i] === "re" && i + 1 < parts.length && parts[i + 1] === "100") {
        grade = "RE/100";
        i += 2;
        continue;
      }
      const g = GRADE_CANONICAL[parts[i]!];
      if (g !== undefined) {
        grade = g;
        i += 1;
        continue;
      }
    }
    tokens.push(parts[i]!);
    i += 1;
  }
  return { grade, tokens };
}

/** Remove the first parsed grade token from the raw query string. */
export function removeFirstGradeTokenFromQuery(raw: string): string {
  const normalized = raw.normalize("NFKC");
  const lower = normalized.toLowerCase();
  const partRegex = /[\p{L}\p{N}]+/giu;
  let grade: string | null = null;
  let match: RegExpExecArray | null;
  const toRemove: { start: number; end: number }[] = [];

  const parts: { text: string; start: number; end: number }[] = [];
  while ((match = partRegex.exec(lower)) !== null) {
    parts.push({
      text: match[0],
      start: match.index,
      end: match.index + match[0].length,
    });
  }

  let i = 0;
  while (i < parts.length) {
    if (grade === null) {
      const p = parts[i]!;
      if (p.text === "re" && i + 1 < parts.length && parts[i + 1]!.text === "100") {
        grade = "RE/100";
        toRemove.push({ start: p.start, end: parts[i + 1]!.end });
        i += 2;
        continue;
      }
      if (GRADE_CANONICAL[p.text] !== undefined) {
        grade = GRADE_CANONICAL[p.text]!;
        toRemove.push({ start: p.start, end: p.end });
        i += 1;
        continue;
      }
    }
    i += 1;
  }

  if (toRemove.length === 0) {
    return raw;
  }
  const { start, end } = toRemove[0]!;
  const next = (normalized.slice(0, start) + normalized.slice(end))
    .replace(/\s+/g, " ")
    .trim();
  return next;
}

export type EmptyStateRecovery = {
  showClearFilters: boolean;
  showIncludeWithoutManual: boolean;
  showSearchAllGrades: boolean;
  searchAllGradesRemovesQueryToken: boolean;
};

export function emptyStateRecovery(state: {
  q: string;
  grade: string | null;
  manual: boolean;
}): EmptyStateRecovery {
  const tokenGrade = parseQueryGradeTokens(state.q).grade;
  const showClearFilters = state.grade !== null;
  const showIncludeWithoutManual = state.manual;
  const showSearchAllGrades =
    state.grade === null && tokenGrade !== null;
  return {
    showClearFilters,
    showIncludeWithoutManual,
    showSearchAllGrades,
    searchAllGradesRemovesQueryToken: showSearchAllGrades,
  };
}