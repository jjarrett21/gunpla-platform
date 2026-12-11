# Website UX Overhaul Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Server-side search that finds kits the way builders type, plus a phone-first home page, kit page and header, proven by scripted browser run-throughs.

**Architecture:**
- Postgres normalises kit text into two indexed columns: `search_words` and `search_compact` (pg_trgm GIN).
- `gunpla-db::list_kits` parses the query into grade and text tokens. It matches every token and falls back to trigram similarity when nothing matches.
- The API exposes `manual`, `sort` and `ids` params and a `fuzzy` flag.
- The Next.js home page is rebuilt from small components: search-as-you-type, URL state, grade chips, a "Continue building" shelf and a hide-on-scroll header.
- A Playwright suite exercises the journeys from the spec.

**Tech Stack:** Rust (axum 0.7, sqlx/Postgres, `#[sqlx::test]`), Postgres `pg_trgm` + `unaccent`, Next.js 15 App Router, React 19, Tailwind v4, vitest, `@playwright/test`.

**Spec:** `docs/superpowers/specs/2026-12-10-website-ux-overhaul-design.md`

## Global Constraints

- "Has a manual" means `manual_ready_at IS NOT NULL`. Never use `pdf_url` for it.
- The website always queries with `gunpla_only = true`.
- Existing URLs `/kits/:id` and `/kits/:id/build?step=N` (1-based) keep working.
- Progress stays in the existing localStorage format: `gunpla:progress:<id>` holds the 0-based seq. New key `gunpla:progress-at:<id>` holds epoch milliseconds.
- Search input debounce is 200 ms. The API target is p95 < 150 ms on about 2,800 kits.
- The header background is opaque. It hides on scroll down and shows on scroll up, using `transform` (no layout shift).
- Phone grid: 2 columns at 390 px. 3 columns at ≥ 640 px, 4 at ≥ 1024 px, 5 at ≥ 1280 px.
- Grade chips, in order: All, HG, RG, MG, PG, RE/100, MGSD, MGEX, SD, EG. The **Manual ready** toggle is on by default.
- Limited-edition markers rank lower but are never hidden: `LIMITED`, `GUNDAM BASE`, `ガンダムベース`.
- Colours use the `primary-*` (blue alias) palette from `apps/web/app/globals.css`. Any new colour name needs a `@theme` entry.
- Delegates use only the local DB `postgres:///gunpla_catalog`. Never set `PUBLISH_DATABASE_URL` or `BUCKET_*`. Never touch Railway.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Queries that normalise to nothing** ("--", spaces, "/"). Treat them as no query: newest order, no error, `fuzzy=false`. Test owner: Task 2.
2. **Queries containing `%`, `_` or `\`.** Match literally, never as wildcards. Test owner: Task 2.
3. **Japanese-only queries** ("エアリアル", "ガンダム エアリアル"). They must find the kit. Test owner: Task 2.
4. **Progress storage that's missing, unavailable or corrupt** (throws, or holds non-numbers). Shelf hidden, no crash. Test owner: Task 5.
5. **Progress for kits the API no longer returns** (`ids=` returns fewer kits). The shelf skips them silently. Test owner: Task 7.

---

### Task 1: Search columns migration

**Files:**
- Create: `crates/gunpla-db/migrations/0003_search.sql`
- Test: `crates/gunpla-db/tests/search.rs`

**Interfaces:**
- Produces: SQL function `gunpla_norm(text) RETURNS text IMMUTABLE`. Columns `kits.search_words TEXT NOT NULL DEFAULT ''` and `kits.search_compact TEXT NOT NULL DEFAULT ''`, maintained by the trigger `kits_search_tg` (BEFORE INSERT OR UPDATE). GIN `gin_trgm_ops` indexes `kits_search_words_trgm` and `kits_search_compact_trgm`.

`gunpla_norm(s)` applies these steps in order:
1. `normalize(s, NFKC)`
2. `lower`
3. `public.unaccent` (wrap it in an IMMUTABLE SQL function so it can be indexed)
4. replace `ν` with `nu`
5. `regexp_replace('[^[:alnum:]]+', ' ', 'g')` (`[:alnum:]` includes kana and kanji in a UTF-8 DB)
6. `btrim`

The other two values:
- `search_words = gunpla_norm(concat_ws(' ', name_en, name, product_code, grade, series))`
- `search_compact = replace(search_words, ' ', '')`

The migration backfills existing rows with `UPDATE kits SET name = name`.

- [ ] **Step 1: Write failing tests** in `tests/search.rs` (`#[sqlx::test(migrations = "./migrations")]`):
  - `norm_handles_greek_roman_and_punctuation`: `gunpla_norm('ν GUNDAM Ver.Ka')` = `'nu gundam ver ka'`, `gunpla_norm('ZAKU Ⅱ')` = `'zaku ii'`, `gunpla_norm('RX-78-2')` = `'rx 78 2'`, and `gunpla_norm('ガンダム・エアリアル')` = `'ガンダム エアリアル'`.
  - `trigger_fills_search_columns`: upsert a kit with `name_en = "MG 1/100 WING GUNDAM ZERO EW"`. Then `search_words` contains `'wing gundam zero'` and `search_compact` contains `'winggundamzero'`.
  - `update_refreshes_search_columns`: change `name_en`, and the columns reflect the new value.
