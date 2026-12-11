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
  const tickingRef = useRef(false);

  useEffect(() => {
    visibleRef.current = visible;
  }, [visible]);

  useEffect(() => {
    prevYRef.current = window.scrollY;

    const onScroll = () => {
      if (tickingRef.current) return;
      tickingRef.current = true;
      requestAnimationFrame(() => {
        const y = window.scrollY;
        const prevY = prevYRef.current;
        const next = nextHeaderVisible(prevY, y, visibleRef.current);
        prevYRef.current = y;
        tickingRef.current = false;
        setVisible((current) => (current === next ? current : next));
      });
    };

    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  if (pathname.endsWith("/build")) {
    return null;
  }

  const isHome = pathname === "/";

  return (
    <header
      data-site-header
      className={`sticky top-0 z-40 h-14 bg-white border-b border-gray-200 transition-transform motion-reduce:transition-none ${
        visible ? "translate-y-0" : "-translate-y-full"
      }`}
    >
      <div className="container mx-auto flex h-full items-center justify-between px-4 sm:px-6 lg:px-8">
        <Link
          href="/"
          className="text-lg font-bold text-gradient focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2 rounded-sm"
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