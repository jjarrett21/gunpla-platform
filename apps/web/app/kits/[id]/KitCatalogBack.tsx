"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { CATALOG_URL_KEY, catalogHref } from "../../../lib/kitPage";

export function KitCatalogBack() {
  const [href, setHref] = useState("/");

  useEffect(() => {
    try {
      setHref(catalogHref(sessionStorage.getItem(CATALOG_URL_KEY)));
    } catch {
      setHref("/");
    }
  }, []);

  return (
    <Link
      href={href}
      className="inline-flex min-h-11 items-center text-sm font-medium text-primary-700 hover:text-primary-900 focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2 rounded-sm"
    >
      ← Back to catalog
    </Link>
  );
}
