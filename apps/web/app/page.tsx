"use client";

import { useState, useEffect } from "react";

interface GunplaModel {
  id: string;
  name: string;
  series: string;
  scale: string;
  price?: number;
  images: string[];
  source_url: string;
  scraped_at: string;
  description?: string;
  manual_url?: string; // PDF manual URL
}

export default function Home() {
  const [models, setModels] = useState<GunplaModel[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<GunplaModel[]>([]);
  const [searching, setSearching] = useState(false);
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

  const handleSearch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!searchQuery.trim()) return;

    setSearching(true);
    try {
      const apiUrl =
        process.env.NEXT_PUBLIC_API_URL ||
        process.env.API_URL ||
        "http://localhost:8080";
      const response = await fetch(
        `${apiUrl}/api/v1/gunpla/search?q=${encodeURIComponent(searchQuery)}`
      );
      if (response.ok) {
        const data = await response.json();
        setSearchResults(data);
      } else {
        throw new Error("Search failed");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Search failed");
    } finally {
      setSearching(false);
    }
  };

  const handleModelSelect = (model: GunplaModel) => {
    setSelectedModel(model);
    if (model.manual_url) {
      setShowPDF(true);
    }
  };

  const closePDF = () => {
    setShowPDF(false);
    setSelectedModel(null);
  };

  if (loading) {
    return (
      <div className="min-h-screen bg-gray-50 flex items-center justify-center">
        <div className="text-center">
          <div className="animate-spin rounded-full h-12 w-12 border-b-2 border-blue-600 mx-auto"></div>
          <p className="mt-4 text-gray-600">Loading Gunpla models...</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-gray-50">
      <header className="bg-white shadow">
        <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8">
          <div className="flex justify-between items-center py-6">
            <div className="flex items-center">
              <h1 className="text-3xl font-bold text-gray-900">
                🤖 Gunpla Platform
              </h1>
            </div>
            <div className="flex space-x-4">
              <button className="bg-blue-600 hover:bg-blue-700 text-white px-4 py-2 rounded-md text-sm font-medium">
                Add New Model
              </button>
              <button className="bg-green-600 hover:bg-green-700 text-white px-4 py-2 rounded-md text-sm font-medium">
                Run Scraper
              </button>
            </div>
          </div>
        </div>
      </header>

      {/* Search Section */}
      <div className="bg-white border-b">
        <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-6">
          <form onSubmit={handleSearch} className="max-w-2xl mx-auto">
            <div className="relative">
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search for a Gundam kit (e.g., 'RX-78-2 Gundam', 'Barbatos')"
                className="w-full px-4 py-3 pr-12 text-lg border border-gray-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
              />
              <button
                type="submit"
                disabled={searching || !searchQuery.trim()}
                className="absolute right-2 top-1/2 transform -translate-y-1/2 bg-blue-600 hover:bg-blue-700 disabled:bg-gray-400 text-white px-4 py-2 rounded-md text-sm font-medium"
              >
                {searching ? "🔍" : "Search"}
              </button>
            </div>
          </form>

          {searchResults.length > 0 && (
            <div className="mt-6">
              <h3 className="text-lg font-semibold text-gray-900 mb-4">
                Search Results ({searchResults.length})
              </h3>
              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
                {searchResults.map((model) => (
                  <div
                    key={model.id}
                    onClick={() => handleModelSelect(model)}
                    className="bg-gray-50 border border-gray-200 rounded-lg p-4 cursor-pointer hover:bg-gray-100 transition-colors"
                  >
                    <h4 className="font-semibold text-gray-900">
                      {model.name}
                    </h4>
                    <p className="text-sm text-gray-600">
                      {model.series} - {model.scale}
                    </p>
                    {model.manual_url && (
                      <span className="inline-block mt-2 bg-green-100 text-green-800 text-xs px-2 py-1 rounded">
                        📄 Manual Available
                      </span>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* PDF Modal */}
      {showPDF && selectedModel && selectedModel.manual_url && (
        <div className="fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50 p-4">
          <div className="bg-white rounded-lg w-full max-w-6xl h-full max-h-[90vh] flex flex-col">
            <div className="flex justify-between items-center p-4 border-b">
              <h2 className="text-xl font-semibold text-gray-900">
                {selectedModel.name} - Build Instructions
              </h2>
              <button
                onClick={closePDF}
                className="bg-gray-200 hover:bg-gray-300 text-gray-700 px-4 py-2 rounded-md"
              >
                ✕ Close
              </button>
            </div>
            <div className="flex-1 p-4">
              <iframe
                src={selectedModel.manual_url}
                className="w-full h-full border-0 rounded"
                title={`${selectedModel.name} Manual`}
              />
            </div>
          </div>
        </div>
      )}

      <main className="max-w-7xl mx-auto py-6 sm:px-6 lg:px-8">
        <div className="px-4 py-6 sm:px-0">
          {error ? (
            <div className="bg-red-50 border border-red-200 rounded-md p-4">
              <div className="flex">
                <div className="flex-shrink-0">
                  <span className="text-red-400">⚠️</span>
                </div>
                <div className="ml-3">
                  <h3 className="text-sm font-medium text-red-800">
                    Error loading models
                  </h3>
                  <div className="mt-2 text-sm text-red-700">
                    <p>{error}</p>
                    <p className="mt-2">
                      Make sure the API server is running on
                      http://localhost:8080
                    </p>
                  </div>
                </div>
              </div>
            </div>
          ) : models.length === 0 ? (
            <div className="text-center py-12">
              <div className="text-6xl mb-4">🤖</div>
              <h3 className="text-lg font-medium text-gray-900 mb-2">
                No Gunpla models found
              </h3>
              <p className="text-gray-500 mb-6">
                Start by running the scraper to collect some Gunpla data!
              </p>
              <button className="bg-blue-600 hover:bg-blue-700 text-white px-6 py-3 rounded-md font-medium">
                Run Scraper
              </button>
            </div>
          ) : (
            <div>
              <div className="mb-6 flex justify-between items-center">
                <h2 className="text-2xl font-bold text-gray-900">
                  Gunpla Collection ({models.length})
                </h2>
                <div className="flex space-x-2">
                  <select className="border border-gray-300 rounded-md px-3 py-2 text-sm">
                    <option>All Series</option>
                    <option>Mobile Suit Gundam</option>
                    <option>Gundam Wing</option>
                    <option>Gundam SEED</option>
                  </select>
                  <select className="border border-gray-300 rounded-md px-3 py-2 text-sm">
                    <option>All Scales</option>
                    <option>1/144</option>
                    <option>1/100</option>
                    <option>1/60</option>
                  </select>
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-6">
                {models.map((model) => (
                  <div
                    key={model.id}
                    className="bg-white rounded-lg shadow-md overflow-hidden hover:shadow-lg transition-shadow"
                  >
                    <div className="aspect-w-1 aspect-h-1 bg-gray-200">
                      {model.images.length > 0 ? (
                        <img
                          src={model.images[0]}
                          alt={model.name}
                          className="w-full h-48 object-cover"
                        />
                      ) : (
                        <div className="w-full h-48 flex items-center justify-center text-gray-400">
                          <span className="text-4xl">🤖</span>
                        </div>
                      )}
                    </div>
                    <div className="p-4">
                      <h3 className="text-lg font-semibold text-gray-900 mb-2 line-clamp-2">
                        {model.name}
                      </h3>
                      <div className="space-y-1 text-sm text-gray-600">
                        <p>
                          <span className="font-medium">Series:</span>{" "}
                          {model.series}
                        </p>
                        <p>
                          <span className="font-medium">Scale:</span>{" "}
                          {model.scale}
                        </p>
                        {model.price && (
                          <p>
                            <span className="font-medium">Price:</span> ¥
                            {model.price.toLocaleString()}
                          </p>
                        )}
                      </div>
                      <div className="mt-4 flex justify-between items-center">
                        <div className="flex space-x-2">
                          <a
                            href={model.source_url}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="text-blue-600 hover:text-blue-800 text-sm font-medium"
                          >
                            View Source
                          </a>
                          {model.manual_url && (
                            <button
                              onClick={() => handleModelSelect(model)}
                              className="text-green-600 hover:text-green-800 text-sm font-medium"
                            >
                              📄 Manual
                            </button>
                          )}
                        </div>
                        <span className="text-xs text-gray-400">
                          {new Date(model.scraped_at).toLocaleDateString()}
                        </span>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
