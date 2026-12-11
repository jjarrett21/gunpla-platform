"use client";

import Link from "next/link";
import { useEffect, useState } from "react";

export function KitCatalogBack() {
  const [useBack, setUseBack] = useState(false);

  useEffect(() => {
    try {
      const ref = document.referrer;
      if (ref === "") {
        setUseBack(false);
        return;
      }
      const origin = window.location.origin;
      setUseBack(ref.startsWith(origin));
    } catch {
      setUseBack(false);
    }
  }, []);

  const className =
    "inline-flex min-h-11 items-center text-sm font-medium text-primary-700 hover:text-primary-900 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2 rounded-sm";

  if (useBack) {
    return (
      <button type="button" onClick={() => history.back()} className={className}>
        ← Back to catalog
      </button>
    );
  }

  return (
    <Link href="/" className={className}>
      ← Back to catalog
    </Link>
  );
}