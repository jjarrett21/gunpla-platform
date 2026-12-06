# Real Manual Pipeline — Design

Date: 2026-12-05 · Status: approved 2026-12-05

## Intent

Gunpla Platform should become a LEGO-Builder-style companion for building Gunpla kits: pick a kit, then go through its manual **one step at a time, full screen**, with progress saved. Today the repo is a prototype: the API serves 5 hardcoded kits, the scraper's three sources are `simulate_*` stubs, and the web page's types don't match the API's. This phase makes the data real. Every later feature depends on it.

## Goals (this phase)

1. **Real catalog.** Crawl Bandai's official manual archive (`manual.bandai-hobby.net`) and store every Gunpla kit with its metadata and manual PDF URL.
2. **Real API.** `apps/api` serves the catalog from SQLite in place of the hardcoded `Vec`.
3. **Steps.** For each manual, render the pages to images and use a vision model to find each numbered step's bounding box. Store them so a viewer can show "step 23 of 87" full screen.
4. **Web wired to real data.** Fix `apps/web` so search and list work against the real API, and each kit links to its manual.

## Non-goals (this phase)

- The fullscreen step viewer UI (next phase; this phase only produces its data).
- Picking a platform (iOS or web) for the builder experience.
- Accounts, progress sync, collections.
- 3D. This phase runs it only as the separate spike below.

## Anti-goals

- Scraping or rehosting third-party scans (dalong.net, retailers). Bandai's official archive is the only manual source.
- Hammering Bandai's site: the crawl must be polite and resumable.
- Fake or simulated data anywhere in the shipped code path.

## What we know about the source (recon 2026-12-05)

- Index: `https://manual.bandai-hobby.net/?page=N`, 20 kits per page, sortable (`sort=new|old|brand`), free-word search (`freeword=`), and year/month filters (`sy`, ...). **Past the last page the site returns page 1 again**, so the crawler stops when a page's IDs repeat ones already seen.
- Detail: `/menus/detail/{id}` (IDs go past 5,700). It holds the kit name (Japanese, e.g. "HG Newクルルロボ"), 品番 product code (e.g. 2825388), 発売日 release date, ブランド brand, and box image `https://bandai-hobby.net/images/{code}.jpg`.
- Manual: `/pdf/{id}.pdf` is a direct `application/pdf` with no auth (sample: 2.6 MB, 2 pages, each page a 2160×660 pt fold-out spread with roughly 6–12 numbered steps; step numbers are white digits in black boxes).
- The archive also covers non-Gunpla Bandai kits. We filter on brand.

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **Chosen** | **Keep Rust.** Real crawler in `apps/scraper`, SQLite via `sqlx` (already a dependency), API reads the same DB, step pass in the scraper binary. | Uses the stack and crates already in place; one language on the backend. |
| | Move everything into TypeScript inside Next.js | One language overall, but drops the Rust half and Node is clumsier for turning PDFs into images. |
| | Python pipeline + Rust API | Best PDF/vision tooling, but adds a third language. |

The user picked "keep Rust, make it real".

## Design

### Data model (SQLite, one file, shared by scraper and API)

- `kits`: `id` (Bandai detail id, PK), `name`, `name_en` (nullable, left for later), `product_code`, `brand`, `grade` (HG/RG/MG/PG/SD/EG/… parsed from name or brand, nullable), `release_date`, `image_url`, `pdf_url`, `page_count`, `crawled_at`.
- `pages`: `kit_id`, `page_no`, `width_px`, `height_px`, `image_path`.
- `steps`: `kit_id`, `step_no` (the number printed in the manual), `page_no`, `x`, `y`, `w`, `h` (normalized 0–1 to the page image), `confidence`, `model`.
- Migrations via `sqlx` migrations in a shared folder both crates point at.

### Scraper (`apps/scraper`), three subcommands

