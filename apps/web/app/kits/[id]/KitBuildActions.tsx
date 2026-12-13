"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { buildCta } from "../../../lib/kitPage";
import { loadProgress } from "../../../lib/progress";

const primaryButtonClass =
  "flex w-full min-h-11 items-center justify-center rounded-xl bg-primary-600 px-6 py-3 text-center font-semibold text-white hover:bg-primary-700 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2";

export function KitBuildActions({
  kitId,
  stepCount,
  pdfUrl,
  buildAvailable,
}: {
  kitId: number;
  stepCount: number;
  pdfUrl: string | null;
  buildAvailable: boolean;
}) {
  const [mounted, setMounted] = useState(false);
  const [seq, setSeq] = useState<number | null>(null);

  useEffect(() => {
    setMounted(true);
    setSeq(loadProgress(kitId));
  }, [kitId]);

  const progressSeq = mounted ? seq : null;
  const cta = buildCta(kitId, buildAvailable, progressSeq, stepCount);

  const pdfLink =
    pdfUrl !== null && pdfUrl !== "" ? (
      <a
        href={pdfUrl}
        target="_blank"
        rel="noopener noreferrer"
        className="inline-flex min-h-11 items-center text-sm font-medium text-primary-700 underline underline-offset-2 hover:text-primary-900 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2 rounded-sm"
      >
        View instruction manual (PDF)
      </a>
    ) : null;

  if (!buildAvailable) {
    return (
      <div className="space-y-3">
        <p className="text-lg font-medium text-gray-600">Manual coming soon</p>
        {pdfLink}
      </div>
    );
  }

  const bar = cta !== null && (
    <div className="fixed inset-x-0 bottom-0 z-30 border-t border-gray-200 bg-white/95 p-4 backdrop-blur-sm pb-[max(1rem,env(safe-area-inset-bottom))] sm:static sm:z-auto sm:border-0 sm:bg-transparent sm:p-0 sm:backdrop-blur-none">
      <Link href={cta.href} className={primaryButtonClass}>
        {cta.label}
      </Link>
    </div>
  );

  return (
    <div className="space-y-4">
      {pdfLink}
      {bar}
    </div>
  );
}