- [ ] **Step 2:** Run `cargo test -p gunpla-db --test search`. Expected: FAIL, because the function and columns don't exist.
- [ ] **Step 3:** Write `0003_search.sql`: `CREATE EXTENSION IF NOT EXISTS pg_trgm; CREATE EXTENSION IF NOT EXISTS unaccent;`, then the function, columns, trigger, backfill and indexes as specified above.
- [ ] **Step 4:** Run `cargo test -p gunpla-db`. Expected: PASS, with all existing db and viewer tests still green.
- [ ] **Step 5:** Commit `feat(db): normalised search columns with trigram indexes`.

### Task 2: Search query, filters and ranking in `list_kits`

**Files:**
- Modify: `crates/gunpla-db/src/lib.rs` (`KitQuery`, `append_kit_filters`, `list_kits`, `get_kit`, `Kit`, `Serialize for Kit`)
- Create: `crates/gunpla-db/src/search.rs` (pure query parsing)
- Test: `crates/gunpla-db/tests/search.rs` (extend); unit tests in `search.rs`

**Interfaces:**
- Produces:
  - `pub enum KitSort { Relevance, Newest }`
  - `KitQuery` gains `manual_only: bool`, `sort: Option<KitSort>` (None means Relevance when the query has text tokens, otherwise Newest) and `ids: Option<Vec<i64>>`
  - `pub struct KitPage { pub items: Vec<Kit>, pub total: i64, pub fuzzy: bool }`
  - `pub async fn list_kits(pool, q: &KitQuery) -> anyhow::Result<KitPage>`. This changes the return type, so update every caller: `apps/api`, `tests/db.rs`, `apps/scraper` if it uses it.
  - `Kit` gains `#[sqlx(default)] pub step_count: i64`, serialised as `step_count`. `get_kit` and `list_kits` select it as `(SELECT count(*) FROM steps s WHERE s.kit_id = kits.id)::bigint AS step_count`.
  - `pub fn parse_query(raw: &str) -> ParsedQuery { grade: Option<String>, tokens: Vec<String> }` in `search.rs`. It lowercases, splits on non-alphanumerics, and maps the first grade token to its canonical grade. Grade tokens: `hg rg mg pg eg sd mgsd mgex fm`; `re100` and `re 100` map to `RE/100`. Grade tokens map to upper-case canonical values. Normalising `ν` is still done in SQL through `gunpla_norm`, so tokens are bound through `gunpla_norm($n)`.

**Matching (primary):** every text token must match:
- a token longer than one character: `(search_words LIKE '%'||tok||'%' OR search_compact LIKE '%'||tok||'%')`;
- a one-character token: `search_words ~ ('(^| )'||tok)`.

