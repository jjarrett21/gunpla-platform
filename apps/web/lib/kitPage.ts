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