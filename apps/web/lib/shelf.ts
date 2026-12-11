import type { Kit } from "./api";

export function shelfEntries(
  progress: { kitId: number; seq: number; at: number }[],
  kits: Kit[],
): { kit: Kit; step: number }[] {
  const kitById = new Map(kits.map((k) => [k.id, k]));
  const result: { kit: Kit; step: number }[] = [];
  for (const p of progress) {
    const kit = kitById.get(p.kitId);
    if (kit === undefined) {
      continue;
    }
    if (!kit.has_manual || kit.step_count <= 0) {
      continue;
    }
    const step = Math.min(p.seq + 1, kit.step_count);
    result.push({ kit, step });
  }
  return result;
}