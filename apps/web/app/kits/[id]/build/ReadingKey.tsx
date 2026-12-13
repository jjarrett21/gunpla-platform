"use client";

import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { KEY_SYMBOLS, PART_CODES, PLASTICS, WARNINGS } from "../../../../lib/readingKey";

const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round", strokeLinejoin: "round" } as const;

// Simple lookalikes of the manual's symbols, drawn here rather than copied from the manuals.
const ICONS: Record<string, ReactNode> = {
  glue: <path {...stroke} d="M6 26c6-2 12-8 20-20M20 6l6 6" />,
  sticker: (
    <>
      <rect {...stroke} x="5" y="5" width="22" height="22" rx="2" />
      <text x="16" y="21" textAnchor="middle" fontSize="13" fill="currentColor">ア</text>
    </>
  ),
  decal: (
    <>
      <circle {...stroke} cx="16" cy="16" r="11" />
      <text x="16" y="21" textAnchor="middle" fontSize="13" fontWeight="700" fill="currentColor">A</text>
    </>
  ),
  "other-side": (
    <>
      <path d="M16 4l12 12-12 12L4 16z" fill="currentColor" />
      <path d="M11 16h10M18 12l4 4-4 4" stroke="white" strokeWidth="2" fill="none" />
    </>
  ),
  "both-sides": (
    <>
      <rect x="4" y="5" width="24" height="22" rx="2" fill="currentColor" />
      <path d="M8 16h5M11 13l3 3-3 3M24 16h-5M21 13l-3 3 3 3" stroke="white" strokeWidth="2" fill="none" />
    </>
  ),
  direction: (
    <>
      <rect x="6" y="4" width="20" height="24" rx="2" fill="currentColor" />
      <path d="M16 9v10" stroke="white" strokeWidth="3" strokeLinecap="round" />
      <circle cx="16" cy="23.5" r="1.8" fill="white" />
    </>
  ),
  screw: (
    <>
      <path {...stroke} d="M8 24l12-12M18 8l6 6M5 27l3-3" />
      <path {...stroke} d="M23 4l2 4M27 6l-3 3" />
    </>
  ),
  cut: (
    <>
      <path {...stroke} d="M6 6l14 14M26 6L12 20" />
      <circle {...stroke} cx="9" cy="24" r="3" />
      <circle {...stroke} cx="23" cy="24" r="3" />
    </>
  ),
  count: (
    <text x="16" y="22" textAnchor="middle" fontSize="15" fontWeight="700" fill="currentColor">×2</text>
  ),
  first: (
    <>
      <circle {...stroke} cx="16" cy="16" r="11" />
      <circle cx="21" cy="10" r="4" fill="currentColor" />
    </>
  ),
  after: (
    <>
      <circle cx="16" cy="16" r="11" fill="currentColor" />
      <circle cx="10" cy="22" r="4" fill="white" stroke="currentColor" strokeWidth="1.5" />
    </>
  ),
  rotate: (
    <>
      <path {...stroke} d="M7 20a10 6 0 1 0 4-7" />
      <path {...stroke} d="M7 14l4-1-1 4" />
      <text x="17" y="13" textAnchor="middle" fontSize="8" fontWeight="700" fill="currentColor">180°</text>
    </>
  ),
  choose: (
    <>
      <rect {...stroke} x="5" y="5" width="22" height="22" rx="2" />
      <path d="M5 27L27 5V27z" fill="currentColor" />
    </>
  ),
  "mirror-move": (
    <>
      <path {...stroke} d="M10 6c-5 6-5 14 0 20M8 22l2 4 3-3" />
      <path {...stroke} d="M22 6c5 6 5 14 0 20M24 22l-2 4-3-3" />
    </>
  ),
};

export function ReadingKey({ onClose }: { onClose: () => void }) {
  const closeRef = useRef<HTMLButtonElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);

  // Keep Tab and Shift+Tab cycling between the dialog's two stops (close button, scrollable body).
  const trapTab = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "Tab") return;
    const first = closeRef.current;
    const last = bodyRef.current;
    if (!first || !last) return;
    const active = document.activeElement;
    if (event.shiftKey && (active === first || !last.parentElement?.contains(active))) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && active === last) {
      event.preventDefault();
      first.focus();
    }
  };

  useEffect(() => {
    closeRef.current?.focus();
  }, []);

  return (
    <div
      className="fixed inset-0 z-50 flex items-end justify-center bg-black/70 sm:items-center sm:p-4"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="reading-key-title"
        onKeyDown={trapTab}
        className="flex max-h-[85dvh] w-full flex-col rounded-t-2xl bg-white text-gray-900 shadow-xl sm:max-w-lg sm:rounded-2xl"
      >
        <div className="flex shrink-0 items-center justify-between border-b border-gray-200 px-4 py-3">
          <h2 id="reading-key-title" className="text-base font-semibold">
            How to read this
          </h2>
          <button
            ref={closeRef}
            type="button"
            onClick={onClose}
            aria-label="Close guide"
            className="flex h-10 w-10 items-center justify-center rounded-lg text-xl text-gray-600 hover:bg-gray-100 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600"
          >
            ✕
          </button>
        </div>
        <div
          ref={bodyRef}
          tabIndex={0}
          aria-label="Guide contents"
          className="overflow-y-auto overscroll-contain px-4 pb-6 pt-2 focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary-600"
        >
          <section>
            <h3 className="mt-3 mb-2 text-sm font-semibold uppercase tracking-wide text-gray-500">Part codes</h3>
            <dl className="space-y-2">
              {PART_CODES.map((p) => (
                <div key={p.code} className="flex items-baseline gap-3">
                  <dt className="w-16 shrink-0 font-mono text-sm font-semibold">
                    {p.code === "5" ? <span className="inline-block border border-gray-900 px-1">5</span> : p.code}
                  </dt>
                  <dd className="text-sm">{p.english}</dd>
                </div>
              ))}
            </dl>
          </section>
          <section>
            <h3 className="mt-5 mb-2 text-sm font-semibold uppercase tracking-wide text-gray-500">Symbols</h3>
            <ul className="space-y-3">
              {KEY_SYMBOLS.map((s) => (
                <li key={s.id} className="flex items-center gap-3">
                  <svg viewBox="0 0 32 32" className="h-8 w-8 shrink-0" aria-hidden="true">
                    {ICONS[s.id]}
                  </svg>
                  <div className="min-w-0">
                    <p className="text-sm">{s.english}</p>
                    <p lang="ja" className="text-xs text-gray-500">{s.japanese}</p>
                  </div>
                </li>
              ))}
            </ul>
          </section>
          <section>
            <h3 className="mt-5 mb-2 text-sm font-semibold uppercase tracking-wide text-gray-500">Warnings and plastics</h3>
            <ul className="list-disc space-y-1 pl-5 text-sm">
              {WARNINGS.map((w) => (
                <li key={w}>{w}</li>
              ))}
            </ul>
            <dl className="mt-3 space-y-1">
              {PLASTICS.map((p) => (
                <div key={p.code} className="flex items-baseline gap-3">
                  <dt className="w-16 shrink-0 font-mono text-sm font-semibold">{p.code}</dt>
                  <dd className="text-sm">{p.english}</dd>
                </div>
              ))}
            </dl>
          </section>
        </div>
      </div>
    </div>
  );
}
