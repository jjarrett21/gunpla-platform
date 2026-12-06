# Real Manual Pipeline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the prototype's fake data with a real Bandai manual catalog (crawl → Postgres → API → web, deployed on Railway), plus per-step boxes on every manual page, with no API key.

**Architecture:** A Cargo workspace at the repo root holds three Rust crates: `crates/gunpla-db` (schema, migrations, queries), `apps/scraper` (CLI: `crawl`, `pages`, `steps`, `names`), and `apps/api` (axum, read-only over the DB). Step detection is a standalone Python/OpenCV/Tesseract script that the scraper shells out to, like `pdftoppm`. The Next.js page in `apps/web` reads the new API.

**Tech Stack:** Rust 1.87, axum 0.7, sqlx 0.8 (postgres, runtime queries only, no `query!` macros so builds don't need a live DB), clap 4, reqwest 0.12, `scraper` 0.18; poppler `pdftoppm`; Python 3.12 via `uv run` inline-script deps (opencv-python-headless, pytesseract, numpy) + Homebrew `tesseract`; headless `claude -p`; Next.js (existing); Railway (Postgres + `api` + `web` services).

**Spec:** `docs/superpowers/specs/2026-12-05-manual-pipeline-design.md`

## Global Constraints

- Only manual source: `https://manual.bandai-hobby.net` (`/?page=N`, `/menus/detail/{id}`, `/pdf/{id}.pdf`). No dalong.net, no retailers, no `simulate_*` code left anywhere.
- Crawl politeness: ≤ 1 request/second, User-Agent `gunpla-platform-crawler/0.1 (personal project)`, 3 retries with exponential backoff (1s, 2s, 4s), resumable.
- `DATABASE_URL` env var, default `postgres://localhost/gunpla` (local Homebrew Postgres 17 is running). Tests use `#[sqlx::test(migrations = "<path to crates/gunpla-db/migrations>")]` with `DATABASE_URL=postgres://localhost/postgres` so each test gets a throwaway DB. Data dir `data/` (gitignored): `data/pdfs/{id}.pdf`, `data/pages/{id}/{page_no}.png`.
- No `ANTHROPIC_API_KEY`. Any LLM call goes through `claude -p` subprocess.
- Page-image HTTP route exists only when `GUNPLA_DEV_FILES=1`.
- Deploy target is Railway (Task 12). nginx.conf and docker-compose files are not used there; leave them alone. The scraper runs locally against Railway's public `DATABASE_URL` (it needs `claude -p`, tesseract and poppler).
- Commit style: `feat(pipeline): …`, `test(pipeline): …`, `fix(pipeline): …`; end commit messages with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (or the implementer's own model attribution).

## Review Focus

1. **Index past the last page returns page 1 again**: the crawler must stop, not loop forever. Pinned in Task 3 (`stops_when_page_repeats`).
2. **Release dates without a day** ("2026年9月発売") or missing entirely: store `"2026-09"` or NULL, never crash. Pinned in Task 2 (`normalize_release_*`).
3. **A detail page with no manual link, or a PDF that 404s**: kit stored with `pdf_url = NULL`; `pages`/`steps` skip it. Pinned in Task 2 (`detail_without_pdf`) and Task 4 (`skips_kit_without_pdf`).
4. **Search terms in English, Japanese, or product code** ("zaku", "ザク", "2815193") must all hit. Pinned in Task 1 (`list_kits_matches_name_en_name_and_code`).
5. **Re-running any subcommand** must not duplicate rows (pages/steps replaced per kit; kits upserted). Pinned in Task 1 (`replace_steps_is_idempotent`).

---

## Execution waves (for the orchestrator)

- **Wave A (parallel):** Task 1, Task 2, Task 5, Task 10
- **Wave B (parallel, after Task 1 merges):** Task 3 (needs 1+2), Task 4, Task 8, then Task 9 (needs 8)
- **Wave C (parallel):** Task 6 (needs 4+5), Task 7 (needs 1+3)
- **Wave D (head):** Task 11 live verification, then Task 12 Railway deploy

---

### Task 1: Workspace + `gunpla-db` crate

**Files:**
- Create: `Cargo.toml` (workspace: members `crates/gunpla-db`, `apps/api`, `apps/scraper`; resolver 2)
- Create: `crates/gunpla-db/Cargo.toml`, `crates/gunpla-db/src/lib.rs`, `crates/gunpla-db/migrations/0001_init.sql`
- Modify: `apps/api/Cargo.toml`, `apps/scraper/Cargo.toml` (depend on `gunpla-db = { path = "../../crates/gunpla-db" }`; bump sqlx to 0.8)
- Delete: `apps/api/Cargo.lock`, `apps/scraper/Cargo.lock` (one root lock)
- Test: `crates/gunpla-db/tests/db.rs`

**Interfaces — Produces:**

```rust
pub struct Kit { pub id: i64, pub name: String, pub name_en: Option<String>, pub product_code: String,
  pub brand: String, pub series: String, pub grade: Option<String>, pub is_gunpla: bool,
  pub release_date: Option<String>, pub image_url: String, pub pdf_url: Option<String>,
  pub page_count: Option<i64>, pub crawled_at: chrono::DateTime<chrono::Utc> }           // derive Serialize, sqlx::FromRow, Clone, Debug
pub struct Page { pub kit_id: i64, pub page_no: i64, pub width_px: i64, pub height_px: i64, pub image_path: String }
pub struct Step { pub kit_id: i64, pub step_no: i64, pub page_no: i64, pub x: f64, pub y: f64,
  pub w: f64, pub h: f64, pub confidence: f64, pub model: String }   // x,y,w,h normalized 0..1
pub struct KitQuery { pub q: Option<String>, pub grade: Option<String>, pub gunpla_only: bool,
  pub page: i64 /*1-based*/, pub per_page: i64 }

pub async fn connect(url: &str) -> anyhow::Result<PgPool>;               // runs migrations (sqlx::migrate!)
pub async fn upsert_kit(pool: &PgPool, kit: &Kit) -> anyhow::Result<()>;   // keeps existing name_en if new one is None
pub async fn kit_exists(pool: &PgPool, id: i64) -> anyhow::Result<bool>;
pub async fn get_kit(pool: &PgPool, id: i64) -> anyhow::Result<Option<Kit>>;
pub async fn list_kits(pool: &PgPool, q: &KitQuery) -> anyhow::Result<(Vec<Kit>, i64 /*total*/)>; // ORDER BY release_date DESC NULLS LAST, id DESC
pub async fn kits_needing_pages(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<Kit>>; // pdf_url NOT NULL AND page_count IS NULL AND is_gunpla
pub async fn kits_missing_name_en(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<(i64, String)>>;
pub async fn set_name_en(pool: &PgPool, id: i64, name_en: &str) -> anyhow::Result<()>;
pub async fn replace_pages(pool: &PgPool, kit_id: i64, pages: &[Page]) -> anyhow::Result<()>; // also sets kits.page_count; one transaction
pub async fn pages_for_kit(pool: &PgPool, kit_id: i64) -> anyhow::Result<Vec<Page>>;
pub async fn replace_steps(pool: &PgPool, kit_id: i64, steps: &[Step]) -> anyhow::Result<()>; // delete+insert in one transaction
pub async fn list_steps(pool: &PgPool, kit_id: i64) -> anyhow::Result<Vec<Step>>; // ORDER BY page_no, step_no
```

Schema (BIGINT ids, DOUBLE PRECISION coords, TIMESTAMPTZ crawled_at, TEXT release_date): `kits(id BIGINT PRIMARY KEY, …)`, `pages PRIMARY KEY(kit_id,page_no)`, `steps PRIMARY KEY(kit_id,page_no,step_no)`, FKs to kits with ON DELETE CASCADE, index on `kits(is_gunpla, release_date)`. Search is `ILIKE '%' || $1 || '%'` over `name`, `name_en`, `product_code`.

- [ ] **Step 1: Write failing tests** in `crates/gunpla-db/tests/db.rs`, each a `#[sqlx::test]` taking a `PgPool`:
  - `upsert_kit_inserts_then_updates`: upsert id 5545, upsert again with a new `name` → `get_kit` returns the new name, `list_kits` total == 1.
  - `upsert_keeps_existing_name_en`: set_name_en(5545,"MG Blaze Zaku Phantom"), upsert with `name_en: None` → still `Some("MG Blaze Zaku Phantom")`.
  - `list_kits_matches_name_en_name_and_code`: kit {name:"MG 1/100 ブレイズザクファントム", name_en:Some("MG Blaze Zaku Phantom"), product_code:"2815193"}; queries `"zaku"`, `"ザク"`, `"2815193"` each return 1; `"barbatos"` returns 0.
  - `list_kits_gunpla_only_and_paging`: 30 kits (25 gunpla) → gunpla_only total 25; page 2 per_page 24 returns 1.
  - `replace_steps_is_idempotent`: replace_steps twice with the same 3 steps → list_steps len 3.
  - `replace_pages_sets_page_count`: 2 pages → `get_kit().page_count == Some(2)`; `kits_needing_pages` no longer returns it.
- [ ] **Step 2: Run** `cargo test -p gunpla-db` → FAIL (unresolved items).
- [ ] **Step 3: Implement** the schema and functions above.
- [ ] **Step 4: Run** `cargo test -p gunpla-db` → all PASS; `cargo build --workspace` succeeds (api/scraper may still have their old code; they must compile).
- [ ] **Step 5: Commit** `feat(pipeline): cargo workspace and gunpla-db crate`

---

### Task 2: HTML parsers (pure functions)

**Files:**
- Create: `apps/scraper/src/parse.rs` (+ `mod parse;` and `pub` lib target: add `apps/scraper/src/lib.rs` exporting `parse`)
- Test: `apps/scraper/tests/parse.rs` using fixtures already committed in `apps/scraper/tests/fixtures/` (`index_page1.html`, `detail_5019_keroro.html`, `detail_5545_mg_zaku.html`)

**Interfaces — Produces:**

```rust
pub struct IndexItem { pub id: i64, pub name: String, pub name_en: Option<String>, pub image_url: String }
pub fn parse_index(html: &str) -> Vec<IndexItem>;     // .bl_result_item > a[href=/menus/detail/{id}]; name = .bl_result_name text minus the .bl_result_name_en span, trimmed; name_en = span text, None if empty
pub struct Detail { pub id: i64, pub name: String, pub product_code: String, pub release_date: Option<String>,
  pub brand: String, pub series: String, pub image_url: String, pub pdf_url: Option<String> }
pub fn parse_detail(id: i64, html: &str) -> anyhow::Result<Detail>;
  // name: h2.el_title span; dl.bl_detail_box_item pairs: dt text starts with 品番 / 発売日 / ブランド / 作品 → dd.bl_detail_box_txt
  // image: .bl_detail_img img[src]; pdf: data-src containing "file=/pdf/{n}.pdf" → "https://manual.bandai-hobby.net/pdf/{n}.pdf"
pub fn normalize_release(s: &str) -> Option<String>;  // "2026年10月31日発売"→"2026-10-31", "2026年9月発売"→"2026-09", else None
pub fn parse_grade(brand: &str, name: &str) -> Option<String>; // first of ["PG","MGEX","MGSD","MG","RG","HG","EG","SD","FM","RE/100","HiRM"] equal to brand, else that is a whole-word prefix of name
pub fn is_gunpla(series: &str) -> bool;                // series contains "ガンダム" or "Gundam" (case-insensitive)
```

- [ ] **Step 1: Write failing tests:**
  - `index_has_20_items`: `parse_index(index_page1)` len 20; first item id 5751, name `"30MM 1/144 エグザビースト（イクスワイルド）"`, name_en `Some("30MM 1/144 Extended Armament Beast (EXWILD)")`, image_url `"https://bandai-hobby.net/images/2845060.jpg"`.
  - `detail_mg_zaku`: id 5545 → name starts with `"MG 1/100 ブレイズザクファントム"`, product_code `"2815193"`, release_date `Some("2026-09")`, brand `"MG"`, series `"機動戦士ガンダムSEED DESTINY"`, pdf_url `Some("https://manual.bandai-hobby.net/pdf/5545.pdf")`; `is_gunpla(series)` true; `parse_grade("MG", name) == Some("MG")`.
  - `detail_keroro_not_gunpla`: id 5019 → release `Some("2026-10-31")`, brand `"HG"`, series `"その他"`, `is_gunpla` false.
  - `detail_without_pdf`: the 5545 fixture with the `file=/pdf/5545.pdf` substring removed → `pdf_url == None`, no error.
  - `normalize_release_cases`: the two formats above, `""`→None, `"未定"`→None.
- [ ] **Step 2: Run** `cargo test -p gunpla-scraper --test parse` → FAIL.
- [ ] **Step 3: Implement** with the `scraper` crate per the selector notes above.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(pipeline): bandai index and detail parsers`

---

### Task 3: `crawl` subcommand

**Files:**
- Rewrite: `apps/scraper/src/main.rs` (clap CLI: `crawl`, `pages`, `steps`, `names`; delete all simulate code and the old `GunplaModel`)
- Create: `apps/scraper/src/crawl.rs`, `apps/scraper/src/http.rs`
- Test: `apps/scraper/tests/crawl.rs`

**Interfaces:**
- Consumes: Task 1 (`connect`, `upsert_kit`, `kit_exists`, `Kit`), Task 2 (all).
- Produces: `gunpla-scraper crawl [--limit N] [--refresh] [--start-page N]`. `http::Fetcher { pub fn new(min_interval: Duration) -> Self; pub async fn get_text(&self, url: &str) -> anyhow::Result<String>; pub async fn get_bytes(&self, url: &str) -> anyhow::Result<Option<Vec<u8>>> /* None on 404 */ }` (enforces ≤1 req/s, UA, retries per Global Constraints).
- Testability seam: `crawl::run<F: PageSource>(src: &F, pool, opts)` where `trait PageSource { async fn index(&self, page: u32) -> Result<String>; async fn detail(&self, id: i64) -> Result<String>; }`; `Fetcher` implements it for production.

Behavior: for page = start..: parse index; if every id on this page was already seen this run → stop; for each item not `kit_exists` (or `--refresh`): fetch detail, build `Kit` (name_en from index item, grade via `parse_grade`, is_gunpla via series), upsert. Stop at `--limit` new kits. Log one line per kit.

- [ ] **Step 1: Write failing tests** with a fake `PageSource` that serves `index_page1.html` for every page number and the 5545 fixture for every detail:
  - `stops_when_page_repeats`: run with no limit completes (wrap in a 5s tokio timeout) and fetched index pages == 2.
  - `limit_respected`: `--limit 3` → 3 kits in DB.
  - `resume_skips_existing`: run limit 3 twice → detail fetch count on second run == 0 for those ids.
- [ ] **Step 2: Run** `cargo test -p gunpla-scraper --test crawl` → FAIL.
- [ ] **Step 3: Implement** `crawl.rs`, `http.rs`, CLI wiring.
- [ ] **Step 4: Run** tests → PASS; then live: `cargo run -p gunpla-scraper -- crawl --limit 5` → 5 kits printed, `psql gunpla -c 'select id,name,brand,series from kits'` shows real rows.
- [ ] **Step 5: Commit** `feat(pipeline): polite resumable bandai crawler`

---

### Task 4: `pages` subcommand

**Files:**
- Create: `apps/scraper/src/pages.rs`
- Test: `apps/scraper/tests/pages.rs`

**Interfaces:**
- Consumes: `Fetcher::get_bytes`, `kits_needing_pages`, `replace_pages`.
- Produces: `gunpla-scraper pages (--kit ID | --limit N)`; `pub fn render_pdf(pdf: &Path, out_dir: &Path) -> anyhow::Result<Vec<(i64 /*page_no 1-based*/, u32, u32, PathBuf)>>` running `pdftoppm -r 150 -png {pdf} {out_dir}/p` and renaming outputs to `{page_no}.png` (pdftoppm zero-pads names depending on page count; normalize). Dimensions via the `image` crate (`image::image_dimensions`).

Behavior: download to `data/pdfs/{id}.pdf` (skip download if file exists); 404 → `upsert` the kit with `pdf_url = None` and continue; render to `data/pages/{id}/`; `replace_pages`. Missing `pdftoppm` → error message "install poppler: brew install poppler".

- [ ] **Step 1: Write failing tests:**
  - `render_pdf_two_pages`: on the committed fixture `apps/scraper/tests/fixtures/two_pages.pdf` (11 KB, 2 pages) → returns 2 entries, files `1.png`, `2.png` exist, widths > 0.
  - `skips_kit_without_pdf`: kit with `pdf_url: None` is never returned by `kits_needing_pages` (covered by query) and `pages --kit` on it prints "no manual" and exits 0.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS; live `cargo run -p gunpla-scraper -- pages --kit 5545` → pages in `data/pages/5545/`.
- [ ] **Step 5: Commit** `feat(pipeline): download manuals and render pages`

---

### Task 5: Step detector (Python, standalone)

**Files:**
- Create: `tools/steps/detect_steps.py` (uv inline script metadata: `requires-python = ">=3.12"`, deps `opencv-python-headless`, `pytesseract`, `numpy`)
- Create: `tools/steps/eval.py`, `tools/steps/labels/5019.json`, `tools/steps/labels/5545.json`, `tools/steps/labels/<third>.json`, `tools/steps/README.md` (3 lines: brew install tesseract; how to run; how to eval)
- Test: `tools/steps/test_detect.py` (pytest via `uv run --with pytest`)

**Interfaces — Produces:** `uv run tools/steps/detect_steps.py PAGE.png` → stdout JSON `[{"step_no": int, "x": f, "y": f, "w": f, "h": f, "confidence": f}]`, coordinates normalized to the image, sorted by step_no; exit 0 with `[]` if none. Rust consumes exactly this.

Approach: binarize → find filled, near-square black blobs (step-number boxes; on the sample they're ~2–3% of page height) → OCR each box's interior (invert, `--psm 7 -c tessedit_char_whitelist=0123456789`) → drop non-digits. Region per step: split the page into panels by long thin separator lines (morphological open with long horizontal/vertical kernels); within a panel, a step's region runs from its number box to just before the next step number in reading order (top-to-bottom, then left-to-right), clipped to the panel. Use your judgment if the sample shows a better rule; the eval decides.

Labels: for each of the 3 manuals, render pages (Task 4's `pdftoppm -r 150`, or run it by hand), then record every step: `{"page_no", "step_no", "x","y","w","h"}` by viewing the images. Third manual: any HG Gundam kit (`?freeword=HG ガンダム`). Record which id you chose in the README.

`eval.py LABELS_DIR PAGES_ROOT` prints per-manual and overall: number recall (detected step_no present on the right page with box center inside the labeled box) and region IoU mean. Pass bar: overall recall ≥ 0.90.

- [ ] **Step 0:** `brew install tesseract`; render the label manuals yourself: `curl -A 'gunpla-platform-crawler/0.1 (personal project)' -o data/pdfs/5019.pdf https://manual.bandai-hobby.net/pdf/5019.pdf && pdftoppm -r 150 -png data/pdfs/5019.pdf data/pages/5019/p` (same for 5545 and your third), renaming to `{page_no}.png`.
- [ ] **Step 1: Write failing test** `test_detect.py::test_sample_page_finds_steps`: on `data/pages/5019/2.png` (skip if missing) the result has ≥ 20 steps with distinct step_no and all coords in [0,1]. Plus `test_empty_image_returns_empty_list`: a blank white 800×300 PNG → `[]`.
- [ ] **Step 2: Run** `uv run --with pytest pytest tools/steps -q` → FAIL.
- [ ] **Step 3: Implement** `detect_steps.py`, make labels, `eval.py`.
- [ ] **Step 4: Run** tests → PASS; run eval and **paste the printed numbers into the commit body**. If recall < 0.90, still commit and say so; the head decides on the `claude -p` fallback.
- [ ] **Step 5: Commit** `feat(pipeline): cv step-number detector with eval`

---

### Task 6: `steps` subcommand

**Files:**
- Create: `apps/scraper/src/steps.rs`
- Test: `apps/scraper/tests/steps.rs`

**Interfaces:**
- Consumes: `pages_for_kit`, `replace_steps`, Task 5's CLI contract.
- Produces: `gunpla-scraper steps (--kit ID | --limit N) [--detector cv|claude]` (default `cv`). `pub fn parse_detector_output(json: &str, kit_id: i64, page_no: i64, model: &str) -> anyhow::Result<Vec<Step>>` (rejects coords outside [0,1] and duplicate step_no per page by keeping the higher confidence).
- `claude` detector: run `claude -p --output-format json "<prompt>" ` with the page image path in the prompt, asking for exactly the Task 5 JSON shape; extract the JSON array from the result text; `model = "claude-cli"`.

- [ ] **Step 1: Write failing tests** for `parse_detector_output`: valid 2-item JSON → 2 Steps with `model` set; `x: 1.4` → Err; duplicate step_no 3 with conf 0.4 and 0.9 → one Step with 0.9; `[]` → empty Vec.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** (shell out with `std::process::Command`, `uv run tools/steps/detect_steps.py`, path relative to repo root found via `CARGO_MANIFEST_DIR/../../`). **Step 4: Run** → PASS; live `steps --kit 5545` → `list_steps` count > 0.
- [ ] **Step 5: Commit** `feat(pipeline): store detected steps`

---

### Task 7: `names` subcommand

**Files:** Create `apps/scraper/src/names.rs`; Test `apps/scraper/tests/names.rs`

**Interfaces:**
- Consumes: `kits_missing_name_en`, `set_name_en`.
- Produces: `gunpla-scraper names [--batch 100] [--limit N]`; `pub fn build_prompt(items: &[(i64, String)]) -> String`; `pub fn parse_names(json: &str) -> anyhow::Result<Vec<(i64, String)>>`. Prompt asks `claude -p` to return only a JSON array `[{"id":…, "name_en":"…"}]` giving the official English kit name (grade + scale kept, e.g. "MG 1/100 Blaze Zaku Phantom (Heine Westenfluss Custom)").

- [ ] **Step 1: Failing tests:** `parse_names` on fenced ```json output still parses; ids not in the batch are dropped; empty name_en dropped.
- [ ] **Step 2–4:** FAIL → implement → PASS; live `names --limit 10` fills 10 rows (only kits whose index had no English name).
- [ ] **Step 5: Commit** `feat(pipeline): english names via claude cli`

---

### Task 8: API over the DB

**Files:** Rewrite `apps/api/src/main.rs` (split handlers into `apps/api/src/routes.rs`); Test `apps/api/tests/api.rs`

**Interfaces:**
- Consumes: Task 1 (`connect`, `list_kits`, `get_kit`, `list_steps`, `pages_for_kit`).
- Produces (JSON, snake_case = `Kit`/`Step` serde):
  - `GET /health` → unchanged shape.
  - `GET /api/v1/kits?q=&grade=&page=1` → `{"items": Kit[], "total": i64, "page": i64, "per_page": 24}`, gunpla_only = true.
  - `GET /api/v1/kits/{id}` → `Kit` or 404 `{"error":"not found"}`.
  - `GET /api/v1/kits/{id}/steps` → `Step[]` (empty if none).
  - `GET /files/pages/{kit}/{page}.png` → file from `data/pages/`, only when `GUNPLA_DEV_FILES=1`, else 404. Reject non-numeric path parts.
  - Remove `/api/v1/gunpla*` and the hardcoded sample data. Keep the existing CORS logic.
- Expose `pub fn app(pool: PgPool) -> Router` from `apps/api/src/lib.rs` for tests.

- [ ] **Step 1: Failing tests** using `tower::ServiceExt::oneshot` on a `#[sqlx::test]` DB seeded with 2 gunpla kits + 1 non-gunpla: list total == 2; `?q=zaku` total 1; `/kits/999` → 404; `/kits/{id}/steps` → `[]`; `/files/pages/1/1.png` without env → 404; `/files/pages/..%2F/1.png` → 404/400.
- [ ] **Step 2–4:** FAIL → implement → PASS; live: `cargo run -p gunpla-api` then `curl localhost:8080/api/v1/kits?q=zaku` shows real crawled kits.
- [ ] **Step 5: Commit** `feat(pipeline): kits api over postgres`

---

### Task 9: Web reads the real API

**Files:** Modify `apps/web/app/page.tsx`

**Interfaces:** Consumes Task 8's JSON exactly.

- Replace the local `GunplaModel` interface with `Kit` matching Task 8; fetch `${API}/api/v1/kits` and `?q=`; card shows `image_url`, `name_en ?? name` (with `name` as subtitle when both exist), grade badge, `release_date`; "Manual" button links to `pdf_url` (new tab) and is hidden when null. Remove references to the old fields (`grade` from API is now real, `manual_pdf_url`, `price`, `manufacturer`). Keep the existing styling and skeletons.
- [ ] **Step 1:** `cd apps/web && npx tsc --noEmit` passes after the change.
- [ ] **Step 2:** With API running on crawled data, `npm run dev:web`, load `/`, search "zaku": real cards render, Manual opens Bandai's PDF. Screenshot to `docs/superpowers/screens/web-real-data.png`.
- [ ] **Step 3: Commit** `feat(pipeline): web reads real kits api`

---

### Task 10: 3D feasibility spike (throwaway, Codex)

**Files:** Create only `spikes/3d/` (gitignored except `spikes/3d/REPORT.md` and screenshots). Nothing else in the repo changes.

- Kit 5545 (MG Blaze Zaku Phantom): manual at `https://manual.bandai-hobby.net/pdf/5545.pdf`, box art `https://bandai-hobby.net/images/2815193.jpg`.
- Timebox: 2 hours. Try (a) an open image-to-3D model (e.g. TRELLIS / Hunyuan3D / similar runnable locally or via a free tier) on the box art and on a finished-kit render cropped from the manual; (b) any approach that turns one step's part renders into geometry that could be animated per step.
- `REPORT.md`: what was tried, screenshots of results, honest accuracy verdict (could a builder use it to see *this step*?), cost/time per kit, recommendation (pursue / hero-view only / drop).
- [ ] Commit only REPORT.md + images: `docs(spike): 3d feasibility report`

---

### Task 11: Live verification (head)

- [ ] `crawl --limit 40` → ≥ 35 kits with name, product_code, brand, series populated; report how many `is_gunpla`.
- [ ] `pages --limit 20` and `steps --limit 20` on gunpla kits; run `eval.py`; report recall vs the 0.90 bar.
- [ ] API + web smoke in browser (gstack `/browse`), screenshot.
- [ ] `cargo test --workspace`, `uv run --with pytest pytest tools/steps -q`, `npx tsc --noEmit` all green.
- [ ] Update spec status; summary to the user.

---

### Task 12: Deploy to Railway

**Files:** Rewrite `apps/api/Dockerfile` (build context = repo root so the workspace and `crates/` are visible: `rust:1.87-slim` builder, `cargo build --release -p gunpla-api`, `debian:bookworm-slim` runtime with ca-certificates); `apps/web` deploys with Railway's Node builder (Railpack), no Dockerfile change needed unless the build fails. Create `railway.json` per service only if needed for the Dockerfile path.

- [ ] New Railway project `gunpla-platform`: Postgres plugin, service `api` (Dockerfile `apps/api/Dockerfile`, root `/`, env `DATABASE_URL=${{Postgres.DATABASE_URL}}`, `NODE_ENV=production`, `FRONTEND_URL=<web domain>`), service `web` (root `apps/web`, env `NEXT_PUBLIC_API_URL=<api domain>`). Generate domains for both. `GUNPLA_DEV_FILES` unset in prod.
- [ ] Locally: `DATABASE_URL=<Railway public Postgres URL> cargo run -p gunpla-scraper -- crawl` (full Gunpla catalog), then `names`. Steps/pages stay local until the copyright decision.
- [ ] Verify: `curl https://<api>/health`, `curl 'https://<api>/api/v1/kits?q=zaku'` returns real kits; load the web domain with gstack `/browse`, search, open a manual. Screenshot.
- [ ] Commit `feat(deploy): railway api + web + postgres`
