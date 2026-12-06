"use client";

import { useState, useEffect } from "react";

interface Kit {
  id: number;
  name: string;
  name_en: string | null;
  product_code: string;
  brand: string;
  series: string;
  grade: string | null;
  is_gunpla: boolean;
  release_date: string | null;
  image_url: string;
  pdf_url: string | null;
  page_count: number | null;
  crawled_at: string;
}

interface KitsListResponse {
  items: Kit[];
  total: number;
  page: number;
  per_page: number;
}

const apiBase = () =>
  process.env.NEXT_PUBLIC_API_URL ||
  process.env.API_URL ||
  "http://localhost:8080";

const displayTitle = (kit: Kit) => kit.name_en ?? kit.name;

const LoadingSkeleton = () => (
  <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
    {[...Array(8)].map((_, i) => (
      <div key={i} className="card p-0 overflow-hidden">
        <div className="skeleton h-48 w-full" />
        <div className="p-4 space-y-3">
          <div className="skeleton h-6 w-3/4" />
          <div className="skeleton h-4 w-1/2" />
          <div className="skeleton h-4 w-2/3" />
        </div>
      </div>
    ))}
  </div>
);

const ManualIcon = () => (
  <svg
    className="w-4 h-4"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={2}
      d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
    />
  </svg>
);

const ExternalLinkIcon = () => (
  <svg
    className="w-4 h-4"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={2}
      d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"
    />
  </svg>
);

function KitCard({ kit, index }: { kit: Kit; index: number }) {
  const title = displayTitle(kit);
  return (
    <div
      key={kit.id}
      className="card p-0 overflow-hidden group"
      style={{ animationDelay: `${index * 50}ms` }}
    >
      <div className="relative h-48 bg-gray-100 overflow-hidden">
        {kit.image_url && (
          <img
            src={kit.image_url}
            alt={title}
            className="w-full h-full object-cover group-hover:scale-110 transition-transform duration-500"
          />
        )}
        <div className="absolute inset-0 bg-gradient-to-t from-black/50 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity duration-300" />
      </div>

      <div className="p-6">
        <h3 className="text-lg font-bold text-gray-900 mb-1 line-clamp-2 group-hover:text-primary-600 transition-colors">
          {title}
        </h3>
        {kit.name_en && (
          <p className="text-sm text-gray-500 mb-3 line-clamp-2">{kit.name}</p>
        )}

        <div className="flex flex-wrap gap-2 mb-3">
          {kit.grade && (
            <span className="px-2 py-1 bg-blue-100 text-blue-800 text-xs font-semibold rounded-full">
              {kit.grade}
            </span>
          )}
        </div>

        <div className="space-y-2 text-sm text-gray-600 mb-4">
          <div className="flex items-center justify-between">
            <span className="font-medium">Series:</span>
            <span className="text-right">{kit.series}</span>
          </div>
        </div>

        <div className="flex items-center justify-between pt-4 border-t border-gray-100">
          <div className="flex space-x-3">
            <a
              href={kit.image_url}
              target="_blank"
              rel="noopener noreferrer"
              className="flex items-center space-x-1 text-blue-600 hover:text-blue-800 text-sm font-medium transition-colors"
            >
              <ExternalLinkIcon />
              <span>Image</span>
            </a>
            {kit.pdf_url && (
              <a
                href={kit.pdf_url}
                target="_blank"
                rel="noopener noreferrer"
                className="flex items-center space-x-1 text-green-600 hover:text-green-800 text-sm font-medium transition-colors"
              >
                <ManualIcon />
                <span>Manual</span>
              </a>
            )}
          </div>
          {kit.release_date && (
            <span className="text-xs text-gray-400">{kit.release_date}</span>
          )}
        </div>
      </div>
    </div>
  );
}

