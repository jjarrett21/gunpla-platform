/** Matches `apps/web/lib/api.ts` request sanitization (API rejects NUL and >200 code points). */
export const MAX_SEARCH_PARAM_CODE_POINTS = 200;

export function sanitizeSearchParam(v: string): string {
  return Array.from(v.replace(/\0/g, ""))
    .slice(0, MAX_SEARCH_PARAM_CODE_POINTS)
    .join("");
}