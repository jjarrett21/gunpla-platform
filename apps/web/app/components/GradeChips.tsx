"use client";

import { GRADES, type SearchState } from "../../lib/search";

type GradeChipsProps = {
  state: SearchState;
  onChange: (patch: Partial<SearchState>) => void;
  // Toggles against the latest intended state, so two quick taps cancel out.
  onToggleManual: () => void;
};

const chipBase =
  "shrink-0 min-h-11 rounded-full px-4 py-2 text-sm font-medium transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2";

export function GradeChips({ state, onChange, onToggleManual }: GradeChipsProps) {
  const allActive = state.grade === null;

  return (
    <div className="-mx-4 flex gap-2 overflow-x-auto px-4 pb-1 sm:mx-0 sm:px-0">
      <button
        type="button"
        aria-pressed={allActive}
        onClick={() => onChange({ grade: null })}
        className={`${chipBase} ${
          allActive
            ? "bg-primary-600 text-white"
            : "bg-gray-100 text-gray-800 hover:bg-gray-200"
        }`}
      >
        All
      </button>
      {GRADES.map((grade) => {
        const active = state.grade === grade;
        return (
          <button
            key={grade}
            type="button"
            aria-pressed={active}
            onClick={() => onChange({ grade: active ? null : grade })}
            className={`${chipBase} ${
              active
                ? "bg-primary-600 text-white"
                : "bg-gray-100 text-gray-800 hover:bg-gray-200"
            }`}
          >
            {grade}
          </button>
        );
      })}
      <button
        type="button"
        aria-pressed={state.manual}
        onClick={onToggleManual}
        className={`${chipBase} ${
          state.manual
            ? "bg-green-600 text-white"
            : "bg-gray-100 text-gray-800 hover:bg-gray-200"
        }`}
      >
        Manual ready
      </button>
    </div>
  );
}