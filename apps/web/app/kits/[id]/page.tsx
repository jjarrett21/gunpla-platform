import Link from "next/link";
import { notFound } from "next/navigation";
import {
  KitNotFoundError,
  displayTitle,
  fetchKit,
} from "../../../lib/api";
import { KitBuildActions } from "./KitBuildActions";

export const metadata = {
  robots: { index: false },
};

type PageProps = {
  params: Promise<{ id: string }>;
};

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

  return (
    <div className="min-h-screen bg-gradient-to-br from-slate-50 via-blue-50 to-indigo-50">
      <header className="glass border-b border-white/20">
        <div className="container mx-auto px-4 sm:px-6 lg:px-8 py-4">
          <Link
            href="/"
            className="text-sm font-medium text-primary-700 hover:text-primary-900"
          >
            ← Back to catalog
          </Link>
        </div>
      </header>

      <main className="container mx-auto px-4 sm:px-6 lg:px-8 py-10 max-w-3xl">
        <div className="card overflow-hidden">
          <div className="relative aspect-square max-h-96 bg-gray-100">
            {kit.image_url ? (
              <img
                src={kit.image_url}
                alt={title}
                className="w-full h-full object-contain"
              />
            ) : (
              <span className="absolute inset-0 flex items-center justify-center text-4xl font-black text-gray-300">
                {kit.grade ?? "KIT"}
              </span>
            )}
          </div>

          <div className="p-8 space-y-6">
            <div>
              <h1 className="text-3xl font-bold text-gray-900">{title}</h1>
              {kit.name_en && (
                <p className="text-gray-500 mt-2">{kit.name}</p>
              )}
              {kit.grade && (
                <span className="inline-block mt-4 px-3 py-1 bg-blue-100 text-blue-800 text-sm font-semibold rounded-full">
                  {kit.grade}
                </span>
              )}
            </div>

            <KitBuildActions kitId={kit.id} hasManual={kit.has_manual} />
          </div>
        </div>
      </main>
    </div>
  );
}