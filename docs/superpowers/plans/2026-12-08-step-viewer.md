# Fullscreen Step Viewer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship a LEGO-Builder-style fullscreen step viewer on Railway. It is fed by pre-cut step images in an object store, and the whole Gunpla catalog gets published through a local pipeline.

**Architecture:**
- The local pipeline (render, then detect, then crop) writes pre-cut WebP images and rows.
- A `publish` command:
  - uploads the images to a bucket under content-hashed keys;
  - swaps the kit's rows in the target database in one transaction.
- The axum API serves `/api/v1/kits/:id/build` and streams `/files/kits/...` objects through a `Store` trait. The trait has an S3 implementation in production and a filesystem one in dev and tests.
- Next.js adds `/kits/[id]` and `/kits/[id]/build`.

**Tech Stack:**
- Rust: axum 0.7, sqlx 0.8 (Postgres), clap, `rust-s3`.
- Python 3.12 through `uv` (opencv, pillow).
- Next.js 15 App Router, Tailwind, React Query, vitest.

**Spec:** `docs/superpowers/specs/2026-12-08-step-viewer-design.md`

## Global Constraints

- Step image: WebP, long edge ≤ 1200 px, quality 75, margin 1% of page size. Page image: WebP, long edge ≤ 2000 px, quality 75.
- Object keys:
  - `kits/<id>/steps/<seq>-<hash8>.webp`
  - `kits/<id>/pages/<page_no>-<hash8>.webp`
  - `hash8` is the first 8 hex characters of the SHA-256 of the file bytes.
- Image responses carry `Cache-Control: public, max-age=31536000, immutable` and `X-Robots-Tag: noindex`. The kit and build pages carry `robots: noindex`.
- `has_manual` ⇔ `kits.manual_ready_at IS NOT NULL`. `publish` sets it only when the kit has ≥ 3 steps and every step image is uploaded.
- Wrapped-step rule:
  - It applies on a page where ≥ 50% of the boxes have `printed = true`.
  - On such a page, an unprinted box joins the nearest earlier printed box in reading order on the same page, taking the same `seq` and `step_no` with `part = 1, 2…`.
  - Every other box is its own step with `part = 0`.
