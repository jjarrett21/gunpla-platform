"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { nextHeaderVisible } from "../../lib/header";

const SearchIcon = () => (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
    aria-hidden="true"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={2}
      d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"
    />
  </svg>
);

export function SiteHeader() {
  const pathname = usePathname();
  const [visible, setVisible] = useState(true);
  const prevYRef = useRef(0);
  const visibleRef = useRef(true);
  const frameRef = useRef<number | null>(null);
  const headerRef = useRef<HTMLElement>(null);

  useEffect(() => {
    visibleRef.current = visible;
  }, [visible]);

  useEffect(() => {
    prevYRef.current = window.scrollY;

    const onScroll = () => {
      if (frameRef.current !== null) return;
      frameRef.current = requestAnimationFrame(() => {
        frameRef.current = null;
        const y = window.scrollY;
        // Keep the header in view while it holds keyboard focus.
        if (headerRef.current?.contains(document.activeElement)) {
          prevYRef.current = y;
          setVisible(true);
          return;
        }
        // Move the baseline only past the jitter threshold, so slow sustained scrolls accumulate.
        if (y < 64 || Math.abs(y - prevYRef.current) > 8) {
          const next = nextHeaderVisible(prevYRef.current, y, visibleRef.current);
          prevYRef.current = y;
          setVisible(next);
        }
      });
    };

    window.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      if (frameRef.current !== null) cancelAnimationFrame(frameRef.current);
    };
  }, []);

  if (pathname.endsWith("/build")) {
    return null;
  }

  const isHome = pathname === "/";

  return (
    <header
      ref={headerRef}
      onFocus={() => setVisible(true)}
      data-site-header
      className={`sticky top-0 z-40 h-14 bg-white border-b border-gray-200 transition-transform motion-reduce:transition-none ${
        visible ? "translate-y-0" : "-translate-y-full"
      }`}
    >
      <div className="container mx-auto flex h-full items-center justify-between px-4 sm:px-6 lg:px-8">
        <Link
          href="/"
          className="inline-flex min-h-11 items-center text-lg font-bold text-gradient focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2 rounded-sm"
        >
          Gunpla Platform
        </Link>
        {!isHome && (
          <Link
            href="/"
            aria-label="Search kits"
            className="flex h-10 w-10 items-center justify-center rounded-lg text-gray-700 hover:bg-gray-100 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2"
          >
            <SearchIcon />
          </Link>
        )}
      </div>
    </header>
  );
}