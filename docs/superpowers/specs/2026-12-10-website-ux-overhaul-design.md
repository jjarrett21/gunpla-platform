# Website UX overhaul — design

Date: 2026-12-10 · Status: draft for approval

## Intent

The owner's words: "the fuzzy search isn't very good, the sticky header sucks — I want you to simulate usage and verify a better more complete ux."

The site exists so a Gunpla builder can find their kit and get into its step-by-step manual fast, on a phone at the workbench, and pick up where they left off. Today the first part fails: search only matches the exact words in the exact order, the header overlaps content, and a phone shows about 1½ kits per screen. Success means a builder who types the way people actually type ("wing zero", "mg zaku", "rx78", "nu gundam") lands on the right kit on the first try, and the change is proven by scripted run-throughs with screenshots, not asserted.

## What we found (live site, phone viewport, 2026-12-10)

| Query | Results today | Expected |
|---|---|---|
| wing zero | 0 | Wing Gundam Zero kits (names are "WING GUNDAM ZERO …") |
| mg zaku | 0 | MG-grade Zaku kits |
| hg aerial | 0 | HG Gundam Aerial |
| rx78 | 0 | RX-78 kits (59 match "rx-78") |
| strikefreedom | 0 | Strike Freedom kits |
| nu gundam | 2 | ν Gundam kits ("ν" alone finds 40) |
| barbatos lupis (typo) | 0 | Barbatos Lupus kits |

UI findings:
- The header is `sticky` and translucent ("glass"), so kit text shows through it while scrolling.
- The Search button is clipped at the right edge on a 390px phone, and search only runs on submit.
- A search with no results still renders the whole catalog underneath.
- The phone grid is one tall card per row.
- There is no grade filter in the UI (the API supports `grade`), and no way to hide kits without a manual. 1,999 of 2,759 kits have one today.
- Limited editions ("THE GUNDAM BASE LIMITED …") rank alongside or above standard kits.
- Resume progress is saved per kit in localStorage (`gunpla:progress:<id>`), but nothing surfaces it outside the kit page.
- The home hero ("Find Your Perfect Gundam Kit") is generic and pushes the catalog below the fold.

## Goals

1. **Search finds kits the way builders type.** Words may appear in any order. Punctuation and spacing are ignored. Grade words act as filters. "nu" matches ν. Small typos still find the kit. Every row in the table above passes.
2. **Results appear as you type,** with no full-page reload. The URL reflects the query and filters, so results can be shared and the back button works.
3. **Header never covers content.** It is solid, slim, hides on scroll down and returns on scroll up.
4. **Browsing works on a phone:** two kits per row, cover art on each card, grade chips, and a "Manual ready" toggle that is on by default.
5. **Continue building:** kits with saved progress appear first on the home page and resume at the saved step.
6. **Fuller kit page:**
   - cover;
   - grade, series and release date;
   - step count;
   - the main button (Start or Continue building) easy to reach on a phone.
7. **Clear empty and error states.** Never show the full catalog under a failed search.
8. **Proof by simulation:** scripted browser run-throughs of the journeys below, at phone and desktop sizes, with screenshots, run against the local stack before deploy and against the live site after.

## Non-goals

- Accounts, or syncing progress across devices.
- English translation of manual text. It's a separate, already-queued project.
- Changing the step viewer, which is already approved.
- A browser-side search index or an external search service. The owner chose server-side search.
- Facet counts, saved searches, and sorting UI beyond relevance (when there's a query) and newest (when there isn't).

## Anti-goals (failure even if it "works")

- Search that feels slow. Target: API p95 under 150 ms at the current catalog size, and a 200 ms input debounce.
- Breaking existing URLs: `/kits/:id` and `/kits/:id/build`.
- Losing or resetting saved build progress.
- Results that flicker or show stale answers when typing fast. A late response must never replace a newer one.
- A redesign that looks good on desktop but is cramped on a 390px phone.

## Constraints