Escape `% _ \` in tokens before binding, as the current code does. A parsed grade adds `grade = $g` (ANDed with `q.grade` when that is also set). `manual_only` adds `manual_ready_at IS NOT NULL`, and `ids` adds `id = ANY($ids)`.

**Fallback:** only when the primary total is 0, there is at least one text token, and `ids` is None. Every token must satisfy `word_similarity(gunpla_norm(tok), search_words) > 0.5`. Order by the sum of `word_similarity` descending. Set `fuzzy = true`.

**Relevance order:**
1. `manual_ready_at IS NOT NULL` DESC.
2. Score DESC: +3 if every token is found in `gunpla_norm(name_en)`; +2 if `gunpla_norm(name_en)` contains `' '||first_token` within its first three words; −2 if `name_en`/`name` matches `LIMITED|GUNDAM BASE|ガンダムベース` (case-insensitive); plus `similarity(search_words, gunpla_norm(full query))`.
3. `release_date DESC NULLS LAST`, then `id DESC`.

**Newest order:** `manual_ready_at IS NOT NULL` DESC, `release_date DESC NULLS LAST`, `id DESC`.

- [ ] **Step 1: Unit tests in `search.rs`:**
  - `parse_query("mg zaku")` gives grade `MG` and tokens `["zaku"]`.
  - `parse_query("RE/100 hammer")` gives grade `RE/100`.
  - `parse_query("--  /")` gives no grade and no tokens.
  - `parse_query("hg mg aerial")` gives grade `HG` and tokens `["mg","aerial"]` (only the first grade token counts).
- [ ] **Step 2: DB acceptance test `search_acceptance_table`.**
  - Seed these kits (all `is_gunpla`, all `manual_ready_at = now()` unless noted):
    - 1 `MG 1/100 WING GUNDAM ZERO EW`, grade MG
    - 2 `MG 1/100 ZAKU II Ver.2.0`, grade MG
    - 3 `HG 1/144 ZAKU II`, grade HG
    - 4 `HG 1/144 GUNDAM AERIAL`, grade HG
    - 5 `RG 1/144 RX-78-2 GUNDAM`, grade RG
    - 6 `HG 1/144 STRIKE FREEDOM GUNDAM`, grade HG
    - 7 `MG 1/100 ν GUNDAM Ver.Ka`, grade MG
    - 8 `HG 1/144 GUNDAM BARBATOS LUPUS`, grade HG
    - 9 `RG 1/144 THE GUNDAM BASE LIMITED RX-78-2`, grade RG
    - 10 `HG 1/144 GUNDAM AERIAL REBUILD`, grade HG, `manual_ready_at = NULL`
    - The Japanese `name` of kit 4 is `HG 1/144 ガンダム・エアリアル`.
  - Assert the first result id (with `manual_only = true`, `gunpla_only = true`):
    - "wing zero" → 1
    - "mg zaku" → only 2 returned
    - "hg aerial" → 4
    - "rx78" → 5 before 9
    - "strikefreedom" → 6
    - "nu gundam" → 7
    - "barbatos lupis" → 8, with `fuzzy = true`
    - "エアリアル" → 4
    - "100%" → 0 results, `fuzzy = false`
    - "--" → all 9 manual-ready kits in newest order
    - with `manual_only = false`, "aerial" returns 4 before 10
- [ ] **Step 3: DB tests.**
  - `ids_filter_returns_only_requested`: `ids = [3, 8, 999]` returns exactly 3 and 8.
  - `step_count_is_reported`: insert 4 steps for a kit; both `get_kit` and `list_kits` report `step_count = 4`.
- [ ] **Step 4:** Run `cargo test -p gunpla-db`. Expected: FAIL on the new tests.
- [ ] **Step 5:** Implement `parse_query`, `KitSort`, `KitPage`, the new `append_kit_filters`, the fallback and the ordering described above, plus `step_count`. Update callers.
- [ ] **Step 6:** Run `cargo test --workspace`. Expected: PASS.
- [ ] **Step 7:** Commit `feat(db): token search with grade parsing, fuzzy fallback and relevance ranking`.

### Task 3: Grade backfill from English names

**Files:**
- Modify: `apps/scraper/src/parse.rs` (`parse_grade`)
- Modify: `apps/scraper/src/main.rs` (new subcommand)
- Create: `apps/scraper/src/grades.rs`
- Test: unit tests in `parse.rs`; `apps/scraper/tests/grades.rs`

**Interfaces:**
- Produces:
  - `pub fn parse_grade_full(brand: &str, name: &str, name_en: Option<&str>) -> Option<String>`. It returns the existing `parse_grade(brand, name)` result if that is Some, otherwise the result of `grade_from_name_en`. Its leading-word map:
    - `HG*` (HG, HGUC, HGBF, HGCE, HGAC, HGBD, HGIBO and so on: any word starting with `HG`) → HG
    - `RG` → RG; `MG` → MG; `PG` → PG; `RE/100` → RE/100
    - `MGSD` → MGSD; `MGEX` → MGEX
    - `SD` or a name starting `BB SENSHI` → SD
    - a name starting `ENTRY GRADE` → EG
    - a name starting `FULL MECHANICS` → FM
    - anything else → None
  - Subcommand `gunpla-scraper backfill-grades`. It reads every kit with `grade IS NULL` from `DATABASE_URL` and sets `grade = parse_grade_full(...)` when that is Some. It prints `backfilled <n> of <m>`. It is idempotent.
  - The crawl path (`crawl.rs:76`) calls `parse_grade_full` with `name_en` when it is known.
- [ ] **Step 1:** Unit tests for each row of the map above, plus `"30MM 1/144 OPTION ARMOR"` → None and `"HGUC 1/144 GELGOOG"` → HG.
- [ ] **Step 2:** Integration test `backfill_sets_only_null_grades` (`#[sqlx::test]` with the gunpla-db migrations, following the pattern of the existing scraper tests). Seed 3 kits: one with a NULL grade and an `HGUC` name_en, one with a NULL grade and a `30MM` name, and one with grade `MG` and an `HG` name_en. Run the backfill function. The grades become HG, NULL and MG (unchanged).
- [ ] **Step 3:** Run `cargo test -p gunpla-scraper`. Expected: FAIL.
- [ ] **Step 4:** Implement it and wire up the subcommand.
- [ ] **Step 5:** Run `cargo test --workspace`. Expected: PASS. Then run `DATABASE_URL=postgres:///gunpla_catalog cargo run -p gunpla-scraper -- backfill-grades` locally. It prints `backfilled N of M` with N > 0.
- [ ] **Step 6:** Commit `feat(scraper): derive missing grades from English names + backfill-grades`.

