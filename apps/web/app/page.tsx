"use client";

import { Suspense, useCallback, useEffect, useRef, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { searchKits, type Kit } from "../lib/api";
import { hasMoreItems, shouldApplyFetchResult } from "../lib/kitsUi";
import {
  readSearchState,
  writeSearchState,
  type SearchState,
} from "../lib/search";
import { ContinueShelf } from "./components/ContinueShelf";
import { EmptyState } from "./components/EmptyState";
import { GradeChips } from "./components/GradeChips";
import { KitGrid } from "./components/KitGrid";
import { SearchBox } from "./components/SearchBox";

function HomeContent() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const urlState = readSearchState(searchParams);
  const stateKey = writeSearchState(urlState);

  const [inputQ, setInputQ] = useState(urlState.q);
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const requestIdRef = useRef(0);

  const [items, setItems] = useState<Kit[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [fuzzy, setFuzzy] = useState(false);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setInputQ(urlState.q);
  }, [urlState.q]);

  const pushState = useCallback(
    (next: SearchState) => {
      const qs = writeSearchState(next);
      router.replace(qs === "" ? "/" : `/?${qs}`, { scroll: false });
    },
    [router],
  );

  const patchState = useCallback(
    (patch: Partial<SearchState>) => {
      pushState({ ...urlState, ...patch });
    },
    [pushState, urlState],
  );

  useEffect(() => {
    if (inputQ === urlState.q) {
      return;
    }
    if (debounceRef.current !== null) {
      clearTimeout(debounceRef.current);
    }
    debounceRef.current = setTimeout(() => {
      pushState({ ...urlState, q: inputQ });
    }, 200);
    return () => {
      if (debounceRef.current !== null) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [inputQ, urlState, pushState]);

  const flushSearch = () => {
    if (debounceRef.current !== null) {
      clearTimeout(debounceRef.current);
      debounceRef.current = null;
    }
    if (inputQ !== urlState.q) {
      pushState({ ...urlState, q: inputQ });
    }
  };

  useEffect(() => {
    const state = readSearchState(searchParams);
    setPage(1);
    setItems([]);
    setLoading(true);
    setError(null);
    setFuzzy(false);

    const controller = new AbortController();
    const rid = ++requestIdRef.current;

    (async () => {
      try {
        const data = await searchKits(state, 1, controller.signal);
        if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
          return;
        }
        setItems(data.items);
        setTotal(data.total);
        setPage(data.page);
        setFuzzy(data.fuzzy);
      } catch (err) {
        if (controller.signal.aborted) {
          return;
        }
        if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
          return;
        }
        setError(err instanceof Error ? err.message : "Unknown error");
        setItems([]);
        setTotal(0);
      } finally {
        if (shouldApplyFetchResult(rid, requestIdRef.current)) {
          setLoading(false);
        }
      }
    })();

    return () => controller.abort();
  }, [stateKey, searchParams]);

  const loadMore = useCallback(() => {
    if (loadingMore || !hasMoreItems(items.length, total)) {
      return;
    }
    const nextPage = page + 1;
    setLoadingMore(true);
    const rid = ++requestIdRef.current;
  void (async () => {
      try {
        const data = await searchKits(urlState, nextPage);
        if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
          return;
        }
        setItems((prev) => [...prev, ...data.items]);
        setTotal(data.total);
        setPage(data.page);
        setFuzzy(data.fuzzy);
      } catch (err) {
        if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
          return;
        }
        setError(err instanceof Error ? err.message : "Unknown error");
      } finally {
        if (shouldApplyFetchResult(rid, requestIdRef.current)) {
          setLoadingMore(false);
        }
      }
    })();
  }, [items.length, loadingMore, page, total, urlState]);

  const showShelf = urlState.q === "";
  const showEmpty =
    !loading && !error && urlState.q !== "" && items.length === 0;
  const showGrid = !showEmpty && (loading || items.length > 0 || error === null);

  return (
    <main className="min-h-screen bg-gray-50">
      <div className="container mx-auto px-4 py-4 sm:px-6 lg:px-8">
        <div className="mb-4">
          <SearchBox
            value={inputQ}
            onChange={setInputQ}
            onEnter={flushSearch}
          />
        </div>
        <div className="mb-6">
          <GradeChips state={urlState} onChange={patchState} />
        </div>

        {showShelf && <ContinueShelf />}

        {fuzzy && urlState.q !== "" && items.length > 0 && (
          <p className="mb-3 text-sm text-gray-600">
            Showing close matches for &quot;{urlState.q}&quot;
          </p>
        )}

        {error && (
          <div className="mb-6 rounded-xl border border-red-200 bg-red-50 px-4 py-6 text-center">
            <p className="text-red-800">Couldn&apos;t load kits</p>
            <button
              type="button"
              onClick={() => {
                setError(null);
                setLoading(true);
                const rid = ++requestIdRef.current;
                void (async () => {
                  try {
                    const data = await searchKits(urlState, 1);
                    if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
                      return;
                    }
                    setItems(data.items);
                    setTotal(data.total);
                    setPage(data.page);
                    setFuzzy(data.fuzzy);
                  } catch (err) {
                    if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
                      return;
                    }
                    setError(
                      err instanceof Error ? err.message : "Unknown error",
                    );
                  } finally {
                    if (shouldApplyFetchResult(rid, requestIdRef.current)) {
                      setLoading(false);
                    }
                  }
                })();
              }}
              className="mt-4 min-h-11 rounded-lg bg-red-600 px-4 py-2 text-sm font-semibold text-white hover:bg-red-700 focus:outline-none focus-visible:ring-2 focus-visible:ring-red-600 focus-visible:ring-offset-2"
            >
              Retry
            </button>
          </div>
        )}

        {showEmpty && (
          <EmptyState
            q={urlState.q}
            state={urlState}
            onClearFilters={() => patchState({ grade: null })}
            onIncludeWithoutManual={() => patchState({ manual: false })}
            onSearchAllGrades={() => patchState({ grade: null })}
          />
        )}

        {!error && showGrid && !showEmpty && (
          <KitGrid
            items={items}
            total={total}
            loading={loading}
            loadingMore={loadingMore}
            onLoadMore={loadMore}
          />
        )}
      </div>
    </main>
  );
}

function HomeFallback() {
  return (
    <main className="min-h-screen bg-gray-50">
      <div className="container mx-auto px-4 py-4 sm:px-6 lg:px-8">
        <div className="mb-4 h-11 animate-pulse rounded-lg bg-gray-200" />
        <KitGrid
          items={[]}
          total={0}
          loading
          loadingMore={false}
          onLoadMore={() => {}}
        />
      </div>
    </main>
  );
}

export default function Home() {
  return (
    <Suspense fallback={<HomeFallback />}>
      <HomeContent />
    </Suspense>
  );
}