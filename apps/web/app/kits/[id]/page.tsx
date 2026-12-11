import { notFound } from "next/navigation";
import {
  KitNotFoundError,
  displayTitle,
  fetchKit,
} from "../../../lib/api";
import { kitBuildAvailable } from "../../../lib/kitPage";
import { KitBuildActions } from "./KitBuildActions";
import { KitCatalogBack } from "./KitCatalogBack";

export const metadata = {
  robots: { index: false },
};

type PageProps = {
  params: Promise<{ id: string }>;
};

function formatReleaseDate(iso: string | null): string | null {
  if (iso === null || iso === "") {
    return null;
  }
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) {
    return iso;
  }
  return d.toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export default async function KitPage({ params }: PageProps) {
  const { id } = await params;
  const kitId = Number(id);
  if (!Number.isInteger(kitId) || kitId <= 0) {
    notFound();
  }

  let kit;
  try {
    kit = await fetchKit(kitId);
  } catch (error) {
    if (error instanceof KitNotFoundError) {
      notFound();
    }
    throw error;
  }

  const title = displayTitle(kit);
  const showJapaneseName = kit.name_en !== null && kit.name !== kit.name_en;
  const releaseLabel = formatReleaseDate(kit.release_date);
  const buildAvailable = kitBuildAvailable(kit);

  const facts: { term: string; value: string }[] = [];
  if (kit.grade) {
    facts.push({ term: "Grade", value: kit.grade });
  }
  if (kit.series) {
    facts.push({ term: "Series", value: kit.series });
  }
  if (releaseLabel) {
    facts.push({ term: "Release", value: releaseLabel });
  }
  if (kit.step_count > 0) {
    facts.push({ term: "Manual", value: `${kit.step_count} steps` });
  }

  return (
    <main className="min-h-screen bg-gray-50 pb-[calc(5.5rem+env(safe-area-inset-bottom))] sm:pb-8">
      <div className="container mx-auto max-w-3xl px-4 py-4 sm:px-6 sm:py-8 lg:px-8">
        <div className="mb-4">
          <KitCatalogBack />
        </div>

        <div className="-mx-4 aspect-square w-[calc(100%+2rem)] bg-gray-100 sm:mx-0 sm:aspect-[4/3] sm:w-full sm:max-h-96 sm:rounded-xl sm:overflow-hidden">
          {kit.image_url ? (
            <img
              src={kit.image_url}
              alt={title}
              className="h-full w-full object-contain"
            />
          ) : (
            <span className="flex h-full w-full items-center justify-center text-4xl font-black text-gray-300">
              {kit.grade ?? "KIT"}
            </span>
          )}
        </div>

        <div className="mt-6 space-y-6">
          <div>
            <h1 className="text-2xl font-bold text-gray-900 sm:text-3xl">
              {title}
            </h1>
            {showJapaneseName && (
              <p className="mt-2 text-gray-600">{kit.name}</p>
            )}
          </div>

          {facts.length > 0 && (
            <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
              {facts.map(({ term, value }) => (
                <div key={term} className="contents">
                  <dt className="font-medium text-gray-500">{term}</dt>
                  <dd className="text-gray-900">{value}</dd>
                </div>
              ))}
            </dl>
          )}

          <KitBuildActions
            kitId={kit.id}
            stepCount={kit.step_count}
            pdfUrl={kit.pdf_url}
            buildAvailable={buildAvailable}
          />
        </div>
      </div>
    </main>
  );
}