- `crawl`: walk the index pages, fetch each new detail page, parse it, upsert `kits`. About 1 request/second, an identifying User-Agent, retries with backoff, resumable (skips kits already stored unless `--refresh`). Filters to Gunpla brands. Before writing the filter, the builder lists the distinct brand values from a crawl.
- `pages --kit <id> | --all`: download the PDF to `data/pdfs/`, render each page to PNG with `pdftoppm` (poppler; shell out, no PDF crate), write `pages`.
- `steps --kit <id> | --limit N`: **no API key needed.** Primary detector is classical CV: find the black step-number boxes (OpenCV), read the digits (Tesseract), and derive each step's region from the panel lines and the next step's number. Store `[{step_no, x, y, w, h, confidence}]` with `model = "cv"`. Fallback, only if CV misses the 90% bar: headless Claude Code (`claude -p`, the user's subscription) given the page image, asked for the same JSON, `model = "claude-cli"`. CV can be a small Python script the Rust binary shells out to (like `pdftoppm`) if Rust OpenCV bindings prove painful; that's the builder's call.
- Delete all `simulate_*` code.

### API (`apps/api`)

- Replace the hardcoded `Vec` with SQLite reads.
- `GET /api/v1/kits?q=&grade=&page=`: list and search (name, product code).
- `GET /api/v1/kits/{id}`: kit plus manual URL and page count.
- `GET /api/v1/kits/{id}/steps`: ordered steps with page and box.
- `GET /files/pages/{kit}/{page}.png`: page images, **dev only** (see Constraints).
- Keep `/health`. Drop the old `/api/v1/gunpla*` routes; the web app is the only caller and gets updated in the same change.

### Web (`apps/web`)

- Align the `GunplaModel` type with the API response, point fetches at `/api/v1/kits`, show the box art, name, grade and release date, and link "Manual" to Bandai's official PDF URL. No viewer yet.

### 3D spike (parallel, throwaway)

The user believes the manuals can be turned into 3D. Bandai's manual art is rendered from CAD, so it's worth a real test. Timebox one kit (one sample manual) and try (a) image-to-3D models on the box art or the finished-kit render, and (b) any approach that turns a step's part renders into geometry. Output: a short write-up with screenshots: what worked, how accurate it is, and the cost per kit. Nothing from the spike merges.

## Constraints

- **Copyright.** Manuals are Bandai's. During development we cache PDFs and page images locally (`data/`, gitignored). **Before any public launch** the user decides whether to serve cropped step images (that's rehosting) or render Bandai's PDF on the client. Until then the page-image route is behind a dev flag.
- **Step detection quality.** Validate on a 20-kit sample first and report accuracy before running all kits.
- Native dependency: poppler `pdftoppm` (Homebrew locally; `poppler-utils` in the Docker image).

## Verification

- Crawler parser: unit tests on saved HTML fixtures (index page, detail page, the past-the-end repeat case).
- Live smoke: `crawl --limit 40` produces about 40 real kits with correct fields.
- Steps: hand-label the steps on 3 manuals; detection must find at least 90% of step numbers with boxes the reviewer agrees with. Report the actual number.
- API: integration test against a fixture DB; the web page shows real kits in the browser.

## Calls made after the builder check (head's calls, user can override)

- **Deployment (user, 2026-12-05):** Railway. That makes it **Postgres** (Railway plugin) instead of SQLite, so the local scraper and the hosted API share one DB. API and web run as Railway services; the scraper runs locally against the public DB URL. Wherever this doc says SQLite, read Postgres.
- **Non-Gunpla kits:** stored, not dropped, with an `is_gunpla` flag on `kits`; the API filters on it. Resume and `--refresh` stay simple.
- **English search:** a separate `names` subcommand fills `name_en` by batching about 100 Japanese names per headless `claude -p` call (no API key), returning English/romaji kit names (e.g. "HG Zaku II"). Search matches `name`, `name_en`, and `product_code`.
- **Missing or multiple manuals:** recon shows one `/pdf/{id}.pdf` per detail id. A missing PDF (404) stores `pdf_url = NULL` and the kit is skipped by `pages`/`steps`.
- **Step-detection bar:** measured per step across the 3 labeled manuals. An agent hand-labels them; the user spot-checks.
- **No Anthropic API key:** step detection is CV-first; any LLM use goes through headless `claude -p` on the user's subscription.
- **Page images:** the web app doesn't use them this phase; the dev-only route exists for the next phase's viewer.

## Left to the builder

Exact brand allowlist, grade parsing rules, the prompt and tiling for step detection, crate choices for HTML parsing (`scraper` is already present), and the SQLite file location (env `DATABASE_URL`, default `data/gunpla.db`).
