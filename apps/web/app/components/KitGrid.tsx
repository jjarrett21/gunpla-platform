"use client";

import { useEffect, useRef } from "react";
import type { Kit } from "../../lib/api";
import { hasMoreItems } from "../../lib/kitsUi";
import { KitCard, KitCardSkeleton } from "./KitCard";

type KitGridProps = {
  items: Kit[];
  total: number;
  loading: boolean;
  loadingMore: boolean;
  onLoadMore: () => void;
};

const gridClass =
  "grid grid-cols-2 gap-3 sm:grid-cols-3 sm:gap-4 lg:grid-cols-4 xl:grid-cols-5";

export function KitGrid({
  items,
  total,
  loading,
  loadingMore,
  onLoadMore,
}: KitGridProps) {
  const sentinelRef = useRef<HTMLDivElement>(null);
  const more = hasMoreItems(items.length, total);

  useEffect(() => {
    const el = sentinelRef.current;
    if (el === null || !more || loading || loadingMore) {
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries[0]?.isIntersecting) {
          onLoadMore();
        }
      },
      { rootMargin: "200px" },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [more, loading, loadingMore, onLoadMore]);

  if (loading) {
    return (
      <div className={gridClass}>
        {[...Array(8)].map((_, i) => (
          <KitCardSkeleton key={i} />
        ))}
      </div>
    );
  }

  return (
    <>
      <div className={gridClass}>
        {items.map((kit) => (
          <KitCard key={kit.id} kit={kit} />
        ))}
      </div>
      {more && (
        // Never scroll-anchor to the load-more area: appended cards would drag the page down and re-trigger loading.
        <div className="mt-6 flex flex-col items-center gap-3 [overflow-anchor:none]">
          <div ref={sentinelRef} className="h-1 w-full" aria-hidden="true" />
          <button
            type="button"
            onClick={onLoadMore}
            disabled={loadingMore}
            className="min-h-11 rounded-lg border border-gray-300 bg-white px-6 py-2 text-sm font-semibold text-gray-800 hover:bg-gray-50 disabled:opacity-60 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2"
          >
            {loadingMore ? "Loading…" : "Load more"}
          </button>
        </div>
      )}
    </>
  );
}