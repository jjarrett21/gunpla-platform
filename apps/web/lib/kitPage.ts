export function kitBuildAvailable(kit: {
  has_manual: boolean;
  step_count: number;
}): boolean {
  return kit.has_manual && kit.step_count > 0;
}

export function continueStepNumber(seq: number, stepCount: number): number {
  return Math.min(seq + 1, stepCount);
}

export function buildCta(
  kitId: number,
  hasManual: boolean,
  seq: number | null,
  stepCount?: number,
): { label: string; href: string } | null {
  if (!hasManual) {
    return null;
  }
  if (stepCount !== undefined && stepCount <= 0) {
    return null;
  }

  const base = `/kits/${kitId}/build`;
  if (seq === null) {
    return { label: "Start building", href: base };
  }

  const step =
    stepCount !== undefined
      ? continueStepNumber(seq, stepCount)
      : seq + 1;

  return {
    label: `Continue — step ${step}`,
    href: `${base}?step=${step}`,
  };
}
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** Formats scraper dates ("YYYY-MM" or "YYYY-MM-DD") without timezone shifts; unknown shapes pass through. */
export function formatReleaseDate(raw: string | null): string | null {
  if (raw === null || raw === "") return null;
  const m = /^(\d{4})-(\d{2})(?:-(\d{2}))?/.exec(raw);
  const month = m ? MONTHS[Number(m[2]) - 1] : undefined;
  if (!m || month === undefined) return raw;
  return m[3] ? `${month} ${Number(m[3])}, ${m[1]}` : `${month} ${m[1]}`;
}

export const CATALOG_URL_KEY = "gunpla:catalog-url";

/** Where "Back to catalog" goes: the last home URL this tab visited, if it is a same-site home path. */
export function catalogHref(stored: string | null): string {
  return stored !== null && /^\/(\?.*)?$/.test(stored) ? stored : "/";
}