- **Stack:** Next.js 15 App Router with Tailwind v4 (`apps/web`), and the axum + sqlx API (`apps/api`, `crates/gunpla-db`). Migrations run on API start.
- **Database:** Railway Postgres 18; local Postgres 17. `pg_trgm` and `unaccent` are available on both (checked).
- **Deploy:** `railway up --service api|web`. Only the owner session touches prod. Delegates use the local `gunpla_catalog` DB.
- **Colours:** the `primary` palette is the Tailwind blue alias defined in `globals.css` (PR #5). Any new colour name needs a theme entry.

## Approaches considered

| Approach | Trade-off | Decision |
|---|---|---|
| Browser-side index (load the catalog once, fuzzy-match in JS) | Instant results; filters cost nothing extra; about 150 KB on first load | Not chosen |
| **Server-side search in Postgres** (normalised text, all-words match, trigram fallback for typos, ranking) | No extra download; the future phone app gets the same search; a round-trip per keystroke (debounced) | **Chosen by owner** |
| Dedicated search service on Railway | Best typo handling and ranking; another service to run and pay for, oversized for 2,800 kits | Not chosen |

## Design

### Search (API + DB)

**Normalisation.** One SQL function, `gunpla_norm(text)`, declared `IMMUTABLE` so it can be indexed, applied identically to kit text and to queries. Steps:
1. `normalize(…, NFKC)`, so Ⅱ→II and full-width characters become ASCII.
2. Lower-case.
3. `unaccent`.
4. ν/Ν → "nu".
5. Any run of non-letter, non-digit characters becomes a single space (letters include kana and kanji, so Japanese names keep working).
6. Trim.

**Stored columns** on `kits`, filled by a trigger on insert and update and backfilled in the migration:
- `search_words`: `gunpla_norm(name_en || ' ' || name || ' ' || product_code || ' ' || coalesce(grade,'') || ' ' || series)`.
- `search_compact`: `search_words` with spaces removed, so "rx78" matches "rx 78 2".
- GIN `gin_trgm_ops` indexes on both columns.

**Data facts this relies on** (prod, 2026-12-10):
- "Has a manual" always means `manual_ready_at IS NOT NULL`: 2,000 kits. `pdf_url` is set on all 2,759, so never use it as the signal.
- 693 kits are `is_gunpla = false`, and none of them have manuals. The website always queries with `gunpla_only = true`.
- `grade` is NULL on 1,036 kits, including HG kits ("HG 1/144 …", "HGUC …") and Entry Grade kits.
- `release_date` is `YYYY-MM` or `YYYY-MM-DD` (or NULL), so text sort works.

**Grade backfill** (builder's call, made for the owner). A one-off `gunpla-scraper backfill-grades` command (reusing the crawler's `parse_grade`, so the mapping lives in one place) fills NULL `grade` from the leading word of `name_en`:
- HG / HGUC / HGBF / HGCE / … → HG
- RG → RG; MG → MG; PG → PG; RE/100 → RE/100
- MGSD → MGSD; MGEX → MGEX
- SD / BB Senshi → SD
- ENTRY GRADE → EG
- FULL MECHANICS → FM

Anything else stays NULL. The crawler gets the same mapping (a shared Rust fn) for new kits.

**Query parsing** (in Rust):
1. Normalise the query the same way (call `gunpla_norm` in SQL).
2. Split it into tokens.
3. A token equal to a known grade (`hg, rg, mg, pg, eg, sd, mgsd, mgex, re100, fm, hirm`, and `re/100` after normalisation) becomes a grade filter, ANDed with any `grade` parameter. Only the first grade token counts. If the query was only a grade word, it behaves as a grade browse.

**Matching (primary).** Every remaining token must match, as `search_words LIKE '%tok%' OR search_compact LIKE '%tok%'`.

Exception: a 1-character token only matches at a word start (`search_words ~ ('\m' || tok)`), so typing "w" doesn't match every kit. Grade tokens match the `grade` column after the backfill above.

**Fallback.** If the primary match finds zero kits, run a typo-tolerant pass: `word_similarity(token, search_words) > 0.5` for every token, ordered by summed similarity. The API response says whether the fallback ran (`"fuzzy": true`), so the UI can say "Showing close matches for …".

**Ranking** (only when there's a query):
1. Has manual (manual-ready first).
2. A text score: +3 if every token appears in `name_en`; +2 if `name_en` starts with the first token after the grade/scale prefix; then trigram similarity.
3. Limited editions last: names containing "LIMITED", "GUNDAM BASE" or "ガンダムベース" get −2. They stay in the results, just lower.
4. `release_date DESC`.

Without a query, order is manual-ready first, then `release_date DESC`.

**API changes** to `GET /api/v1/kits`:
- New `manual=1` parameter: only manual-ready kits.
- New `sort=relevance|newest`. The default is relevance when `q` is present, newest otherwise.
- New `fuzzy` boolean in the response.
- New `ids=1,2,3` parameter, which returns exactly those kits (for the Continue building shelf, up to 50 ids).
- Existing params and fields are unchanged; the response stays backward-compatible.

**Tests:** DB-backed Rust tests seed kits named like the real ones and assert every row of the findings table. Unit tests cover grade-token parsing and normalisation (ν, Ⅱ, punctuation, kana).

### Web

**Header.** Solid background (no translucency), about 56 px tall: logo/wordmark on the left, plus a search icon on pages other than home. Hides on scroll down and shows on scroll up, using a transform rather than layout shift. On the build viewer it stays hidden as today.

**Home page** (replaces the hero):
1. A search field at the top, full width on a phone, with a clear (×) button and no clipped Search button. Typing updates results after a 200 ms debounce. Enter searches immediately. The URL syncs as `?q=&grade=&manual=`.
2. A row of grade chips that scrolls sideways (All, HG, RG, MG, PG, RE/100, MGSD, MGEX, SD, EG), plus the **Manual ready** toggle, on by default.
3. **Continue building:** shown only when there's no query and saved progress exists. Kits are read from localStorage keys `gunpla:progress:*` and fetched with `ids=`. Each card shows "Step N of M" and opens `/kits/:id/build?step=N`. The most recently touched kit comes first, so `saveProgress` also writes a timestamp (`gunpla:progress-at:<id>`). Kits with no timestamp sort last. The progress format stays the same, so nothing saved is lost.
4. **Results grid:** 2 columns on a phone, 3 on tablet, 4–5 on desktop.
   - Each card shows the cover (object-contain on a neutral background, fixed aspect ratio, so no jumping), a grade badge over the image, the English name in 2 lines, and a small "Manual" or "Coming soon" marker.
   - The Japanese name moves to the kit page only.
   - More results load automatically near the bottom, with a "Load more" button as a fallback.
5. **States** (with Manual ready on, the empty state also offers "Include kits without a manual"):
   - Loading shows skeleton cards.
   - Empty shows "No kits match "…"" with "Clear filters" (when filters are on) and "Search all grades".
   - A fuzzy result shows a "Showing close matches" note.
   - An error offers a retry.
   - The full catalog never appears under an empty search.

**Kit page:**
- A larger cover, the English and Japanese names, and grade/series/release facts.
- Step count: a `step_count` field on the kit, computed as a subquery count over `steps`, returned by `GET /kits/:id` and `ids=`.
- On a phone, the main button sits fixed at the bottom: **Start building**, or **Continue — step N** when progress exists.
- The manual PDF is a secondary link.
- Back returns to the home page with the previous search and filters intact (from the URL).

### Proof by simulation (part of done)

Playwright scripts in `apps/web/e2e/` run against a base URL: local first, then the live site after deploy. Each journey saves numbered screenshots. Journeys:
1. **Phone:**
   - type "wing zero";
   - a Wing Gundam Zero kit is in the first 4 results within 1 s of the last keystroke;
   - tap it, tap Start building, and land on step 1.
2. "mg zaku": only MG grade in the results, and Zaku kits first.
3. "rx78", "strikefreedom", "nu gundam" and "barbatos lupis" each find the expected kit in the first 4 results.
4. Header:
   - scroll down 2 screens and the header is hidden;
   - scroll up a bit and it's visible;
   - at no point is its background translucent (computed style check).
5. Resume:
   - open a kit, go to step 5, return home;
   - Continue building shows the kit with "Step 5";
   - tapping it opens step 5.
6. Empty search "zzzzqq": the empty state shows, and no catalog cards render.
7. Typing fast ("w", "wi", "win", "wing z", …) never ends on results for an earlier string.
8. Desktop at 1280 px: journeys 1 and 4 pass.

The owner session runs both deploys and the live-site run (no delegate touches prod). Delegates run the suite against the local stack only. The screenshots, ordered by journey, go to the owner with the result.

## Rollout

1. Migration `0003_search.sql` (extensions, function, columns, trigger, backfill, indexes). It runs automatically when the API starts. Then the owner runs `backfill-grades` against prod.
2. Deploy the API first; the response stays backward-compatible.
3. Deploy the web app.
4. Run the e2e suite against the live site and send the screenshots.

## Left to the builder

- Exact spacing, type scale and card styling, within the existing blue `primary` palette.
- Component structure and file split. `app/page.tsx` (517 lines) should be broken up.
- The exact trigram threshold (start at 0.5 and tune against the table).
- Skeleton design.