export default function Home() {
  const [kits, setKits] = useState<Kit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [searchLoading, setSearchLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<Kit[]>([]);
  const [searchTotal, setSearchTotal] = useState(0);
  const [activeSearch, setActiveSearch] = useState("");

  const fetchKits = async (q?: string) => {
    const params = new URLSearchParams();
    if (q?.trim()) {
      params.set("q", q.trim());
    }
    const qs = params.toString();
    const url = `${apiBase()}/api/v1/kits${qs ? `?${qs}` : ""}`;
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error("Failed to fetch kits");
    }
    return (await response.json()) as KitsListResponse;
  };

  useEffect(() => {
    const load = async () => {
      try {
        const data = await fetchKits();
        setKits(data.items);
        setTotal(data.total);
      } catch (err) {
        setError(err instanceof Error ? err.message : "Unknown error");
      } finally {
        setLoading(false);
      }
    };

    load();
  }, []);

  const searchGunpla = async () => {
    if (!searchQuery.trim()) return;

    setSearchLoading(true);
    try {
      const data = await fetchKits(searchQuery);
      setSearchResults(data.items);
      setSearchTotal(data.total);
      setActiveSearch(searchQuery.trim());
    } catch (err) {
      console.error("Search error:", err);
    } finally {
      setSearchLoading(false);
    }
  };

  if (loading) {
    return (
      <div className="min-h-screen bg-gradient-to-br from-slate-50 via-blue-50 to-indigo-50">
        <div className="container mx-auto px-4 py-8">
          <div className="text-center mb-12">
            <div className="inline-flex items-center space-x-3 mb-6">
              <div className="w-12 h-12 bg-primary-600 rounded-xl flex items-center justify-center animate-pulse-soft">
                <span className="text-2xl">🤖</span>
              </div>
              <div className="skeleton h-8 w-48" />
            </div>
            <div className="skeleton h-4 w-64 mx-auto mb-2" />
            <div className="skeleton h-4 w-48 mx-auto" />
          </div>
          <LoadingSkeleton />
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-gradient-to-br from-slate-50 via-blue-50 to-indigo-50">
      <header className="glass border-b border-white/20 sticky top-0 z-40">
        <div className="container mx-auto px-4 sm:px-6 lg:px-8">
          <div className="flex justify-between items-center py-4">
            <div className="flex items-center space-x-3">
              <div className="w-10 h-10 gradient-gundam rounded-xl flex items-center justify-center">
                <span className="text-xl">🤖</span>
              </div>
              <div>
                <h1 className="text-2xl font-bold text-gradient">
                  Gunpla Platform
                </h1>
                <p className="text-sm text-gray-600">
                  Build Instructions & Model Database
                </p>
              </div>
            </div>
            <div className="hidden sm:flex space-x-3">
              <button className="btn-secondary text-sm">Add Model</button>
              <button className="btn-primary text-sm">Run Scraper</button>
            </div>
          </div>
        </div>
      </header>

      <div className="bg-gradient-to-r from-primary-600 via-blue-600 to-indigo-600 text-white">
        <div className="container mx-auto px-4 sm:px-6 lg:px-8 py-16">
          <div className="max-w-4xl mx-auto text-center">
            <h2 className="text-4xl md:text-5xl font-bold mb-6">
              Find Your Perfect
              <span className="block text-yellow-300">Gundam Kit</span>
            </h2>
            <p className="text-xl text-blue-100 mb-8 max-w-2xl mx-auto">
              Search thousands of Gunpla models and access their build
              instructions instantly
            </p>

            <div className="max-w-2xl mx-auto">
              <div className="flex gap-4">
                <input
                  type="text"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  onKeyPress={(e) => e.key === "Enter" && searchGunpla()}
                  placeholder="Search by model name, series, or grade..."
                  className="flex-1 px-6 py-4 text-lg border border-gray-300 rounded-xl focus:ring-4 focus:ring-blue-100 focus:border-blue-500 transition-all"
                />
                <button
                  onClick={searchGunpla}
                  disabled={searchLoading}
                  className="px-8 py-4 bg-blue-600 hover:bg-blue-700 disabled:bg-blue-400 text-white font-semibold rounded-xl transition-all transform hover:scale-105 focus:ring-4 focus:ring-blue-200"
                >
                  {searchLoading ? "Searching..." : "Search"}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      {searchResults.length > 0 && (
        <div className="container mx-auto px-4 sm:px-6 lg:px-8 py-8">
          <div className="flex items-center justify-between mb-6">
            <h3 className="text-2xl font-bold text-gray-900">
              Search Results
              {activeSearch && (
                <span className="text-gray-500 font-normal text-lg ml-2">
                  for &quot;{activeSearch}&quot;
                </span>
              )}
              <span className="ml-3 bg-primary-100 text-primary-700 px-3 py-1 rounded-full text-sm font-medium">
                {searchTotal}
              </span>
            </h3>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6 mb-8">
            {searchResults.map((kit, index) => (
              <KitCard key={kit.id} kit={kit} index={index} />
            ))}
          </div>
        </div>
      )}

      <main className="container mx-auto px-4 sm:px-6 lg:px-8 py-8">
        {error ? (
          <div className="bg-red-50 border border-red-200 rounded-2xl p-6 mb-8 animate-slide-up">
            <div className="flex">
              <div className="flex-shrink-0">
                <span className="text-red-500 text-xl">⚠️</span>
              </div>
              <div className="ml-4">
                <h3 className="text-lg font-medium text-red-800">
                  Error Loading Models
                </h3>
                <div className="mt-2 text-red-700">
                  <p>{error}</p>
                  <p className="mt-2 text-sm">
                    Make sure the API server is running on http://localhost:8080
                  </p>
                </div>
              </div>
            </div>
          </div>
        ) : kits.length === 0 ? (
          <div className="text-center py-16">
            <div className="text-8xl mb-6">🤖</div>
            <h3 className="text-2xl font-bold text-gray-900 mb-4">
              No Gunpla Models Found
            </h3>
            <p className="text-gray-600 mb-8 max-w-md mx-auto">
              Start by running the scraper to collect Gunpla data from Bandai's
              manual catalog.
            </p>
            <button className="btn-primary">Run Scraper</button>
          </div>
        ) : (
          <div className="animate-slide-up">
            <div className="flex justify-between items-center mb-8">
              <div>
                <h2 className="text-3xl font-bold text-gray-900">
                  Gunpla Collection
                </h2>
                <p className="text-gray-600 mt-1">
                  {total} models available with build instructions
                </p>
              </div>
              <div className="flex space-x-3">
                <select className="input-primary py-2 text-sm">
                  <option>All Series</option>
                  <option>Mobile Suit Gundam</option>
                  <option>Gundam Wing</option>
                  <option>Gundam SEED</option>
                  <option>Iron-Blooded Orphans</option>
                </select>
                <select className="input-primary py-2 text-sm">
                  <option>All Grades</option>
                  <option>HG</option>
                  <option>RG</option>
                  <option>MG</option>
                  <option>PG</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
              {kits.map((kit, index) => (
                <KitCard key={kit.id} kit={kit} index={index} />
              ))}
            </div>
          </div>
        )}
      </main>

      <footer className="bg-gray-900 text-white mt-16">
        <div className="container mx-auto px-4 sm:px-6 lg:px-8 py-8">
          <div className="text-center">
            <div className="flex items-center justify-center space-x-3 mb-4">
              <div className="w-8 h-8 gradient-gundam rounded-lg flex items-center justify-center">
                <span className="text-sm">🤖</span>
              </div>
              <span className="text-lg font-bold">Gunpla Platform</span>
            </div>
            <p className="text-gray-400 text-sm">
              Building the future of Gunpla documentation, one model at a time.
            </p>
          </div>
        </div>
      </footer>
    </div>
  );
}