### Task 4: API parameters

**Files:**
- Modify: `apps/api/src/routes.rs` (`KitsListQuery`, `KitsListResponse`, `list_kits_handler`)
- Test: `apps/api/tests/api.rs`

**Interfaces:**
- Consumes: Task 2's `KitQuery`, `KitPage` and `KitSort`.
- Produces: `GET /api/v1/kits` accepts:
  - `q`;
  - `grade`;
  - `page`;
  - `manual` (`1`/`true` → `manual_only`; anything else or absent → false);
  - `sort` (`relevance` | `newest`; any other value → 400);
  - `ids` (comma-separated i64, at most 50; non-numeric or more than 50 → 400).

  The response is `{ items, total, page, per_page, fuzzy }`. Items include `step_count`. `GET /api/v1/kits/:id` includes `step_count`. `PER_PAGE` stays 24. With `ids`, per_page is 50 and page is 1.
- [ ] **Step 1:** API tests:
  - `list_supports_manual_filter`;
  - `list_rejects_bad_sort` (400);
  - `list_rejects_more_than_50_ids` (400);
  - `list_ids_returns_requested`;
  - `list_reports_fuzzy_flag` (the "barbatos lupis" seed);
  - `get_kit_includes_step_count`.
- [ ] **Step 2:** Run `cargo test -p gunpla-api`. Expected: FAIL.
- [ ] **Step 3:** Implement it.
- [ ] **Step 4:** Run `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5:** Commit `feat(api): manual/sort/ids params and fuzzy flag on kit search`.

### Task 5: Web data layer — search params, API client and progress timestamps

**Files:**
- Create: `apps/web/lib/search.ts`, `apps/web/lib/search.test.ts`
- Modify: `apps/web/lib/api.ts` (`Kit.step_count`, `KitList`, `searchKits`, `fetchKitsByIds`)
- Modify: `apps/web/lib/progress.ts` and `apps/web/lib/progress.test.ts`

**Interfaces:**
- Produces:
  - `export interface SearchState { q: string; grade: string | null; manual: boolean }`
  - `export const GRADES = ["HG","RG","MG","PG","RE/100","MGSD","MGEX","SD","EG"] as const`
  - `export function readSearchState(params: URLSearchParams): SearchState`. Defaults: q `""`, grade null, manual true. It reads `manual=0` as false, and ignores a grade not in `GRADES`.
  - `export function writeSearchState(s: SearchState): string`. It returns a query string without the leading `?`, and omits defaults: no `manual` when true, `manual=0` when false.
  - `export interface KitList { items: Kit[]; total: number; page: number; per_page: number; fuzzy: boolean }`
  - `export async function searchKits(s: SearchState, page: number, signal?: AbortSignal): Promise<KitList>`. It always sends `manual=1` when `s.manual` is true.
  - `export async function fetchKitsByIds(ids: number[]): Promise<Kit[]>`. It uses the first 50 ids, and returns `[]` without fetching for an empty list.
  - `saveProgress(kitId, seq)` also writes `gunpla:progress-at:<id>` = `Date.now()`.
  - `export function listProgress(): { kitId: number; seq: number; at: number }[]`. It scans localStorage keys `gunpla:progress:<int>`, skips invalid values using the existing `parseStoredSeq`, uses `at = 0` when there's no timestamp, sorts by `at` descending, and returns `[]` if storage throws.
- [ ] **Step 1:** vitest:
  - a round trip of `writeSearchState(readSearchState(...))`;
  - defaults omitted;
  - unknown grade ignored;
  - `listProgress` ordering;
  - corrupt values skipped (`"abc"`, `"-1"`);
  - a missing timestamp sorts last;
  - `listProgress` returns `[]` when `localStorage.key` throws (stub it);
  - existing progress tests still pass.
- [ ] **Step 2:** Run `npm test --workspace gunpla-web` (or `npx vitest run` in `apps/web`). Expected: FAIL.
- [ ] **Step 3:** Implement it.
- [ ] **Step 4:** Run the tests. Expected: PASS. Then `npx tsc --noEmit` in `apps/web`. Expected: exit 0.
- [ ] **Step 5:** Commit `feat(web): search state, search client and progress timestamps`.

### Task 6: Header that hides on scroll

**Files:**
- Create: `apps/web/app/components/SiteHeader.tsx`, `apps/web/lib/header.ts`, `apps/web/lib/header.test.ts`
- Modify: `apps/web/app/layout.tsx` (render `SiteHeader`; remove the header from `page.tsx` in Task 7)

**Interfaces:**
- Produces:
  - `export function nextHeaderVisible(prevY: number, y: number, visible: boolean): boolean`. It returns true when `y < 64`. It returns false when `y - prevY > 8` (scrolling down), and true when `prevY - y > 8` (scrolling up). Otherwise it returns `visible`.
  - `<SiteHeader />`: a client component about 56 px tall with an opaque `bg-white`, a bottom border, and the wordmark linking to `/`. On routes other than `/` it shows a search icon linking to `/`. It renders nothing on `/kits/[id]/build`, matched with `usePathname()` ending in `/build`. It uses `translate-y-0` or `-translate-y-full` with a transition, and `position: sticky; top: 0`.
- [ ] **Step 1:** vitest table for `nextHeaderVisible`, covering top-of-page, down, up and jitter under 8 px.
- [ ] **Step 2:** Run it. Expected: FAIL.
- [ ] **Step 3:** Implement it.
- [ ] **Step 4:** Run the tests. Expected: PASS. Then run `npx next build` in `apps/web` (with `node_modules` available). Expected: success.
- [ ] **Step 5:** Commit `feat(web): opaque hide-on-scroll site header`.

### Task 7: Home page — search, chips, shelf, grid and states

**Files:**
- Rewrite: `apps/web/app/page.tsx`. It becomes a thin client page that composes the components below. Remove the hero and the old header.
- Create:
  - `apps/web/app/components/SearchBox.tsx`
  - `apps/web/app/components/GradeChips.tsx`
  - `apps/web/app/components/ContinueShelf.tsx`
  - `apps/web/app/components/KitCard.tsx`
  - `apps/web/app/components/KitGrid.tsx`
  - `apps/web/app/components/EmptyState.tsx`
- Create: `apps/web/lib/shelf.ts` and `apps/web/lib/shelf.test.ts`
- Keep using `shouldApplyFetchResult` and `hasMoreItems` from `lib/kitsUi.ts`.

**Interfaces:**
- Consumes: Task 5 (`SearchState`, `readSearchState`, `writeSearchState`, `searchKits`, `fetchKitsByIds`, `listProgress`, `GRADES`) and Task 6 (the header lives in the layout).
- Produces:
  - `export function shelfEntries(progress: {kitId:number;seq:number;at:number}[], kits: Kit[]): { kit: Kit; step: number }[]`. It keeps progress order, drops progress whose kit is missing from `kits`, and sets `step = seq + 1`.
- Page behaviour:
  - State comes from `useSearchParams()`. Typing updates the URL with `router.replace` after a 200 ms debounce; Enter updates it immediately. Fetches use an `AbortController` plus the request-id guard.
  - The page wraps in `<Suspense>`, as `useSearchParams` requires.
  - `SearchBox` is full width with a clear (×) button and no separate Search button. It has `type="search"`, `enterKeyHint="search"` and `aria-label="Search kits"`.
  - `GradeChips` is a sideways-scrolling row: "All", then `GRADES`, then a "Manual ready" toggle button with `aria-pressed`. Chips are `<button aria-pressed>`.
  - `ContinueShelf` appears only when `q` is empty and `listProgress()` is non-empty. It fetches with `fetchKitsByIds`. Cards show "Step N of M" (M = `step_count`) and link to `/kits/:id/build?step=N`.
  - `KitGrid` uses `grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5`. An IntersectionObserver sentinel loads the next page, with a "Load more" button as a fallback.
  - `KitCard` shows:
    - the cover (`aspect-[4/3] object-contain bg-gray-100`, `loading="lazy"`);
    - the grade badge over the image;
    - `displayTitle(kit)` clamped to 2 lines;
    - a "Manual" or "Coming soon" marker.
    - The whole card is a link to `/kits/:id`, with `data-testid="kit-card"`.
  - **States:**
    - Loading shows 8 skeleton cards.
    - Error shows a "Couldn't load kits" message with a Retry button.
    - Empty shows `EmptyState` with the copy `No kits match "<q>"`, plus buttons "Clear filters" (when a grade is set), "Include kits without a manual" (when manual is on) and "Search all grades".
    - `fuzzy` shows a note above the grid: `Showing close matches for "<q>"`.
    - When results are empty, no catalog grid renders.
- [ ] **Step 1:** vitest `shelf.test.ts`: order kept, missing kit dropped, `step = seq + 1`.
- [ ] **Step 2:** Run it. Expected: FAIL.
- [ ] **Step 3:** Implement `shelf.ts` and the components and page.
- [ ] **Step 4:** Run `npx vitest run && npx tsc --noEmit && npx next build` in `apps/web`. Expected: all pass.
- [ ] **Step 5:** Smoke-check on the local stack: API on :8080 against the local DB, `npm run dev` for the web app. At 390×844, type "wing zero" and see a 2-column grid. Save a screenshot to `apps/web/e2e/artifacts/smoke-home.png` (gitignored).
- [ ] **Step 6:** Commit `feat(web): search-first home page with chips, shelf and empty states`.

### Task 8: Kit page

**Files:**
- Modify: `apps/web/app/kits/[id]/page.tsx` and `apps/web/app/kits/[id]/KitBuildActions.tsx`

**Interfaces:**
- Consumes: `Kit.step_count` (Task 5) and `loadProgress`.
- Produces:
  - Layout: a cover at the top (full width on a phone, `object-contain`), then `displayTitle`, the Japanese `name` (when it differs), and a facts list: grade, series, release date, and "N steps" when `step_count > 0`.
  - `KitBuildActions`:
    - On a phone the primary button sits in a fixed bottom bar (`fixed inset-x-0 bottom-0 sm:static`, with safe-area padding). It reads **Start building**, or **Continue — step N** when progress exists (N = seq + 1, linking to `?step=N`).
    - The PDF stays as a secondary text link.
    - "Manual coming soon" stays when `!has_manual`.
  - "Back to catalog" uses `router.back()` when `document.referrer` is on the same origin; otherwise it links to `/`.
- [ ] **Step 1:** vitest for a pure helper `buildCta(hasManual: boolean, seq: number | null): { label: string; href: string } | null`, in `apps/web/lib/kitPage.ts`:
  - `(true, null)` → `Start building`, `/kits/<id>/build`;
  - `(true, 4)` → `Continue — step 5`, `?step=5`;
  - `(false, _)` → null.

  The function also takes `kitId` as its first parameter: `buildCta(kitId, hasManual, seq)`.
- [ ] **Step 2:** Run it. Expected: FAIL.
- [ ] **Step 3:** Implement it.
- [ ] **Step 4:** Run `npx vitest run && npx tsc --noEmit && npx next build`. Expected: pass.
- [ ] **Step 5:** Commit `feat(web): fuller kit page with thumb-reach build button`.

### Task 9: Proof by simulation — Playwright journeys

**Files:**
- Modify: `apps/web/package.json` (devDependency `@playwright/test`, script `"e2e": "playwright test"`)
- Create: `apps/web/playwright.config.ts`. It reads `BASE_URL` (default `http://localhost:3000`). Projects are `phone` (390×844, isMobile, hasTouch) and `desktop` (1280×900). Output goes to `apps/web/e2e/artifacts/`, which is gitignored.
- Create: `apps/web/e2e/journeys.spec.ts`

