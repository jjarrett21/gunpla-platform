"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { loadProgress } from "../../../lib/progress";

export function KitBuildActions({
  kitId,
  hasManual,
}: {
  kitId: number;
  hasManual: boolean;
}) {
  const [continueStep, setContinueStep] = useState<number | null>(null);

  useEffect(() => {
    const seq = loadProgress(kitId);
    if (seq !== null && seq > 0) {
      setContinueStep(seq + 1);
    } else {
      setContinueStep(null);
    }
  }, [kitId]);

  if (!hasManual) {
    return (
      <p className="text-gray-600 text-lg font-medium">Manual coming soon</p>
    );
  }

  return (
    <div className="flex flex-col sm:flex-row gap-4">
      <Link
        href={`/kits/${kitId}/build`}
        className="inline-flex justify-center items-center px-6 py-3 bg-primary-600 hover:bg-primary-700 text-white font-semibold rounded-xl transition-colors"
      >
        Start building
      </Link>
      {continueStep !== null && (
        <Link
          href={`/kits/${kitId}/build?step=${continueStep}`}
          className="inline-flex justify-center items-center px-6 py-3 bg-white border border-gray-300 hover:bg-gray-50 text-gray-900 font-semibold rounded-xl transition-colors"
        >
          Continue from step {continueStep}
        </Link>
      )}
    </div>
  );
}