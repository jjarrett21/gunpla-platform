"use client";

import Link from "next/link";
import { useState, useEffect, useRef } from "react";
import { hasMoreItems, shouldApplyFetchResult } from "../lib/kitsUi";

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
  has_manual: boolean;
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

function KitCard({ kit, index }: { kit: Kit; index: number }) {
  const title = displayTitle(kit);
  return (
    <Link
      href={`/kits/${kit.id}`}
      className="card p-0 overflow-hidden group block"
      style={{ animationDelay: `${index * 50}ms` }}
    >
      <div className="relative h-48 bg-gray-100 overflow-hidden">
        <span className="absolute inset-0 flex items-center justify-center text-4xl font-black text-gray-300">
          {kit.grade ?? "KIT"}
        </span>
        {kit.image_url && (
          <img
            src={kit.image_url}
            alt={title}
            onError={(e) => {
              e.currentTarget.style.display = "none";
            }}
            className="relative w-full h-full object-cover group-hover:scale-110 transition-transform duration-500"
          />
        )}
        <div className="absolute inset-0 bg-gradient-to-t from-black/50 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity duration-300" />
        {kit.has_manual && (
          <span className="absolute top-3 right-3 px-2 py-1 bg-green-600 text-white text-xs font-bold rounded-full shadow">
            Manual ready
          </span>
        )}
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
            {kit.pdf_url && (
              <span
                role="link"
                onClick={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  window.open(kit.pdf_url!, "_blank", "noopener,noreferrer");
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    e.stopPropagation();
                    window.open(kit.pdf_url!, "_blank", "noopener,noreferrer");
                  }
                }}
                tabIndex={0}
                className="flex items-center space-x-1 text-green-600 hover:text-green-800 text-sm font-medium transition-colors cursor-pointer"
              >
                <ManualIcon />
                <span>Manual</span>
              </span>
            )}
          </div>
          {kit.release_date && (
            <span className="text-xs text-gray-400">{kit.release_date}</span>
          )}
        </div>
      </div>
    </Link>
  );
}

