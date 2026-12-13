import type { Kit } from "./api";
import { continueStepNumber, kitBuildAvailable } from "./kitPage";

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
    if (!kitBuildAvailable(kit)) {
      continue;
    }
    const step = continueStepNumber(p.seq, kit.step_count);
    result.push({ kit, step });
  }
  return result;
}