import { sanitizeSearchParam } from "./searchParam";

export interface SearchState {
  q: string;
  grade: string | null;
  manual: boolean;
}

export const GRADES = [
  "HG",
  "RG",
  "MG",
  "PG",
  "RE/100",
  "MGSD",
  "MGEX",
  "SD",
  "EG",
] as const;

const gradeSet = new Set<string>(GRADES);

export function readSearchState(params: URLSearchParams): SearchState {
  const q = sanitizeSearchParam(params.get("q") ?? "");
  const gradeRaw = params.get("grade");
  const grade =
    gradeRaw !== null && gradeSet.has(gradeRaw) ? gradeRaw : null;
  const manualParam = params.get("manual");
  const manual = manualParam === "0" ? false : true;
  return { q, grade, manual };
}

export function writeSearchState(s: SearchState): string {
  const params = new URLSearchParams();
  const q = sanitizeSearchParam(s.q);
  if (q !== "") {
    params.set("q", q);
  }
  if (s.grade !== null) {
    params.set("grade", s.grade);
  }
  if (!s.manual) {
    params.set("manual", "0");
  }
  return params.toString();
}