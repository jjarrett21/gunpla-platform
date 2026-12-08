# Fullscreen step viewer — design

Date: 2026-12-08. Status: draft for approval.

## Intent

This is the feature the platform exists for: open a Gunpla kit and build it **one step at a time, fullscreen, like the LEGO Builder app**. Each step shows big on screen, and a swipe moves to the next one. It goes **live on Railway**, so people other than the owner can use it.

The trained detector (PR #2) already finds the step boxes on each manual page. This project turns those boxes into a viewer people can use, and fills the catalog with manuals.

## Goals

1. A fullscreen viewer at `/kits/[id]/build` that shows one step at a time from a pre-cut image. It has:
   - swipe, arrow keys and tap-zones for next and previous;
   - a progress bar and a "12 / 87" counter;
   - a close button back to the kit page.
2. A "whole page" view: one tap shows the full manual page with the current step's box outlined. Another tap returns to the step.
3. Instant feel on a phone. The next and previous step images are preloaded, and each step image is about 80 KB.
4. Resume: the viewer remembers the last step per kit on that device and offers to continue.
5. A kit page at `/kits/[id]` with the box art, the name and a **Start building** button. When the kit has no processed manual yet, it shows "Manual coming soon" instead. Kit cards in the grid link to this page.
6. Catalog coverage: run all 2,066 Gunpla manuals through the pipeline, which renders, detects, crops and uploads them. Steps for 20 kits already exist locally, so the viewer ships first and the catalog fills in after it.
7. Manual pages and step images stay out of search engines: `noindex` on the viewer and kit pages, and `X-Robots-Tag: noindex` on the image responses.

## Non-goals (this project)

- English translation of the manual text. It is the next project and gets its own brainstorm.
- 3D models, parts lists, runner maps, user accounts, cross-device sync and offline mode.
- Re-training or re-tuning the detector.

## Anti-goals (a failure even if it "works")

- Swipes that stall on a spinner on a phone.
- Steps shown out of build order.
- A wrapped step shown as two unrelated cards with nothing tying them together.
- Losing context: the user can't see where the step sits on the page.

## Constraints

- The stack stays as it is:
  - **Web:** Next.js 15 App Router in `apps/web`, Tailwind, React Query. The only page today is the kit grid in `app/page.tsx`.
  - **API:** Rust/axum in `apps/api`.
  - **DB:** Postgres, in `crates/gunpla-db`, migration `0001_init.sql`.
  - **Pipeline:** the Rust scraper in `apps/scraper` plus the Python tools in `tools/steps`.
  - **Hosting:** Railway project `gunpla-platform` with `api` and `web` services.
- Page images exist only on the owner's Mac today: `data/pages`, 2.0 GB of PNG for 78 kits. The API serves them only in dev (`dev_files_enabled`). Production needs real storage. → **A Railway Storage Bucket**, which is S3-compatible.
- The detector runs locally on the Mac (MPS) at 0.86 s/page. Processing the full catalog is a local overnight batch of about 15k pages, roughly 8 h. It is not a Railway job.
- The production database is written only by the owner's session, with the Railway DB URL supplied via `request_secret`. Delegated agents use the local `gunpla_catalog` only.
- Copyright: the owner chose to host Bandai manual pages publicly. Keeping them out of search engines (goal 7) is the agreed mitigation.

## Approaches considered

| Approach | Trade-off |
|---|---|
| Cut on the fly: the browser loads the full page and CSS-zooms to the box | No new pipeline stage. But a phone downloads ~400 KB per step, and wrapped steps need two-part zooming. |
| Pre-cut step images | Fast swipes, and wrapped parts are stitched into one image. Costs one pipeline stage and more bucket files. |
| **Both** (chosen by owner) | Pre-cut images for swiping, plus page images for the whole-page view. |

## Decided design

### Data

- Migration `0002`:
  - Add `part SMALLINT NOT NULL DEFAULT 0` to `steps`. The primary key becomes `(kit_id, page_no, step_no, part)`, so a wrapped step keeps all its boxes. This fixes the deferred `parse_detector_output` dedupe: dedupe only exact duplicates and keep the other parts.
  - Add `seq INT NOT NULL` to `steps`: the build order within the kit, starting at 0. Steps are ordered by page, then by the detector's reading order. The viewer orders by `seq`, never by `step_no`. The printed number encoding (`major*100+sub`) is ambiguous for large step numbers, so the viewer shows the position ("12 / 87") instead of the printed number.
  - Add `step_images (kit_id, seq, width_px, height_px, object_key)` and `page_images (kit_id, page_no, width_px, height_px, object_key)`. These hold the bucket objects for the crops and the web-sized pages.
- **Printed flag** (my call). `detect_steps.py` already knows which numbers it read (badge OCR, CV transfer or corner text) and which it generated (`number_panels`). Its JSON output gains `"printed": true|false`. The scraper uses that flag and stops labelling YOLO output as `model = "cv"`: the stored model name is `yolo11s` when the model ran.
- **Wrapped-step rule** (my call). Wrapping is detected within one page only.
  - On a page where at least half the boxes have `printed = true`, an unprinted box is a continuation of the nearest earlier printed box in reading order on that page. It gets that box's `step_no` and `seq`, and `part = 1, 2…`.
  - An unprinted box with no earlier printed box on its page stays its own step. That covers a continuation that crosses a page break, which v1 shows as its own card.
  - On pages with fewer printed boxes than that, every box is its own step.
- **Existing data.** The 20 kits' steps are plain pipeline output (all `model = cv`). Hand-made labels live separately in `tools/steps/labels` and are untouched. So migration `0002` deletes existing `steps` rows, and the 20 kits are simply re-run through the new pipeline. No backfill is needed.
- **"Has a manual"** means the kit has at least 3 steps and every step's image is uploaded. The publish step sets `kits.manual_ready_at` only after both are true, and `has_manual` is `manual_ready_at IS NOT NULL`. A kit with fewer than 3 detected steps stays "coming soon" and goes into the batch's review log.

### Pipeline (local, on the Mac)

1. **Existing:** download the PDF and render it with `scraper pages`.
2. **Existing:** detect with `scraper steps`, which batches each kit's pages, writes `seq` and `part`, and runs CV fallback when the model is unavailable.
3. **New:** `tools/steps/crop_steps.py <kit>`. For each step, it crops every part from the rendered page with a small margin of about 1%. Parts of a wrapped step are stacked vertically into one image. The result is WebP with a long edge of at most 1200 px at quality ~75, aiming at about 80 KB. The script also writes a web-sized page WebP with a long edge of at most 2000 px.
4. **New: publish** (`scraper publish --kit <id>`).
   - Uploads the images to the Railway bucket under content-hashed keys: `kits/<id>/steps/<seq>-<hash8>.webp` and `kits/<id>/pages/<page_no>-<hash8>.webp`. A re-run writes new keys and deletes the old ones, so images are cached forever without ever going stale.
   - Page images are made only for pages that have steps, since the whole-page view is their only use.
   - Then, in **one transaction against the production database**, it replaces the kit's `pages`, `steps`, `step_images` and `page_images` rows and sets `manual_ready_at`.
   - Detection runs against the local `gunpla_catalog`. Only `publish` writes to production. The production URL comes from the owner's session via `request_secret`, and delegated agents never run `publish` against production.
   - Production already has every `kits` row, with box art hot-linked from Bandai's `image_url`, so publish never touches `kits` apart from `manual_ready_at`.
5. **New:** a batch driver `cmd/process-catalog` that runs steps 1–4 for every kit without `manual_ready_at`.
   - It is resumable, logs failures and keeps going.
   - It writes a review log of kits with fewer than 3 steps or failed renders.
   - It runs overnight.

### API

- `GET /api/v1/kits/:id/build` returns:
  ```json
  { "kit": {...},
    "steps": [ { "seq", "step_no", "page_no", "image_url", "width", "height",
                 "boxes": [ { "x", "y", "w", "h" } ] } ],
    "pages": { "<page_no>": { "image_url", "width", "height" } } }
  ```
  The `boxes` are the step's parts in page coordinates, used for the whole-page outline.
- Image URLs are relative paths, `/files/kits/<id>/<object key>`, which the web app proxies to the API with a rewrite, the same way it already handles `/api`.
  - The API **streams the object from the bucket**, using bucket credentials in its Railway variables, with `Cache-Control: public, max-age=31536000, immutable` and `X-Robots-Tag: noindex`.
  - I chose streaming over presigned redirects: it means one round trip per image, it is cacheable forever because the keys are content-hashed, and the noindex header is on the image itself.
  - Without bucket variables (local dev), the route falls back to reading files under `data/`, like the existing dev route, so the app and tests work offline.
- The kit list gains `has_manual: bool`, which the grid uses for a "Manual ready" badge.
- No authentication or rate limiting in v1. The owner chose a public launch, and the images are small and cached. If traffic or abuse shows up, add a rate limit on `/files`.

### Web

- **`/kits/[id]`:** the kit page. It has the box art, the title and grade, and **Start building**, which also offers "Continue from step N" when progress is saved. When the kit has no steps, it shows "Manual coming soon".
- **`/kits/[id]/build?step=N`:** the fullscreen viewer.
  - Black background. The step image is contained to the viewport.
  - The top bar has ✕ (back to the kit page), the kit name and the "N / M" counter.
  - The bottom has the progress bar and the ◀ ▶ buttons.
  - **Input:** swipe left/right; tapping the right third or left third of the screen; ← → keys. Esc closes the viewer.
  - Preload N−1, N+1 and N+2.
  - A **Whole page** button opens the page image with the step's boxes outlined; a tap closes it. Pinch-zoom is allowed in that view only.
  - Progress is stored in `localStorage` per kit, as the per-device convenience.
- The grid cards link to `/kits/[id]`.

## Setup the owner's session does

- Create a Railway Storage Bucket in project `gunpla-platform` and wire its credentials into the `api` service variables.
- Supply the production DB URL via `request_secret` when publishing.

## Left to the builder

- Presign TTL and cache headers.
- The exact crop margin and WebP quality, within the size target.
- How the upload talks to the bucket: an S3 client in Rust or Python.
- The swipe implementation: pointer events, with no new dependency unless needed.
- Rollout order. The recommended order is: viewer and API against the 20 kits; then deploy; then the overnight catalog run.