export default function Home() {
  const [kits, setKits] = useState<Kit[]>([]);
  const [total, setTotal] = useState(0);
  const [collectionPage, setCollectionPage] = useState(1);
  const [loading, setLoading] = useState(true);
  const [collectionLoadingMore, setCollectionLoadingMore] = useState(false);

  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<Kit[]>([]);
  const [searchTotal, setSearchTotal] = useState(0);
  const [searchPage, setSearchPage] = useState(1);
  const [activeSearch, setActiveSearch] = useState("");
  const [searchLoading, setSearchLoading] = useState(false);
  const [searchLoadingMore, setSearchLoadingMore] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [searchPerformed, setSearchPerformed] = useState(false);

  const [error, setError] = useState<string | null>(null);

  const collectionRequestId = useRef(0);
  const searchRequestId = useRef(0);

  const fetchKitsPage = async (params: {
    q?: string;
    page: number;
  }): Promise<KitsListResponse> => {
    const searchParams = new URLSearchParams();
    if (params.q?.trim()) {
      searchParams.set("q", params.q.trim());
    }
    searchParams.set("page", String(params.page));
    const url = `${apiBase()}/api/v1/kits?${searchParams.toString()}`;
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error("Failed to fetch kits");
    }
    return (await response.json()) as KitsListResponse;
  };

  useEffect(() => {
    const requestId = ++collectionRequestId.current;
    const load = async () => {
      try {
        const data = await fetchKitsPage({ page: 1 });
        if (!shouldApplyFetchResult(requestId, collectionRequestId.current)) {
          return;
        }
        setKits(data.items);
        setTotal(data.total);
        setCollectionPage(data.page);
      } catch (err) {
        if (!shouldApplyFetchResult(requestId, collectionRequestId.current)) {
          return;
        }
        setError(err instanceof Error ? err.message : "Unknown error");
      } finally {
        if (shouldApplyFetchResult(requestId, collectionRequestId.current)) {
          setLoading(false);
        }
      }
    };

    load();
  }, []);

  const loadMoreCollection = async () => {
    setCollectionLoadingMore(true);
    const requestId = ++collectionRequestId.current;
    try {
      const nextPage = collectionPage + 1;
      const data = await fetchKitsPage({ page: nextPage });
      if (!shouldApplyFetchResult(requestId, collectionRequestId.current)) {
        return;
      }
      setKits((prev) => [...prev, ...data.items]);
      setTotal(data.total);
      setCollectionPage(data.page);
    } catch (err) {
      if (!shouldApplyFetchResult(requestId, collectionRequestId.current)) {
        return;
      }
      setError(err instanceof Error ? err.message : "Unknown error");
    } finally {
      if (shouldApplyFetchResult(requestId, collectionRequestId.current)) {
        setCollectionLoadingMore(false);
      }
    }
  };

  const searchGunpla = async () => {
    const query = searchQuery.trim();
    if (!query || searchLoading) return;

    const requestId = ++searchRequestId.current;
    setSearchLoading(true);
    setSearchError(null);
    setSearchPerformed(true);
    setSearchPage(1);

    try {
      const data = await fetchKitsPage({ q: query, page: 1 });
      if (!shouldApplyFetchResult(requestId, searchRequestId.current)) {
        return;
      }
      setSearchResults(data.items);
      setSearchTotal(data.total);
      setActiveSearch(query);
      setSearchPage(data.page);
    } catch (err) {
      if (!shouldApplyFetchResult(requestId, searchRequestId.current)) {
        return;
      }
      setSearchResults([]);
      setSearchTotal(0);
      setActiveSearch(query);
      setSearchError(
        err instanceof Error ? err.message : "Search failed",
      );
    } finally {
      if (shouldApplyFetchResult(requestId, searchRequestId.current)) {
        setSearchLoading(false);
      }
    }
  };

  const loadMoreSearch = async () => {
    if (!activeSearch) return;
    setSearchLoadingMore(true);
    const requestId = ++searchRequestId.current;
    try {
      const nextPage = searchPage + 1;
      const data = await fetchKitsPage({ q: activeSearch, page: nextPage });
      if (!shouldApplyFetchResult(requestId, searchRequestId.current)) {
        return;
      }
      setSearchResults((prev) => [...prev, ...data.items]);
      setSearchTotal(data.total);
      setSearchPage(data.page);
    } catch (err) {
      if (!shouldApplyFetchResult(requestId, searchRequestId.current)) {
        return;
      }
      setSearchError(
        err instanceof Error ? err.message : "Search failed",
      );
    } finally {
      if (shouldApplyFetchResult(requestId, searchRequestId.current)) {
        setSearchLoadingMore(false);
      }
    }
  };

  const showSearchPanel =
    searchPerformed && (searchLoading || searchError || activeSearch !== "");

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
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      void searchGunpla();
                    }
                  }}
                  placeholder="Search by model name, series, or grade..."
                  className="flex-1 px-6 py-4 text-lg border border-gray-300 rounded-xl focus:ring-4 focus:ring-blue-100 focus:border-blue-500 transition-all"
                />
                <button
                  onClick={() => void searchGunpla()}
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

      {showSearchPanel && (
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

          {searchError && (
            <div className="bg-red-50 border border-red-200 rounded-2xl p-6 mb-8">
              <h4 className="text-lg font-medium text-red-800">
                Search failed
              </h4>
              <p className="mt-2 text-red-700">{searchError}</p>
            </div>
          )}

          {searchLoading && <LoadingSkeleton />}

          {!searchLoading &&
            !searchError &&
            activeSearch &&
            searchResults.length === 0 && (
              <div className="text-center py-12 text-gray-600">
                No kits match &quot;{activeSearch}&quot;
              </div>
            )}

          {!searchLoading && searchResults.length > 0 && (
            <>
              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6 mb-8">
                {searchResults.map((kit, index) => (
                  <KitCard key={kit.id} kit={kit} index={index} />
                ))}
              </div>
              {hasMoreItems(searchResults.length, searchTotal) && (
                <div className="text-center">
                  <button
                    type="button"
                    onClick={() => void loadMoreSearch()}
                    disabled={searchLoadingMore}
                    className="px-6 py-3 bg-white border border-gray-300 rounded-xl font-semibold text-gray-800 hover:bg-gray-50 disabled:opacity-60"
                  >
                    {searchLoadingMore ? "Loading..." : "Load more"}
                  </button>
                </div>
              )}
            </>
          )}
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
              The catalog is still loading. Check back soon.
            </p>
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
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
              {kits.map((kit, index) => (
                <KitCard key={kit.id} kit={kit} index={index} />
              ))}
            </div>

            {hasMoreItems(kits.length, total) && (
              <div className="text-center mt-10">
                <button
                  type="button"
                  onClick={() => void loadMoreCollection()}
                  disabled={collectionLoadingMore}
                  className="px-6 py-3 bg-white border border-gray-300 rounded-xl font-semibold text-gray-800 hover:bg-gray-50 disabled:opacity-60"
                >
                  {collectionLoadingMore ? "Loading..." : "Load more"}
                </button>
              </div>
            )}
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