- `seq` is 0-based and ordered by `page_no`, then by detector reading order. The viewer orders by `seq` and shows `N / M` with `N = seq + 1`. It never shows `step_no`.
- The stored model name is `yolo11s` when the model ran, and `cv` otherwise.
- Only the owner's session runs `publish` against production. Delegates use `DATABASE_URL=postgres:///gunpla_catalog` and the filesystem store only.
- No new web dependencies. Swipe uses pointer events.
- Every commit message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Republishing a kit, or a publish that fails halfway.** The kit must keep its previous published version intact. Objects are uploaded first, the rows are swapped in one transaction, and only after the commit are the old keys deleted (Task 5).
2. **A kit with fewer than 3 steps, or never published.** `/build` returns 404, `has_manual` is false and the kit page says "Manual coming soon" (Tasks 2, 6, 7).
3. **`?step=` out of range, non-numeric or negative.** The viewer clamps it into `[1, M]` and never crashes (Task 8).
4. **A malicious `/files` path** (`..`, an absolute path or another kit's prefix). The route answers 404 and never reads outside `kits/<id>/` (Task 6).
5. **A step image that fails to load.** The viewer shows "Couldn't load this step — tap to retry", and navigation still works (Task 8).

---

### Task 1: Detector marks printed numbers and model source

**Files:**
- Modify: `tools/steps/detect_steps.py` (`number_panels`, `find_panels_with_model`, `detect_steps`)
- Test: `tools/steps/test_detect.py`

**Interfaces:**
- Produces: every detector JSON box gains `"printed": bool` and `"source": "yolo" | "cv"`, and keeps its existing keys. `printed` is true when the `step_no` came from badge OCR, CV transfer or corner text, and false when `number_panels` generated it.

- [ ] **Step 1: Write the failing tests**
  - `test_boxes_report_printed_and_source`: for `data/pages/5545/7.png`, every box has a bool `printed` and `source in {"yolo","cv"}`. The boxes with `step_no` in 801–808 have `printed is True`.
  - `test_generated_numbers_not_printed`: for `data/pages/67/2.png` with `GUNPLA_PANEL_WEIGHTS=/nonexistent/x.pt`, every box has `source == "cv"`. Any box whose `step_no` was generated has `printed is False`.
  - Skip each test if its page is missing.
- [ ] **Step 2: Run** `uv run --with pytest --with opencv-python-headless --with pytesseract --with numpy pytest tools/steps/test_detect.py -q -k "printed"`. Expect FAIL with `KeyError: 'printed'`.
- [ ] **Step 3: Implement.** In `detect_steps`, set `printed = "step_no" in box` before `number_panels` runs. Set `source` from whether `model_panels` returned boxes or fell back to CV. Keep the numbering cache unchanged.
- [ ] **Step 4: Run the whole** `pytest tools/steps -q`. Expect everything to pass, including the golden fixture. If the golden comparison fails only on the new keys, drop those keys before comparing.
- [ ] **Step 5: Commit** `feat(viewer): detector reports printed numbers and source`.

### Task 2: Schema and DB functions

**Files:**
- Create: `crates/gunpla-db/migrations/0002_viewer.sql`
- Modify: `crates/gunpla-db/src/lib.rs`
- Test: `crates/gunpla-db/tests/viewer.rs` (`#[sqlx::test]`)

**Interfaces:**
- Migration:
  - `DELETE FROM steps;`
  - `steps` gains `seq INT NOT NULL`, `part SMALLINT NOT NULL DEFAULT 0`, and PK `(kit_id, page_no, step_no, part)`.
  - New table `step_images(kit_id BIGINT REFERENCES kits ON DELETE CASCADE, seq INT, width_px INT, height_px INT, object_key TEXT, PRIMARY KEY(kit_id, seq))`.
  - New table `page_images(kit_id, page_no BIGINT, width_px INT, height_px INT, object_key TEXT, PRIMARY KEY(kit_id, page_no))`.
  - `kits` gains `manual_ready_at TIMESTAMPTZ NULL`.
- Produces:
  - `Step` gains `pub seq: i32, pub part: i16`.
  - `pub struct StepImage { kit_id: i64, seq: i32, width_px: i32, height_px: i32, object_key: String }`
  - `pub struct PageImage { kit_id: i64, page_no: i64, width_px: i32, height_px: i32, object_key: String }`
  - `Kit` gains `pub manual_ready_at: Option<DateTime<Utc>>` and a serialized `has_manual: bool` that is computed, not stored.
  - `pub async fn publish_kit(pool: &PgPool, kit_id: i64, pages: &[Page], steps: &[Step], step_images: &[StepImage], page_images: &[PageImage]) -> anyhow::Result<Vec<String>>`. It runs in one transaction:
    - replaces the kit's `pages`, `steps`, `step_images` and `page_images`;
    - sets `manual_ready_at = now()` if `distinct seq ≥ 3` and every seq has an image, and `NULL` otherwise;
    - returns the object keys that the old rows had and the new ones do not.
  - `pub async fn build_data(pool: &PgPool, kit_id: i64) -> anyhow::Result<Option<(Kit, Vec<Step>, Vec<StepImage>, Vec<PageImage>)>>` returns `None` when the kit is missing or `manual_ready_at IS NULL`.
  - `pub async fn kits_without_manual(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<Kit>>` returns Gunpla kits with a `pdf_url` and no `manual_ready_at`, ordered by id.

- [ ] **Step 1: Write the failing tests**
  - `publish_sets_ready_with_three_steps`: publishing 3 steps with 3 images gives `build_data` = `Some`, with steps ordered by `seq`.
  - `publish_two_steps_not_ready`: publishing 2 steps gives `build_data` = `None`.
  - `missing_image_not_ready`: publishing 3 steps with 2 images gives `None`.
  - `republish_returns_stale_keys`: publish with keys A, B, C, then again with A, B, D. The second call returns `["C"]`.
  - `wrapped_parts_share_seq`: two rows with the same `seq`, `part` 0 and 1, both round-trip.
- [ ] **Step 2: Run** `DATABASE_URL=postgres:///gunpla_catalog cargo test -p gunpla-db --test viewer`. Expect FAIL to compile.
- [ ] **Step 3: Implement** the migration and functions. `replace_steps` writes `seq` and `part`. `list_kits` and `get_kit` select `manual_ready_at`.
- [ ] **Step 4: Run** `cargo test -p gunpla-db` and `DATABASE_URL=… cargo test -p gunpla-api`. Expect PASS. Fix the API tests that build `Kit` literals.
- [ ] **Step 5: Commit** `feat(viewer): schema for step parts, images and manual readiness`.

### Task 3: Scraper assigns seq, parts and model

**Files:**
- Modify: `apps/scraper/src/steps.rs`
- Test: `apps/scraper/src/steps.rs` (`#[cfg(test)]`)

**Interfaces:**
- Consumes: the Task 1 JSON (`printed`, `source`) and the Task 2 `Step { seq, part }`.
- Produces: `pub fn sequence_pages(kit_id: i64, pages: &[(i64, Vec<RawStep>)]) -> Vec<Step>`. `RawStep` gains `printed: bool` and `source: String`. The model is `"yolo11s"` when `source == "yolo"`, and `"cv"` otherwise. `parse_detector_output` returns `Vec<RawStep>` in emitted order and no longer dedupes by `step_no`. It still validates the coordinates.

- [ ] **Step 1: Write the failing tests**
  - `unprinted_joins_previous_printed`: page boxes are `[A printed 3, B unprinted, C printed 4]`. Expect seq 0 = {A part 0, B part 1} and seq 1 = C.
  - `unprinted_first_box_is_own_step`: `[B unprinted, A printed 3]` with 1 of 2 printed gives two steps.
  - `mostly_unprinted_page_no_merge`: `[printed, unprinted, unprinted]` gives three steps.
  - `seq_continues_across_pages`: page 2 starts at the last seq + 1.
  - `model_name_from_source`: a `yolo` source gives `"yolo11s"`.
- [ ] **Step 2: Run** `cargo test -p gunpla-scraper --lib steps`. Expect FAIL.
- [ ] **Step 3: Implement** `sequence_pages` with the rule from Global Constraints, and use it in `process_kit`.
- [ ] **Step 4: Run** `DATABASE_URL=postgres:///gunpla_catalog cargo test -p gunpla-scraper`. Expect PASS. Then run `cargo run -q -p gunpla-scraper -- steps --kit 67` against the local DB, and check `select seq, part from steps where kit_id=67` shows contiguous seq values.
- [ ] **Step 5: Commit** `feat(viewer): sequence steps and stitch wrapped parts`.

### Task 4: Crop tool

**Files:**
- Create: `tools/steps/crop_steps.py`, `tools/steps/test_crop_steps.py`

**Interfaces:**
- Produces: the CLI `uv run tools/steps/crop_steps.py OUT_DIR < manifest.json`.
  - Input manifest: `{"kit_id": int, "pages": [{"page_no": int, "image_path": str}], "steps": [{"seq": int, "page_no": int, "boxes": [{"x","y","w","h"}]}]}`, with the boxes normalized and ordered by part.
  - stdout gives one JSON object: `{"steps": [{"seq", "file", "width", "height", "hash8"}], "pages": [{"page_no", "file", "width", "height", "hash8"}]}`. The files are written into `OUT_DIR`, and only pages that have steps get a page image.
- Function: `crop_step(page_img, boxes, margin=0.01, max_edge=1200) -> PIL.Image`. Each box is expanded by the margin and clamped to the page. Parts are stacked vertically, centered on a white background.

- [ ] **Step 1: Write the failing tests** on a synthetic 2000×1000 PNG made with numpy:
  - `test_single_box_crop_size`: a box (0.1, 0.1, 0.2, 0.2) gives a width of about 0.22×2000 (±2 px).
  - `test_parts_stacked_vertically`: two boxes give height = sum of the part heights and width = the max part width.
  - `test_long_edge_capped`: a full-page box gives a long edge of exactly 1200 for the step and exactly 2000 for the page.
  - `test_manifest_roundtrip`: the CLI writes WebP files whose `hash8` equals sha256(bytes)[:8], and leaves out pages without steps.
- [ ] **Step 2: Run** `uv run --with pytest --with pillow --with numpy pytest tools/steps/test_crop_steps.py -q`. Expect FAIL.
- [ ] **Step 3: Implement** with PEP 723 deps `["pillow"]`. Save at WebP quality 75.
- [ ] **Step 4: Run** the tests. Expect PASS.
- [ ] **Step 5: Commit** `feat(viewer): crop steps and pages to webp`.

### Task 5: Object store and `publish` command

**Files:**
- Create: `crates/gunpla-store/` (`Cargo.toml`, `src/lib.rs`), and add it to the workspace members.
- Create: `apps/scraper/src/publish.rs`
- Modify: `apps/scraper/src/main.rs` (`Publish` subcommand), `apps/scraper/src/lib.rs`, `apps/scraper/Cargo.toml`
- Test: `crates/gunpla-store/src/lib.rs` unit tests; `apps/scraper/tests/publish.rs`

**Interfaces:**
- Produces (gunpla-store):
  - `#[async_trait] pub trait Store: Send + Sync { async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()>; async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>>; async fn delete(&self, key: &str) -> anyhow::Result<()>; }`
  - `pub struct FsStore { root: PathBuf }`
  - `pub struct S3Store` (built on `rust-s3`)
  - `pub fn store_from_env() -> anyhow::Result<Box<dyn Store>>`. It returns S3 when `BUCKET_NAME`, `BUCKET_ENDPOINT`, `BUCKET_ACCESS_KEY_ID`, `BUCKET_SECRET_ACCESS_KEY` and `BUCKET_REGION` are all set. Otherwise it returns `FsStore` at `$GUNPLA_STORE_DIR`, defaulting to `<repo>/data/objects`.
  - `pub fn valid_key(kit_id: i64, key: &str) -> bool`. It is true only for `kits/<kit_id>/(steps|pages)/<digits>-<8 hex>.webp`.
- Produces (scraper): `gunpla-scraper publish --kit <id>`.
  1. Reads the kit's pages and steps from `DATABASE_URL` (local).
  2. Runs `crop_steps.py` into a temp dir.
  3. Puts every file into the store.
  4. Calls `publish_kit` on `PUBLISH_DATABASE_URL`, which defaults to `DATABASE_URL`.
  5. Deletes the stale keys it returns.

  Upload failures abort before step 4.

- [ ] **Step 1: Write the failing tests**
  - `fs_store_roundtrip`
  - `valid_key_rejects_traversal`, covering `kits/1/../2/x`, `/etc/passwd`, `kits/2/steps/1-abcdef12.webp` for kit 1, and a missing hash.
  - `publish_writes_objects_and_rows` (sqlx::test with FsStore in a tempdir, with kit 67 pages if present, otherwise skip): objects exist and `build_data` is `Some`.
  - `republish_deletes_stale_objects`: change one step's box and publish again. The old key file is gone.
  - `failed_upload_keeps_previous_version`: use a `Store` stub that errors on the Nth put. The previous rows and objects are unchanged.
- [ ] **Step 2: Run** `DATABASE_URL=postgres:///gunpla_catalog cargo test -p gunpla-store -p gunpla-scraper`. Expect FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests. Expect PASS. Then run `cargo run -q -p gunpla-scraper -- publish --kit 67` locally and check that `data/objects/kits/67/steps/` has `.webp` files.
- [ ] **Step 5: Commit** `feat(viewer): object store and publish command`.

### Task 6: API build endpoint and file streaming

**Files:**
- Modify: `apps/api/src/routes.rs`, `apps/api/src/main.rs`, `apps/api/Cargo.toml`
- Test: `apps/api/tests/api.rs`

**Interfaces:**
- Consumes: `build_data` from Task 2, and `Store` and `valid_key` from Task 5.
- Produces:
  - `AppState { pool, store: Arc<dyn Store> }`.
  - `GET /api/v1/kits/:id/build` returns 404 unless the kit is ready. Otherwise it returns `{"kit": Kit, "steps": [{"seq", "step_no", "page_no", "image_url", "width", "height", "boxes": [{"x","y","w","h"}]}], "pages": {"<page_no>": {"image_url", "width", "height"}}}`, with `image_url = "/files/<object_key>"`.
  - `GET /files/*key` streams from the store with `Content-Type: image/webp` and the cache and noindex headers. It returns 404 when `valid_key` is false or the object is missing.
  - The old `/files/pages/...` dev route is removed.
  - Kit JSON includes `has_manual`.

- [ ] **Step 1: Write the failing tests** (sqlx::test with `FsStore` tempdir):
  - `build_404_when_not_ready`
  - `build_returns_ordered_steps_with_boxes`: a wrapped step has 2 boxes.
  - `files_streams_with_headers`: checks both header values.
  - `files_rejects_traversal`
  - `kit_list_has_manual_flag`
- [ ] **Step 2: Run** `DATABASE_URL=postgres:///gunpla_catalog cargo test -p gunpla-api`. Expect FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests. Expect PASS.
- [ ] **Step 5: Commit** `feat(viewer): build endpoint and cached image streaming`.

### Task 7: Kit page and grid links

**Files:**
- Create: `apps/web/app/kits/[id]/page.tsx`, `apps/web/lib/api.ts`, `apps/web/lib/progress.ts`, `apps/web/lib/progress.test.ts`
- Modify: `apps/web/app/page.tsx` (cards link to `/kits/[id]`, with a "Manual ready" badge when `has_manual`), `apps/web/next.config.js` (add a `/files/:path*` rewrite to the API)

**Interfaces:**
- Produces:
  - `lib/api.ts`: `fetchKit(id: number): Promise<Kit>` and `fetchBuild(id: number): Promise<Build | null>` (null on 404), plus the types `Kit` (with `has_manual`), `Build`, `BuildStep` and `BuildPage`, matching Task 6.
  - `lib/progress.ts`: `loadProgress(kitId: number): number | null` and `saveProgress(kitId: number, seq: number): void`. The localStorage key is `gunpla:progress:<kitId>`. Every access is wrapped in try/catch, and invalid stored values return null.
- The page shows box art, title and grade. When `has_manual` is true it shows **Start building**, which links to `/kits/<id>/build`. With saved progress it also shows **Continue from step N**, linking to `?step=N`. Otherwise it shows "Manual coming soon". Metadata is `robots: { index: false }`.

- [ ] **Step 1: Write the failing tests** (vitest):
  - `progress round-trips`
  - `progress returns null for garbage`
  - `progress survives throwing localStorage`
- [ ] **Step 2: Run** `cd apps/web && npx vitest run lib/progress.test.ts`. Expect FAIL.
- [ ] **Step 3: Implement** the libs and the page.
- [ ] **Step 4: Run** `npx vitest run && npx next build`. Expect PASS and a successful build.
- [ ] **Step 5: Commit** `feat(viewer): kit page with start/continue`.

### Task 8: Fullscreen viewer

**Files:**
- Create: `apps/web/app/kits/[id]/build/page.tsx`, `apps/web/app/kits/[id]/build/Viewer.tsx`, `apps/web/lib/viewer.ts`, `apps/web/lib/viewer.test.ts`

**Interfaces:**
- Consumes: `fetchBuild` and the `progress` functions from Task 7.
- Produces (`lib/viewer.ts`):
  - `clampStep(raw: string | null, total: number): number`. Its input and output are 1-based. Bad or empty input gives 1.
  - `preloadTargets(step: number, total: number): number[]` returns the in-range values of `[step-1, step+1, step+2]`.
  - `swipeDirection(dx: number, dy: number, minPx = 50): -1 | 0 | 1`. A horizontal move with `|dx| ≥ minPx` and `|dx| > |dy|` gives -1 when moving left (next) or 1 when moving right (previous).
  - `tapZone(x: number, width: number): "prev" | "next" | "none"`: the left third is prev, the right third is next, and the middle is none.
- Viewer layout:
  - black fullscreen;
  - top bar with ✕ (to `/kits/<id>`), the kit name and `N / M`;
  - the step image with `object-contain`;
  - bottom progress bar with ◀ ▶.
- Viewer behavior:
  - Input: ← → keys, Esc closes, tap zones and swipe.
  - It preloads the targets with `new Image()`.
  - It writes `?step=` with `router.replace` and saves progress on every change.
  - **Whole page** opens an overlay with the page image and the step's boxes outlined as absolutely positioned divs in percentages. A tap closes it.
  - When an image fails to load it shows "Couldn't load this step — tap to retry".
  - When `fetchBuild` returns null it redirects to `/kits/<id>`.
  - Metadata is noindex.

- [ ] **Step 1: Write the failing tests:**
  - `clampStep`: `("5", 10)` gives 5; `("0", 10)` gives 1; `("99", 10)` gives 10; `("abc", 10)` gives 1; `(null, 10)` gives 1.
  - `preloadTargets(1, 3)` gives `[2, 3]`.
  - `swipeDirection`: `(-80, 10)` gives -1; `(30, 0)` gives 0; `(60, 90)` gives 0.
  - `tapZone`: `(10, 300)` gives "prev"; `(150, 300)` gives "none"; `(290, 300)` gives "next".
- [ ] **Step 2: Run** `npx vitest run lib/viewer.test.ts`. Expect FAIL.
- [ ] **Step 3: Implement** the libs and the viewer.
- [ ] **Step 4: Run** `npx vitest run && npx next build`. Expect PASS. Then do a manual check with the local API (`GUNPLA_STORE_DIR` default, kit 67 published in Task 5): `/kits/67/build` swipes, the whole-page view opens, and reloading keeps the step.
- [ ] **Step 5: Commit** `feat(viewer): fullscreen step viewer`.

### Task 9: Catalog batch driver

**Files:**
- Create: `cmd/process-catalog`, an executable bash script.

**Interfaces:**
- Consumes: the scraper subcommands `pages`, `steps` and `publish`, and `kits_without_manual` through a new `gunpla-scraper pending --limit N` subcommand that prints one kit id per line from `PUBLISH_DATABASE_URL`.
- Behavior: `cmd/process-catalog [--limit N] [--dry-run]`.
  - For each pending kit it runs pages, then steps, then publish.
  - It appends `<id>\tok|<stage>-failed\t<steps>` to `data/catalog-run.tsv`, and continues after a failure.
  - It appends kits with fewer than 3 steps to `data/catalog-review.txt`.
  - `--dry-run` only prints the ids.

- [ ] **Step 1: Add the `pending` subcommand** with a sqlx test, `pending_lists_unready_kits`.
- [ ] **Step 2: Write the script.** Run `cmd/process-catalog --limit 2 --dry-run` against the local DB and check that it prints 2 ids.
- [ ] **Step 3: Run** `cmd/process-catalog --limit 2` locally with the FsStore. Check that `data/catalog-run.tsv` has 2 rows.
- [ ] **Step 4: Commit** `feat(viewer): catalog batch driver`.

### Task 10: Ship (owner's session, inline — not delegated)

- [ ] Create the Railway bucket in project `gunpla-platform`. Set the `BUCKET_*` variables on `api` (as Railway references), and `API_URL` on `web` if it is missing.
- [ ] Get the production DB URL via `request_secret`. Run the migrations on production through the API's startup migrations, or with `sqlx migrate run`.
- [ ] Re-run `steps` for the 20 local kits, then publish them with `PUBLISH_DATABASE_URL=<prod>` and the bucket env.
- [ ] Deploy `api` and `web`. Use `/browse` on the live site to check that the grid badge, the kit page, viewer swipes, the whole-page view, resume and the `X-Robots-Tag` header all work.
- [ ] Start `cmd/process-catalog` detached for the overnight run. Report the counts and the review list in the Inbox.
