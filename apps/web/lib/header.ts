export function nextHeaderVisible(
  prevY: number,
  y: number,
  visible: boolean,
): boolean {
  if (y < 64) return true;
  if (y - prevY > 8) return false;
  if (prevY - y > 8) return true;
  return visible;
}