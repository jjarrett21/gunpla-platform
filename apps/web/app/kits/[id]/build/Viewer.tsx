"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
} from "react";
import type { Build } from "../../../../lib/api";
import { displayTitle } from "../../../../lib/api";
import { saveProgress } from "../../../../lib/progress";
import { preloadTargets, swipeDirection, tapZone } from "../../../../lib/viewer";
import { ReadingKey } from "./ReadingKey";

function isInteractiveTarget(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) {
    return false;
  }
  return Boolean(target.closest("button, a, [data-viewer-control]"));
}

export function Viewer({
  build,
  initialStep,
}: {
  build: Build;
  initialStep: number;
}) {
  const router = useRouter();
  const kitId = build.kit.id;
  const total = build.steps.length;
  const [selectedStep, setStep] = useState(initialStep);
  const step = Math.min(selectedStep, total);
  const [pageOpen, setPageOpen] = useState(false);
  const [keyOpen, setKeyOpen] = useState(false);
  const [failedImageUrl, setFailedImageUrl] = useState<string>();
  const [imgKey, setImgKey] = useState(0);
  const swipeStart = useRef<{ x: number; y: number } | null>(null);
  const swipePointerId = useRef<number | null>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const wholePageBtnRef = useRef<HTMLButtonElement>(null);
  const keyBtnRef = useRef<HTMLButtonElement>(null);
  const overlayRef = useRef<HTMLButtonElement>(null);
  const overlayActiveRef = useRef(false);

  const current = build.steps[step - 1];

  const cancelPendingGesture = useCallback(() => {
    const pointerId = swipePointerId.current;
    swipeStart.current = null;
    swipePointerId.current = null;
    const stage = stageRef.current;
    if (pointerId === null || !stage) {
      return;
    }
    try {
      stage.releasePointerCapture(pointerId);
    } catch {
      // capture may already be released
    }
  }, []);

  const applyStep = useCallback(
    (next: number) => {
      if (overlayActiveRef.current) {
        return;
      }
      setStep(next);
      setFailedImageUrl(undefined);
      const url = new URL(window.location.href);
      url.searchParams.set("step", String(next));
      window.history.replaceState(null, "", url);
    },
    [],
  );

  const goPrev = useCallback(() => {
    if (step > 1) {
      applyStep(step - 1);
    }
  }, [applyStep, step]);

  const goNext = useCallback(() => {
    if (step < total) {
      applyStep(step + 1);
    }
  }, [applyStep, step, total]);

  const closeKey = useCallback(() => {
    setKeyOpen(false);
    requestAnimationFrame(() => {
      keyBtnRef.current?.focus();
    });
  }, []);

  const closeWholePage = useCallback(() => {
    setPageOpen(false);
    requestAnimationFrame(() => {
      wholePageBtnRef.current?.focus();
    });
  }, []);

  useEffect(() => {
    if (step > 0) {
      saveProgress(kitId, step - 1);
    }
  }, [kitId, step]);

  useEffect(() => {
    for (const n of preloadTargets(step, total)) {
      const img = new Image();
      img.src = build.steps[n - 1]!.image_url;
    }
  }, [build.steps, step, total]);

  const page = current
    ? build.pages[String(current.page_no)]
    : undefined;
  const pageOverlayActive = pageOpen && Boolean(page);
  const overlayActive = pageOverlayActive || keyOpen;
  overlayActiveRef.current = overlayActive;

  useEffect(() => {
    if (overlayActive) {
      cancelPendingGesture();
    }
  }, [overlayActive, cancelPendingGesture]);

  useEffect(() => {
    if (pageOverlayActive) {
      overlayRef.current?.focus();
    }
  }, [pageOverlayActive]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // A held Escape that just closed the guide must not go on to leave the viewer.
        if (event.repeat) {
          return;
        }
        if (keyOpen) {
          closeKey();
          return;
        }
        router.push(`/kits/${kitId}`);
        return;
      }
      if (overlayActive) {
        if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
          event.preventDefault();
        }
        return;
      }
      if (event.key === "ArrowLeft") {
        goPrev();
      } else if (event.key === "ArrowRight") {
        goNext();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeKey, goNext, goPrev, keyOpen, kitId, overlayActive, router]);

  const clearSwipe = () => {
    swipeStart.current = null;
    swipePointerId.current = null;
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (overlayActive || isInteractiveTarget(event.target)) {
      clearSwipe();
      return;
    }
    if (swipePointerId.current !== null) {
      return;
    }
    swipePointerId.current = event.pointerId;
    swipeStart.current = { x: event.clientX, y: event.clientY };
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // capture may be unsupported; gesture still cleared on release
    }
  };

  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (overlayActiveRef.current) {
      clearSwipe();
      return;
    }
    if (isInteractiveTarget(event.target)) {
      clearSwipe();
      return;
    }
    if (event.pointerId !== swipePointerId.current) {
      return;
    }
    const start = swipeStart.current;
    clearSwipe();
    if (!start) {
      return;
    }
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    const dir = swipeDirection(dx, dy);
    if (dir === -1) {
      goNext();
      return;
    }
    if (dir === 1) {
      goPrev();
      return;
    }
    if (Math.abs(dx) < 10 && Math.abs(dy) < 10 && stageRef.current) {
      const rect = stageRef.current.getBoundingClientRect();
      const zone = tapZone(event.clientX - rect.left, rect.width);
      if (zone === "prev") {
        goPrev();
      } else if (zone === "next") {
        goNext();
      }
    }
  };

  const onPointerCancel = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.pointerId === swipePointerId.current) {
      clearSwipe();
    }
  };

  const onLostPointerCapture = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.pointerId === swipePointerId.current) {
      clearSwipe();
    }
  };

  const title = displayTitle(build.kit);

  const pageAspect = page ? page.width / page.height : 1;
  const pageWrapperStyle: CSSProperties | undefined = page
    ? {
        aspectRatio: `${page.width} / ${page.height}`,
        width: `min(100cqw, calc(100cqh * ${pageAspect}))`,
      }
    : undefined;

  return (
    <div className="fixed inset-0 flex flex-col bg-black text-white">
      <div className="flex min-h-0 flex-1 flex-col" inert={overlayActive || undefined}>
        <header
          className="flex shrink-0 items-center gap-3 px-4 py-3 border-b border-white/10"
          data-viewer-control
        >
          <Link
            href={`/kits/${kitId}`}
            className="flex h-10 w-10 items-center justify-center rounded-lg text-xl hover:bg-white/10"
            aria-label="Close"
            data-viewer-control
          >
            ✕
          </Link>
          <div className="min-w-0 flex-1 truncate font-medium">{title}</div>
          <button
            ref={keyBtnRef}
            type="button"
            className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg text-lg font-semibold hover:bg-white/10"
            aria-label="How to read this"
            data-viewer-control
            onClick={() => {
              cancelPendingGesture();
              setKeyOpen(true);
            }}
          >
            ?
          </button>
          <span className="shrink-0 tabular-nums text-sm text-white/80">
            {step} / {total}
          </span>
        </header>

        <div
          ref={stageRef}
          className="relative min-h-0 flex-1 flex items-center justify-center px-2 touch-none"
          onPointerDown={onPointerDown}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerCancel}
          onLostPointerCapture={onLostPointerCapture}
        >
          {current && failedImageUrl !== current.image_url ? (
            <img
              key={imgKey}
              src={current.image_url}
              alt={`Step ${step} of ${total}`}
              className="max-h-full max-w-full object-contain select-none"
              draggable={false}
              onError={() => setFailedImageUrl(current.image_url)}
            />
          ) : current ? (
            <button
              type="button"
              className="px-6 py-4 text-center text-white/90 hover:text-white"
              data-viewer-control
              onClick={() => {
                setFailedImageUrl(undefined);
                setImgKey((k) => k + 1);
                router.refresh();
              }}
            >
              Couldn&apos;t load this step — tap to retry
            </button>
          ) : null}
        </div>

        <footer
          className="flex shrink-0 flex-col gap-3 border-t border-white/10 px-4 py-3"
          data-viewer-control
        >
          <div className="h-1 w-full overflow-hidden rounded-full bg-white/20">
            <div
              className="h-full bg-white transition-[width]"
              style={{ width: `${total > 0 ? (step / total) * 100 : 0}%` }}
            />
          </div>
          <div className="flex items-center justify-between gap-4">
            <button
              type="button"
              className="flex h-12 w-12 items-center justify-center rounded-lg text-2xl hover:bg-white/10 disabled:opacity-30"
              disabled={step <= 1}
              onClick={goPrev}
              aria-label="Previous step"
              data-viewer-control
            >
              ◀
            </button>
            <button
              ref={wholePageBtnRef}
              type="button"
              className="rounded-lg px-4 py-2 text-sm font-medium hover:bg-white/10 disabled:opacity-30"
              disabled={!page}
              onClick={() => {
                cancelPendingGesture();
                setPageOpen(true);
              }}
              data-viewer-control
            >
              Whole page
            </button>
            <button
              type="button"
              className="flex h-12 w-12 items-center justify-center rounded-lg text-2xl hover:bg-white/10 disabled:opacity-30"
              disabled={step >= total}
              onClick={goNext}
              aria-label="Next step"
              data-viewer-control
            >
              ▶
            </button>
          </div>
        </footer>
      </div>

      {keyOpen && <ReadingKey onClose={closeKey} />}

      {pageOverlayActive && page && current && (
        <button
          ref={overlayRef}
          type="button"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/95 p-4 [container-type:size] [touch-action:pinch-zoom]"
          onClick={closeWholePage}
          aria-label="Close whole page view"
        >
          <div
            className="relative pointer-events-none"
            style={pageWrapperStyle}
          >
            <img
              src={page.image_url}
              alt={`Manual page ${current.page_no}`}
              className="absolute inset-0 h-full w-full object-contain"
              draggable={false}
            />
            {current.boxes.map((box, i) => (
              <div
                key={i}
                className="absolute border-2 border-amber-400/90 box-border"
                style={{
                  left: `${box.x * 100}%`,
                  top: `${box.y * 100}%`,
                  width: `${box.w * 100}%`,
                  height: `${box.h * 100}%`,
                }}
              />
            ))}
          </div>
        </button>
      )}
    </div>
  );
}