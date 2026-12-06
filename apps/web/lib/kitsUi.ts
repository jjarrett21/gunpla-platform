/** True when another API page exists beyond the items already loaded. */
export function hasMoreItems(
  loadedCount: number,
  total: number,
): boolean {
  return loadedCount < total;
}

/** Drop out-of-order search/list responses (stale in-flight fetches). */
export function shouldApplyFetchResult(
  requestId: number,
  latestRequestId: number,
): boolean {
  return requestId === latestRequestId;
}