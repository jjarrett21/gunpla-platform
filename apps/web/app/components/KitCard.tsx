import Link from "next/link";
import type { ReactNode } from "react";
import { displayTitle, type Kit } from "../../lib/api";

function KitCardTextBlock({
  title,
  status,
}: {
  title: ReactNode;
  status: ReactNode;
}) {
  return (
    <div className="flex flex-1 flex-col gap-1 p-3">
      <h3 className="line-clamp-2 min-h-[2lh] text-sm font-semibold leading-5 text-gray-900">
        {title}
      </h3>
      <p className="text-xs leading-4 text-gray-500">{status}</p>
    </div>
  );
}

export function KitCard({ kit }: { kit: Kit }) {
  const title = displayTitle(kit);
  return (
    <Link
      href={`/kits/${kit.id}`}
      data-testid="kit-card"
      className="flex flex-col overflow-hidden rounded-xl border border-gray-200 bg-white shadow-sm focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-600 focus-visible:ring-offset-2"
    >
      <div className="relative aspect-[4/3] overflow-hidden bg-gray-100">
        {kit.image_url ? (
          <img
            src={kit.image_url}
            alt=""
            loading="lazy"
            className="h-full w-full object-contain"
          />
        ) : null}
        {kit.grade ? (
          <span
            data-grade-badge
            className="absolute left-2 top-2 rounded-md bg-black/70 px-2 py-0.5 text-xs font-semibold text-white"
          >
            {kit.grade}
          </span>
        ) : null}
      </div>
      <KitCardTextBlock title={title} status={kit.has_manual ? "Manual" : "Coming soon"} />
    </Link>
  );
}

export function KitCardSkeleton() {
  return (
    <div
      data-testid="kit-card-skeleton"
      className="flex flex-col overflow-hidden rounded-xl border border-gray-200 bg-white shadow-sm"
      aria-hidden="true"
    >
      <div className="relative aspect-[4/3] bg-gray-100">
        <div className="h-full w-full animate-pulse bg-gray-200" />
      </div>
      <KitCardTextBlock
        title={
          <span className="relative block">
            <span className="invisible">
              Placeholder title line
              <br />
              Second line
            </span>
            <span className="absolute inset-0 animate-pulse rounded bg-gray-200" />
          </span>
        }
        status={
          <span className="relative inline-block leading-none">
            <span className="invisible">Manual</span>
            <span className="absolute inset-0 animate-pulse rounded bg-gray-200" />
          </span>
        }
      />
    </div>
  );
}