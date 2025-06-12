"use client";

import { useState, useEffect } from "react";

interface GunplaModel {
  id: string;
  name: string;
  grade: string;
  scale: string;
  series: string;
  price: number;
  image_url: string;
  manual_pdf_url: string | null;
  release_date: string;
  manufacturer: string;
}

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

const SearchIcon = () => (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={2}
      d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"
    />
  </svg>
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

const CloseIcon = () => (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={2}
      d="M6 18L18 6M6 6l12 12"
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

export default function Home() {
  const [models, setModels] = useState<GunplaModel[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<GunplaModel[]>([]);
  const [selectedModel, setSelectedModel] = useState<GunplaModel | null>(null);
  const [showPDF, setShowPDF] = useState(false);

  useEffect(() => {
    const fetchModels = async () => {
      try {
        const apiUrl =
          process.env.NEXT_PUBLIC_API_URL ||
          process.env.API_URL ||
          "http://localhost:8080";
        const response = await fetch(`${apiUrl}/api/v1/gunpla`);
        if (response.ok) {
          const data = await response.json();
          setModels(data);
        } else {
          throw new Error("Failed to fetch models");
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : "Unknown error");
      } finally {
        setLoading(false);
      }
    };

    fetchModels();
  }, []);

  const searchGunpla = async () => {
    if (!searchQuery.trim()) return;

    setLoading(true);
    try {
      const response = await fetch(
        `${process.env.NEXT_PUBLIC_API_URL || "http://localhost:8080"}/api/v1/gunpla/search?q=${encodeURIComponent(searchQuery)}`
      );
      if (response.ok) {
        const data = await response.json();
        setSearchResults(data);
      } else {
        console.error("Search failed");
      }
    } catch (error) {
      console.error("Search error:", error);
    } finally {
      setLoading(false);
    }
  };

  const openPDF = (model: GunplaModel) => {
    setSelectedModel(model);
    setShowPDF(true);
  };

  const closePDF = () => {
    setShowPDF(false);
    setSelectedModel(null);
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
      {/* Header */}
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

      {/* Hero Search Section */}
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
                  disabled={loading}
                  className="px-8 py-4 bg-blue-600 hover:bg-blue-700 disabled:bg-blue-400 text-white font-semibold rounded-xl transition-all transform hover:scale-105 focus:ring-4 focus:ring-blue-200"
                >
                  {loading ? "Searching..." : "Search"}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Search Results */}
      {searchResults.length > 0 && (
        <div className="container mx-auto px-4 sm:px-6 lg:px-8 py-8">
          <div className="flex items-center justify-between mb-6">
            <h3 className="text-2xl font-bold text-gray-900">
              Search Results
              <span className="ml-3 bg-primary-100 text-primary-700 px-3 py-1 rounded-full text-sm font-medium">
                {searchResults.length}
              </span>
            </h3>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6 mb-8">
            {searchResults.map((model, index) => (
              <div
                key={model.id}
                className="bg-white rounded-xl shadow-sm border border-gray-200 overflow-hidden hover:shadow-lg transition-all duration-300 hover:-translate-y-1"
                style={{ animationDelay: `${index * 0.1}s` }}
              >
                <div className="aspect-square overflow-hidden">
                  <img
                    src={model.image_url}
                    alt={model.name}
                    className="w-full h-full object-cover hover:scale-110 transition-transform duration-300"
                  />
                </div>

                <div className="p-6">
                  <h4 className="font-bold text-lg text-gray-900 mb-2 line-clamp-2">
                    {model.name}
                  </h4>

                  <div className="flex flex-wrap gap-2 mb-4">
                    <span className="px-2 py-1 bg-blue-100 text-blue-800 text-xs font-semibold rounded-full">
                      {model.grade}
                    </span>
                    <span className="px-2 py-1 bg-green-100 text-green-800 text-xs font-semibold rounded-full">
                      {model.scale}
                    </span>
                  </div>

                  <p className="text-gray-600 text-sm mb-4">{model.series}</p>

                  <div className="flex items-center justify-between">
                    <span className="text-xl font-bold text-gray-900">
                      ${model.price}
                    </span>

                    {model.manual_pdf_url && (
                      <button
                        onClick={() => openPDF(model)}
                        className="px-4 py-2 bg-red-600 hover:bg-red-700 text-white text-sm font-medium rounded-lg transition-all transform hover:scale-105 focus:ring-4 focus:ring-red-200"
                      >
                        View Manual
                      </button>
                    )}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* PDF Modal */}
      {showPDF && selectedModel && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
          <div
            className="absolute inset-0 bg-black bg-opacity-50 backdrop-blur-sm"
            onClick={closePDF}
          ></div>

          <div className="relative bg-white rounded-xl shadow-2xl max-w-4xl w-full h-5/6 flex flex-col">
            <div className="flex items-center justify-between p-4 border-b">
              <h3 className="text-lg font-semibold text-gray-900">
                {selectedModel.name} - Build Manual
              </h3>
              <button
                onClick={closePDF}
                className="p-2 hover:bg-gray-100 rounded-lg transition-colors"
              >
                <svg
                  className="w-6 h-6"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M6 18L18 6M6 6l12 12"
                  />
                </svg>
              </button>
            </div>

            <div className="flex-1 p-4">
              {selectedModel.manual_pdf_url ? (
                <iframe
                  src={selectedModel.manual_pdf_url}
                  className="w-full h-full border-0 rounded-lg"
                  title={`${selectedModel.name} Manual`}
                />
              ) : (
                <div className="flex items-center justify-center h-full text-gray-500">
                  <div className="text-center">
                    <div className="text-4xl mb-4">📄</div>
                    <p>No manual available for this model</p>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Main Content */}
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
        ) : models.length === 0 ? (
          <div className="text-center py-16">
            <div className="text-8xl mb-6">🤖</div>
            <h3 className="text-2xl font-bold text-gray-900 mb-4">
              No Gunpla Models Found
            </h3>
            <p className="text-gray-600 mb-8 max-w-md mx-auto">
              Start by running the scraper to collect some Gunpla data from
              various sources!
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
                  {models.length} models available with build instructions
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
                  <option>All Scales</option>
                  <option>1/144</option>
                  <option>1/100</option>
                  <option>1/60</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
              {models.map((model, index) => (
                <div
                  key={model.id}
                  className="card p-0 overflow-hidden group"
                  style={{ animationDelay: `${index * 50}ms` }}
                >
                  <div className="relative h-48 bg-gray-100 overflow-hidden">
                    {model.image_url && (
                      <img
                        src={model.image_url}
                        alt={model.name}
                        className="w-full h-full object-cover group-hover:scale-110 transition-transform duration-500"
                      />
                    )}
                    <div className="absolute inset-0 bg-gradient-to-t from-black/50 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity duration-300" />
                  </div>

                  <div className="p-6">
                    <h3 className="text-lg font-bold text-gray-900 mb-3 line-clamp-2 group-hover:text-primary-600 transition-colors">
                      {model.name}
                    </h3>

                    <div className="space-y-2 text-sm text-gray-600 mb-4">
                      <div className="flex items-center justify-between">
                        <span className="font-medium">Series:</span>
                        <span className="text-right">{model.series}</span>
                      </div>
                      <div className="flex items-center justify-between">
                        <span className="font-medium">Scale:</span>
                        <span className="font-mono bg-gray-100 px-2 py-1 rounded text-xs">
                          {model.scale}
                        </span>
                      </div>
                      {model.price && (
                        <div className="flex items-center justify-between">
                          <span className="font-medium">Price:</span>
                          <span className="text-primary-600 font-bold">
                            ¥{model.price.toLocaleString()}
                          </span>
                        </div>
                      )}
                    </div>

                    <div className="flex items-center justify-between pt-4 border-t border-gray-100">
                      <div className="flex space-x-3">
                        <a
                          href={model.image_url}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="flex items-center space-x-1 text-blue-600 hover:text-blue-800 text-sm font-medium transition-colors"
                        >
                          <ExternalLinkIcon />
                          <span>Source</span>
                        </a>
                        {model.manual_pdf_url && (
                          <button
                            onClick={() => openPDF(model)}
                            className="flex items-center space-x-1 text-green-600 hover:text-green-800 text-sm font-medium transition-colors"
                          >
                            <ManualIcon />
                            <span>Manual</span>
                          </button>
                        )}
                      </div>
                      <span className="text-xs text-gray-400">
                        {new Date(model.release_date).toLocaleDateString()}
                      </span>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </main>

      {/* Footer */}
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
