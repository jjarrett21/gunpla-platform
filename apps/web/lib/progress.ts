const progressKey = (kitId: number) => `gunpla:progress:${kitId}`;
const progressAtKey = (kitId: number) => `gunpla:progress-at:${kitId}`;

const PROGRESS_KEY_RE = /^gunpla:progress:(\d+)$/;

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

function parseStoredAt(raw: string | null): number {
  if (raw === null) {
    return 0;
  }
  if (!/^\d+$/.test(raw)) {
    return 0;
  }
  const n = Number(raw);
  return Number.isSafeInteger(n) ? n : 0;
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
    localStorage.setItem(progressAtKey(kitId), String(Date.now()));
  } catch {
    // ignore unavailable storage
  }
}

export function listProgress(): { kitId: number; seq: number; at: number }[] {
  try {
    const entries: { kitId: number; seq: number; at: number }[] = [];
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (key === null) {
        continue;
      }
      const match = PROGRESS_KEY_RE.exec(key);
      if (match === null) {
        continue;
      }
      const kitId = Number(match[1]);
      if (!Number.isSafeInteger(kitId) || String(kitId) !== match[1]) {
        continue;
      }
      const seq = parseStoredSeq(localStorage.getItem(key));
      if (seq === null) {
        continue;
      }
      const at = parseStoredAt(localStorage.getItem(progressAtKey(kitId)));
      entries.push({ kitId, seq, at });
    }
    entries.sort((a, b) => b.at - a.at);
    return entries;
  } catch {
    return [];
  }
}