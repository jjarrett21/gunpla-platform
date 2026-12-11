"use client";

import type { EmptyStateRecovery } from "../../lib/homeState";

type EmptyStateProps = {
  q: string;
  recovery: EmptyStateRecovery;
  onClearFilters: () => void;
  onIncludeWithoutManual: () => void;
  onSearchAllGrades: () => void;
};

export function EmptyState({
  q,
  recovery,
  onClearFilters,
  onIncludeWithoutManual,
  onSearchAllGrades,
}: EmptyStateProps) {
  const btnClass =
    "min-h-11 rounded-lg border border-gray-300 bg-white px-4 py-2 text-sm font-medium text-gray-800 hover:bg-gray-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2";

  const message =
    q.trim() === ""
      ? "No kits with a manual yet"
      : `No kits match "${q}"`;

  return (
    <div className="rounded-xl border border-gray-200 bg-white px-4 py-10 text-center">
      <p className="text-base text-gray-700">{message}</p>
      <div className="mt-6 flex flex-col flex-wrap items-center justify-center gap-3 sm:flex-row">
        {recovery.showClearFilters && (
          <button type="button" onClick={onClearFilters} className={btnClass}>
            Clear filters
          </button>
        )}
        {recovery.showIncludeWithoutManual && (
          <button
            type="button"
            onClick={onIncludeWithoutManual}
            className={btnClass}
          >
            Include kits without a manual
          </button>
        )}
        {recovery.showSearchAllGrades && (
          <button
            type="button"
            onClick={onSearchAllGrades}
            className={btnClass}
          >
            Search all grades
          </button>
        )}
      </div>
    </div>
  );
}