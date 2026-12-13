"use client";

type SearchBoxProps = {
  value: string;
  onChange: (value: string) => void;
  onEnter: () => void;
  onClear: () => void;
};

export function SearchBox({ value, onChange, onEnter, onClear }: SearchBoxProps) {
  return (
    <div className="relative w-full">
      <input
        type="search"
        enterKeyHint="search"
        aria-label="Search kits"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onEnter();
          }
        }}
        placeholder="Search kits…"
        className="w-full min-h-11 rounded-lg border border-gray-300 bg-white py-2.5 pl-4 pr-11 text-base text-gray-900 [&::-webkit-search-cancel-button]:appearance-none focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2"
      />
      {value !== "" && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={onClear}
          className="absolute right-1 top-1/2 flex h-11 min-w-11 -translate-y-1/2 items-center justify-center rounded-lg text-gray-500 hover:bg-gray-100 hover:text-gray-800 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2"
        >
          <span aria-hidden="true" className="text-xl leading-none">
            ×
          </span>
        </button>
      )}
    </div>
  );
}