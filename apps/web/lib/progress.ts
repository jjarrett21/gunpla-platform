const progressKey = (kitId: number) => `gunpla:progress:${kitId}`;

function parseStoredSeq(raw: string | null): number | null {
  if (raw === null) {
    return null;
  }
  if (!/^-?\d+$/.test(raw)) {
    return null;
  }
  const n = Number(raw);
  if (
    !Number.isSafeInteger(n) ||
    n < 0 ||
    String(n) !== raw ||
    !Number.isSafeInteger(n + 1)
  ) {
    return null;
  }
  return n;
}

export function loadProgress(kitId: number): number | null {
  try {
    return parseStoredSeq(localStorage.getItem(progressKey(kitId)));
  } catch {
    return null;
  }
}

export function saveProgress(kitId: number, seq: number): void {
  try {
    localStorage.setItem(progressKey(kitId), String(seq));
  } catch {
    // ignore unavailable storage
  }
}