**Interfaces:**
- Consumes: `data-testid="kit-card"`, `aria-label="Search kits"`, chip `aria-pressed`, and the header element `header[data-site-header]`. Add the `data-site-header` attribute in `SiteHeader` if it's missing.
- Journeys:
  - Each journey calls `page.screenshot({ path: 'e2e/artifacts/<project>-<NN>-<slug>.png' })` at each numbered beat.
  - Assertions match kit names case-insensitively by regex on card text, never by id, so the suite runs on both the local and live data.
  - Each journey runs on `phone`. Journeys 1 and 4 also run on `desktop`.

  The journeys:
  1. **Wing Zero:** fill "wing zero". Within 1 s of the last keystroke, one of the first 4 cards matches `/wing gundam zero/i`. Click it, click "Start building", and the URL matches `/build` with the "1 /" step counter visible.
  2. **MG Zaku:** "mg zaku". Every card's grade badge is `MG`, and the first card matches `/zaku/i`.
  3. **Typing variants:** "rx78" → `/rx-78/i`, "strikefreedom" → `/strike freedom/i`, "nu gundam" → `/ν gundam|nu gundam/i`, "barbatos lupis" → `/barbatos lupus/i`. Each must be in the first 4 cards.
  4. **Header:** load `/`, scroll down by 2 × the viewport height, and the header's bounding box is above y=0 (hidden). Scroll up 200 px and it's visible. Its `getComputedStyle(...).backgroundColor` alpha is 1.
  5. **Resume:**
     - open the first kit in the "wing zero" results;
     - go to `/kits/<id>/build?step=5` and wait for "5 /";
     - go to `/`;
     - the "Continue building" section has a card containing "Step 5";
     - click it, and the URL contains `step=5`.
  6. **Empty:** "zzzzqq". The text `No kits match "zzzzqq"` is visible and `kit-card` count is 0.
  7. **Fast typing:** type "wing zero" one character at a time at 30 ms per key. After 1.5 s, the URL has `q=wing+zero` (or `wing%20zero`) and the first card matches `/wing/i`.
- [ ] **Step 1:** Add the config and spec. Run `npx playwright install chromium`.
- [ ] **Step 2:** Start the local stack: the API against the local DB (after Tasks 1–3, with backfill-grades run) and `npm run build && npm start` for the web app. Run `BASE_URL=http://localhost:3000 npx playwright test`. Expected: all journeys pass. Any failure is fixed in the owning task's code, not by weakening the assertion. If the local DB lacks published manuals, journeys 1 and 5 may need `manual=0`. Note that in the report rather than editing assertions; the owner runs the live pass.
- [ ] **Step 3:** Commit `test(web): Playwright journeys proving the search and UX flows`.

### Task 10 (owner session only): Deploy and live proof

Not for delegates.
1. `railway up --service api`. Migration 0003 runs on start. Check `GET /api/v1/kits?q=wing%20zero` returns results and `fuzzy`.
2. Run `backfill-grades` against prod: the owner builds `DATABASE_URL` from the Railway Postgres vars into a 0600 scratch file and deletes it afterwards.
3. `railway up --service web`.
4. Run `BASE_URL=https://web-production-3871ff53.up.railway.app npx playwright test`, then send the screenshots to the owner in the Inbox thread "Gunpla: website UX overhaul".
