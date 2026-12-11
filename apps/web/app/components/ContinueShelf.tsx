"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { displayTitle, fetchKitsByIds, type Kit } from "../../lib/api";
import { listProgress } from "../../lib/progress";
import { shelfEntries } from "../../lib/shelf";

export function ContinueShelf() {
  const [entries, setEntries] = useState<{ kit: Kit; step: number }[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    const progress = listProgress();
    if (progress.length === 0) {
      setLoading(false);
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const kits = await fetchKitsByIds(progress.map((p) => p.kitId));
        if (!cancelled) {
          setEntries(shelfEntries(progress, kits));
        }
      } catch {
        if (!cancelled) {
          setEntries([]);
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  if (loading || entries.length === 0) {
    return null;
  }

  return (
    <section aria-labelledby="continue-heading" className="mb-8">
      <h2 id="continue-heading" className="mb-3 text-lg font-bold text-gray-900">
        Continue building
      </h2>
      <div className="-mx-4 flex gap-3 overflow-x-auto px-4 pb-1 sm:mx-0 sm:px-0">
        {entries.map(({ kit, step }) => {
          const m = kit.step_count > 0 ? kit.step_count : step;
          const title = displayTitle(kit);
          return (
            <Link
              key={kit.id}
              href={`/kits/${kit.id}/build?step=${step}`}
              className="flex w-40 shrink-0 flex-col overflow-hidden rounded-xl border border-gray-200 bg-white shadow-sm focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2 sm:w-44"
            >
              <div className="aspect-[4/3] bg-gray-100">
                {kit.image_url ? (
                  <img
                    src={kit.image_url}
                    alt=""
                    loading="lazy"
                    className="h-full w-full object-contain"
                  />
                ) : null}
              </div>
              <div className="p-2">
                <p className="line-clamp-2 text-xs font-semibold text-gray-900">
                  {title}
                </p>
                <p className="mt-1 text-xs text-primary-600">
                  Step {step} of {m}
                </p>
              </div>
            </Link>
          );
        })}
      </div>
    </section>
  );
}