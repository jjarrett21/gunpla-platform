"use client";

import { Suspense, useCallback, useEffect, useRef, useState } from "react";
import { CATALOG_URL_KEY } from "../lib/kitPage";
import { useRouter, useSearchParams } from "next/navigation";
import { searchKits, type Kit } from "../lib/api";
import {
  clearUrlWriteQueues,
  draftForProgrammaticQ,
  emptyStateRecovery,
  enqueueUrlWrite,
  mergeFilterPatchOntoIntended,
  reactToUrlChange,
  removeFirstGradeTokenFromQuery,
} from "../lib/homeState";
import { hasMoreItems, shouldApplyFetchResult } from "../lib/kitsUi";
import {
  readSearchState,
  writeSearchState,
  type SearchState,
} from "../lib/search";
import { sanitizeSearchParam } from "../lib/searchParam";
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
  const handleInputQChange = useCallback((value: string) => {
    setInputQ(sanitizeSearchParam(value));
  }, []);
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const requestIdRef = useRef(0);
  const pendingWritesRef = useRef<string[]>([]);
  const supersededWritesRef = useRef<string[]>([]);
  const fetchAbortRef = useRef<AbortController | null>(null);

  const [items, setItems] = useState<Kit[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [fuzzy, setFuzzy] = useState(false);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Search state the current items were fetched for; differs from stateKey until the new fetch lands.
  const [itemsKey, setItemsKey] = useState<string | null>(null);

  const urlStateRef = useRef(urlState);
  urlStateRef.current = urlState;
  const intendedStateRef = useRef(urlState);
  const inputQRef = useRef(inputQ);
  inputQRef.current = inputQ;

  const cancelDebounce = useCallback(() => {
    if (debounceRef.current !== null) {
      clearTimeout(debounceRef.current);
      debounceRef.current = null;
    }
  }, []);

  const writeUrl = useCallback(
    (next: SearchState) => {
      const sanitized: SearchState = {
        ...next,
        q: sanitizeSearchParam(next.q),
      };
      intendedStateRef.current = sanitized;
      const serialized = writeSearchState(sanitized);
      pendingWritesRef.current = enqueueUrlWrite(
        pendingWritesRef.current,
        serialized,
      );
      router.replace(serialized === "" ? "/" : `/?${serialized}`, {
        scroll: false,
      });
    },
    [router],
  );

  useEffect(() => {
    setInputQ((draft) => {
      const pendingBefore = pendingWritesRef.current.length;
      const effect = reactToUrlChange(
        stateKey,
        urlState.q,
        draft,
        pendingWritesRef.current,
        supersededWritesRef.current,
      );
      pendingWritesRef.current = effect.state.pendingWrites;
      // Adopt the URL as the intended state only once no newer write is still in flight.
      if (pendingBefore > 0 && effect.state.pendingWrites.length === 0) {
        intendedStateRef.current = urlState;
      }
      supersededWritesRef.current = effect.state.supersededWrites;
      if (effect.cancelDebounce) {
        cancelDebounce();
        intendedStateRef.current = {
          q: effect.state.draftQ,
          grade: urlState.grade,
          manual: urlState.manual,
        };
      }
      return effect.state.draftQ;
    });
  }, [stateKey, urlState.q, cancelDebounce]);

  useEffect(() => {
    const onPopState = () => {
      const cleared = clearUrlWriteQueues();
      pendingWritesRef.current = cleared.pendingWrites;
      supersededWritesRef.current = cleared.supersededWrites;
      cancelDebounce();
      const restored = readSearchState(new URLSearchParams(window.location.search));
      intendedStateRef.current = restored;
      setInputQ(restored.q);
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, [cancelDebounce]);

  // Clamp over-limit query strings in the URL bar to match the API.
  useEffect(() => {
    const rawQ = searchParams.get("q") ?? "";
    if (sanitizeSearchParam(rawQ) !== rawQ) {
      writeUrl({ ...urlState, q: sanitizeSearchParam(rawQ) });
    }
  }, [searchParams, urlState, writeUrl]);

  // Remember the catalog view so the kit page's "Back to catalog" returns to it.
  useEffect(() => {
    try {
      sessionStorage.setItem(CATALOG_URL_KEY, stateKey === "" ? "/" : `/?${stateKey}`);
    } catch {
      // storage unavailable: Back to catalog falls back to "/"
    }
  }, [stateKey]);

  const commitState = useCallback(
    (next: SearchState) => {
      cancelDebounce();
      setInputQ(draftForProgrammaticQ(next.q));
      writeUrl(next);
    },
    [cancelDebounce, writeUrl],
  );

  const patchFilterState = useCallback(
    (patch: Partial<SearchState>) => {
      cancelDebounce();
      writeUrl(
        mergeFilterPatchOntoIntended(
          intendedStateRef.current,
          inputQRef.current,
          patch,
        ),
      );
    },
    [cancelDebounce, writeUrl],
  );

  useEffect(() => {
    if (inputQ === urlState.q) {
      return;
    }
    if (debounceRef.current !== null) {
      clearTimeout(debounceRef.current);
    }
    debounceRef.current = setTimeout(() => {
      writeUrl({ ...urlStateRef.current, q: sanitizeSearchParam(inputQ) });
    }, 200);
    return () => {
      if (debounceRef.current !== null) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [inputQ, urlState.q, writeUrl]);

  const flushSearch = () => {
    cancelDebounce();
    if (inputQ !== urlState.q) {
      writeUrl({ ...urlState, q: inputQ });
    }
  };

  const clearSearch = () => {
    commitState({ ...urlStateRef.current, q: "" });
  };

  const runFetch = useCallback(
    (state: SearchState, pageNum: number, mode: "replace" | "append") => {
      fetchAbortRef.current?.abort();
      const controller = new AbortController();
      fetchAbortRef.current = controller;
      const rid = ++requestIdRef.current;

      if (mode === "replace") {
        setLoadingMore(false);
        setPage(1);
        setItems([]);
        setLoading(true);
        setError(null);
        setFuzzy(false);
      } else {
        setLoadingMore(true);
      }

      void (async () => {
        try {
          const data = await searchKits(state, pageNum, controller.signal);
          if (!shouldApplyFetchResult(rid, requestIdRef.current)) {
            return;
          }
          if (mode === "append") {
            setItems((prev) => [...prev, ...data.items]);
          } else {
            setItems(data.items);
            setItemsKey(writeSearchState(state));
          }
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
          if (mode === "replace") {
            setItems([]);
            setTotal(0);
          }
        } finally {
          if (shouldApplyFetchResult(rid, requestIdRef.current)) {
            if (mode === "replace") {
              setLoading(false);
            } else {
              setLoadingMore(false);
            }
          }
        }
      })();
    },
    [],
  );

  useEffect(() => {
    const state = readSearchState(searchParams);
    runFetch(state, 1, "replace");
    return () => {
      fetchAbortRef.current?.abort();
    };
  }, [stateKey, searchParams, runFetch]);

  const loadMore = useCallback(() => {
    if (loadingMore || loading || !hasMoreItems(items.length, total)) {
      return;
    }
    runFetch(urlState, page + 1, "append");
  }, [items.length, loading, loadingMore, page, runFetch, total, urlState]);

  const retry = useCallback(() => {
    setError(null);
    runFetch(urlState, 1, "replace");
  }, [runFetch, urlState]);

  const showShelf = urlState.q === "";
  const showEmpty = !loading && !error && items.length === 0;
  const recovery = emptyStateRecovery(urlState);
  const resultsState: "loading" | "ready" | "empty" | null = error
    ? null
    : loading || itemsKey !== stateKey
      ? "loading"
      : showEmpty
        ? "empty"
        : "ready";

  return (
    <main className="min-h-screen bg-gray-50">
      <div className="container mx-auto px-4 py-4 sm:px-6 lg:px-8">
        <div className="mb-4">
          <SearchBox
            value={inputQ}
            onChange={handleInputQChange}
            onEnter={flushSearch}
            onClear={clearSearch}
          />
        </div>
        <div className="mb-6">
          <GradeChips
            state={urlState}
            onChange={patchFilterState}
            onToggleManual={() =>
              patchFilterState({ manual: !intendedStateRef.current.manual })
            }
          />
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
              onClick={retry}
              className="mt-4 min-h-11 rounded-lg bg-red-600 px-4 py-2 text-sm font-semibold text-white hover:bg-red-700 focus:outline-none focus-visible:ring-2 focus-visible:ring-red-600 focus-visible:ring-offset-2"
            >
              Retry
            </button>
          </div>
        )}

        <div
          {...(resultsState !== null
            ? {
                "data-results-for": urlState.q,
                "data-results-state": resultsState,
              }
            : {})}
        >
          {showEmpty && (
            <EmptyState
              q={urlState.q}
              recovery={recovery}
              onClearFilters={() => patchFilterState({ grade: null })}
              onIncludeWithoutManual={() => patchFilterState({ manual: false })}
              onSearchAllGrades={() => {
                if (recovery.searchAllGradesRemovesQueryToken) {
                  commitState({
                    ...urlStateRef.current,
                    q: removeFirstGradeTokenFromQuery(urlState.q),
                  });
                } else {
                  patchFilterState({ grade: null });
                }
              }}
            />
          )}

          {!error && !showEmpty && (
            <KitGrid
              items={items}
              total={total}
              loading={loading}
              loadingMore={loadingMore}
              onLoadMore={loadMore}
            />
          )}
        </div>
      </div>
    </main>
  );
}

function HomeFallback() {
  return (
    <main className="min-h-screen bg-gray-50">
      <div className="container mx-auto px-4 py-4 sm:px-6 lg:px-8">
        <div className="mb-4 h-11 animate-pulse rounded-lg bg-gray-200" />
        <div className="mb-6 -mx-4 flex gap-2 overflow-x-hidden px-4 pb-1 sm:mx-0 sm:px-0">
          {[...Array(4)].map((_, i) => (
            <div
              key={i}
              className="h-11 w-16 shrink-0 animate-pulse rounded-full bg-gray-200"
            />
          ))}
        </div>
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