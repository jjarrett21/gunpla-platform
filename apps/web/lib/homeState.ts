/** True when URL search param `q` should replace the search box draft. */
export function shouldUrlQOverwriteDraft(
  urlQ: string,
  draftQ: string,
  lastWrittenUrlQ: string | null,
): boolean {
  if (urlQ === draftQ) {
    return false;
  }
  if (lastWrittenUrlQ !== null && urlQ === lastWrittenUrlQ) {
    return false;
  }
  if (lastWrittenUrlQ !== null && urlQ !== lastWrittenUrlQ) {
    return true;
  }
  return false;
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
};

export type ParsedQueryText = {
  grade: string | null;
  tokens: string[];
};

/** Mirrors server `parse_query` grade-token rules (first grade token only). */
export function parseQueryGradeTokens(raw: string): ParsedQueryText {
  const lower = raw.toLowerCase();
  const parts = lower
    .split(/[^a-z0-9]+/i)
    .filter((s) => s.length > 0);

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
  const lower = raw.toLowerCase();
  const partRegex = /[a-z0-9]+/gi;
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
  const next = (raw.slice(0, start) + raw.slice(end)).replace(/\s+/g, " ").trim();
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