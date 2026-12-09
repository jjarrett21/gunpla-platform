export function clampStep(raw: string | null | undefined, total: number): number {
  if (total < 1) {
    return 1;
  }
  if (raw === null || raw === undefined || raw === "") {
    return 1;
  }
  const n = Number(raw);
  if (!Number.isInteger(n) || n < 1) {
    return 1;
  }
  if (n > total) {
    return total;
  }
  return n;
}

export function preloadTargets(step: number, total: number): number[] {
  return [step - 1, step + 1, step + 2].filter((n) => n >= 1 && n <= total);
}

export function swipeDirection(
  dx: number,
  dy: number,
  minPx = 50,
): -1 | 0 | 1 {
  if (Math.abs(dx) < minPx || Math.abs(dx) <= Math.abs(dy)) {
    return 0;
  }
  return dx < 0 ? -1 : 1;
}

export function tapZone(x: number, width: number): "prev" | "next" | "none" {
  const third = width / 3;
  if (x < third) {
    return "prev";
  }
  if (x >= 2 * third) {
    return "next";
  }
  return "none";
}