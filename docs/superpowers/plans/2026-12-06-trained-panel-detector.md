# Trained Panel Detector Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Train a YOLO panel detector that reaches ≥ 0.90 recall and ≥ 0.80 precision (IoU ≥ 0.5) on held-out manuals.

**Architecture:** The CV detector proposes boxes. Agents correct them into training labels. A held-out set is labeled separately from scratch. YOLO11n is trained on the corrected labels. `detect_steps.py` swaps in the model's boxes when the weights file exists and keeps its CV/OCR step numbering and its output contract.

**Tech Stack:** Python 3 scripts run with `uv run` (PEP 723 inline deps), OpenCV, Tesseract, ultralytics (YOLO11n, MPS), pytest. Rust scraper `pages` command for downloads. Local Postgres `gunpla_catalog`.

**Spec:** `docs/superpowers/specs/2026-12-06-trained-panel-detector-design.md`

## Global Constraints

- Bandai politeness: ≤ 1 req/s, UA `gunpla-platform-crawler/0.1 (personal project)`. Use the existing scraper `pages` command and nothing else.
- Label file format is unchanged: a JSON list of `{"page_no", "step_no", "x", "y", "w", "h"}`, with coordinates normalized 0–1 and top-left origin.
- Held-out kits are never used for training: 1059, 2678 and 977, plus the 4 new ones in `tools/steps/kits/heldout.txt`.
- Training kits are the 5 tuning kits (4921, 5019, 5545, 67, 69) plus the 30 in `tools/steps/kits/train.txt`.
- Model is `yolo11n.pt`, single class `panel`, `imgsz=1024`, `device="mps"`. Weights go to `tools/steps/models/panel-yolo11n.pt`.
- Detector output contract is unchanged: `[{step_no,x,y,w,h,confidence}]`.
- Delegates never touch the Railway DB. They only read local `gunpla_catalog`.
- `data/` stays gitignored. Only labels, kit lists, scripts and weights are committed.

## Review Focus

1. **A held-out kit leaks into training** (listed in both files, or exported by the dataset builder). Expect `build_dataset` to raise. Test in Task 4.
2. **A page with zero panels** (cover, parts list, ad). It must export as an empty label file, not be skipped, so YOLO learns negatives. Test in Task 4.
3. **A kit whose PDF fails to download or render** (404, corrupt PDF). Selection must replace it with the next candidate in the same stratum, not silently shrink to 29. Test in Task 1.
4. **YOLO boxes that overlap the image edge or each other.** Clamp coordinates to 0–1. Merge duplicate detections (IoU > 0.7) by keeping the higher confidence. Test in Task 5.
5. **The weights file is missing or ultralytics is not installed.** `detect_steps` must fall back to CV silently, with identical output to today. Test in Task 5.

---

### Task 1: Pick and fetch the 34 new manuals

**Files:**
- Create: `tools/steps/pick_kits.py`, `tools/steps/test_pick_kits.py`
- Create (output, committed): `tools/steps/kits/train.txt`, `tools/steps/kits/heldout.txt` (one kit id per line)

**Interfaces:**
- Produces: `stratum(grade: str | None, name_en: str | None, release_date: date | None) -> tuple[str, str]` and `pick(rows: list[dict], quotas: dict[tuple[str,str], int], exclude: set[int], seed: int = 7) -> list[int]`. Kit lists are consumed by Tasks 2–5.

- [ ] **Step 1: Write failing tests** in `test_pick_kits.py`:
  - `test_stratum`: `stratum("HG", None, date(2005,1,1)) == ("HG","pre-2010")`, `stratum("RG", None, date(2015,6,1)) == ("RG","2010-2017")`, `stratum("MGSD", None, date(2023,1,1)) == ("SD","2018+")` (SD and MGSD map to `SD`), `stratum(None, "ENTRY GRADE RX-78-2", date(2021,1,1)) == ("EG","2018+")` (Entry Grade kits have NULL grade in the catalog, so detect them by name), `stratum(None, None, None) == ("other","unknown")`.
  - `test_pick_respects_quota_and_exclude`: with 10 HG rows and quota `{("HG","2018+"): 2}` and `exclude={rows[0].id}`, it returns 2 ids, none excluded, and the same ids for the same seed.
  - `test_pick_skips_failed`: `pick(..., exclude=...)`, called again with the failed id added to exclude, returns a replacement from the same stratum (Review Focus 3).
- [ ] **Step 2: Run** `uv run --with pytest pytest tools/steps/test_pick_kits.py -q` → FAIL (module missing).
- [ ] **Step 3: Implement** `pick_kits.py`. CLI: `uv run tools/steps/pick_kits.py --db gunpla_catalog` reads `id, grade, name_en, release_date` from `kits WHERE pdf_url IS NOT NULL`, using `psycopg` via inline deps. It writes `kits/train.txt` and `kits/heldout.txt`.
  - Train quotas total 30: HG 9 (3 per era), MG 6 (2 per era), RG 4 (2010-2017 ×2, 2018+ ×2), PG 3, EG 2, SD 2, RE/100 2, other 2.
  - Held-out quotas total 4: HG ×1, MG ×1, SD ×1, and any grade pre-2010 ×1.
  - Exclude the 8 existing labeled kits, and exclude across the two lists. Seeded random choice within each stratum. If a stratum is short, take from the same grade's other eras.
- [ ] **Step 4: Run tests** → PASS.
- [ ] **Step 5: Fetch.** For each id in both files run `cargo run -q -p gunpla-scraper -- pages --kit <id>` against local `DATABASE_URL=postgres:///gunpla_catalog`.
  - If one fails, add its id to `tools/steps/kits/failed.txt` (excluded by `pick_kits.py`), rerun `pick_kits.py`, and fetch the new ids.
  - Done when `ls data/pages/<id>/*.png` is non-empty for all 34.
- [ ] **Step 6: Commit** `feat(detector): pick and fetch training/held-out manuals`.

### Task 2: Proposals and overlays

**Files:**
- Create: `tools/steps/propose.py`, `tools/steps/overlay.py`, `tools/steps/test_propose.py`

**Interfaces:**
- Consumes: `detect_steps(image_path) -> list[dict]` from `detect_steps.py`.
- Produces:
  - `propose_kit(pages_dir: Path) -> list[dict]`: label-format rows with `page_no` from the PNG stem, sorted by page.
  - CLI `uv run tools/steps/propose.py KIT_ID...` writes `data/proposals/<id>.json`.
  - `draw(page_png: Path, boxes: list[dict], out: Path) -> None`: red 3 px rectangles, each with its 1-based index label at the top-left.
  - CLI `uv run tools/steps/overlay.py LABELS.json PAGES_DIR OUT_DIR` writes `OUT_DIR/<page_no>.png` for every page, including pages with no boxes.

- [ ] **Step 1: Failing tests:**
  - `test_propose_kit_tags_page_no`: on a tmp dir with copies of `data/pages/67/2.png` as `1.png` and `2.png`, every row has `page_no` in {1,2} and keys ⊇ {page_no,step_no,x,y,w,h}. Skip if `data/pages/67` is absent, as `test_detect.py` does.
  - `test_overlay_writes_every_page`: 2 pages and 1 box produce 2 PNGs of the same size as their sources.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** both scripts. `propose.py` runs kits in a `ProcessPoolExecutor` (CV takes minutes per page).
- [ ] **Step 4: Run tests** → PASS. Then run `propose.py` on the 30 train ids, as a background job, and `overlay.py` for each.
- [ ] **Step 5: Commit** `feat(detector): CV proposals and overlay tool`.

### Task 3: Labeling (operational, run by the head)

No new code. The labels themselves are the deliverable.

- [ ] **Step 1: Training labels.** Launch 5 Codex `gpt-6.2-sol` threads (high), each in its own worktree, each with 6 kits from `train.txt`. Brief:
  - Annotation rules: `tools/steps/README.md` paragraph 4.
  - Per page, view the page PNG and its overlay.
  - Write `tools/steps/labels/train/<id>.json` in label format: keep correct boxes, fix wrong edges, delete non-panels, add missed panels. `step_no` is the printed number if visible, else the annotation index.
  - Render your result with `overlay.py` and view it before finishing.
- [ ] **Step 2: Move the tuning labels.** `git mv tools/steps/labels/{4921,5019,5545,67,69}.json tools/steps/labels/train/`. Update the paths in `README.md` and `eval.py` callers.
- [ ] **Step 3: Held-out labels.** One separate Codex thread labels the 4 `heldout.txt` kits from scratch, with no proposals or overlays given, into `tools/steps/labels/held-out/<id>.json`.
- [ ] **Step 4: Spot check.** The head samples 10% of pages per batch (`random.seed(id)`), renders them with `overlay.py`, and views them. A page is wrong if a panel is missed, a non-panel is boxed, or an edge is off by more than ~5% of the panel. More than 1 wrong in 10 → that batch is relabeled.
- [ ] **Step 5: Verify.** `uv run tools/steps/eval.py tools/steps/labels/held-out data/pages` runs on all 7 held-out kits. Record the CV baseline numbers.
- [ ] **Step 6: Commit** `data(detector): train and held-out labels` (one commit per merged batch).

### Task 4: Dataset export and training

**Files:**
- Create: `tools/steps/train.py`, `tools/steps/test_train.py`
- Create (output, committed): `tools/steps/models/panel-yolo11n.pt`

**Interfaces:**
- Consumes: label files under `labels/train/`, kit lists from Task 1.
- Produces:
  - `to_yolo(row: dict) -> str` returns `"0 cx cy w h"` (center-based, 6 decimals).
  - `build_dataset(labels_dir: Path, pages_root: Path, out: Path, heldout: set[int], val_frac=0.15, seed=7) -> dict` writes the `images/{train,val}`, `labels/{train,val}` symlinks and label txt files plus `data.yaml`, and returns `{"train_kits": [...], "val_kits": [...]}`.
  - CLI `uv run tools/steps/train.py` exports to `data/yolo/`, trains with `epochs=100, imgsz=1024, batch=8, device="mps", patience=20`, and copies `best.pt` to `models/panel-yolo11n.pt`.

- [ ] **Step 1: Failing tests:**
  - `test_to_yolo`: `to_yolo({"x":0.1,"y":0.2,"w":0.4,"h":0.2}) == "0 0.300000 0.300000 0.400000 0.200000"`.
  - `test_heldout_leak_raises`: a label file named `1059.json` in `labels_dir` raises `ValueError` (Review Focus 1).
  - `test_empty_pages_exported`: a kit with pages 1–3 and labels only on page 2 produces three images and three label files, with pages 1 and 3 empty (Review Focus 2).
  - `test_split_is_by_kit`: no kit id appears in both splits.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** The split is kit-level and seeded, never page-level.
- [ ] **Step 4: Run tests** → PASS. Then run `uv run tools/steps/train.py` (background job) → `models/panel-yolo11n.pt` exists.
- [ ] **Step 5: Commit** `feat(detector): YOLO dataset export and training`.

### Task 5: Integrate, evaluate, re-run

**Files:**
- Create: `tools/steps/yolo_panels.py`
- Modify: `tools/steps/detect_steps.py:857` (`detect_steps`), `tools/steps/test_detect.py`, `tools/steps/README.md`

**Interfaces:**
- Produces:
  - `model_panels(image_path: Path, weights: Path, conf: float = 0.25) -> list[dict] | None`. It returns `None` if the weights are missing or ultralytics fails to import. Boxes are clamped to 0–1, duplicates are suppressed at IoU > 0.7 (keeping the higher confidence), and the result is in reading order (reuse `reading_order` from `detect_steps.py`).
  - `detect_steps` change: `find_panels(page)` becomes `model_panels(...) or find_panels(page)`.
  - When model boxes are used, copy `step_no` from any CV-numbered panel with IoU ≥ 0.5. The existing `number_panels` fills the rest.
  - The ultralytics dependency is added to the PEP 723 header. The model is loaded once per process.

- [ ] **Step 1: Failing tests:**
  - `test_missing_weights_falls_back`: `detect_steps` with `GUNPLA_PANEL_WEIGHTS=/nonexistent` returns output equal to the CV path on `data/pages/67/2.png` (Review Focus 5).
  - `test_model_boxes_valid`: with the real weights, every box on `data/pages/67/2.png` has 0 ≤ x, y and x+w, y+h ≤ 1, and no two boxes have IoU > 0.7 (Review Focus 4). Skip if the weights are absent.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** The weights path defaults to `tools/steps/models/panel-yolo11n.pt` and is overridable by the `GUNPLA_PANEL_WEIGHTS` env var.
- [ ] **Step 4: Run** `uv run --with pytest pytest tools/steps -q` → all PASS.
- [ ] **Step 5: Eval gate.** Run `uv run tools/steps/eval.py tools/steps/labels/held-out data/pages` with the model.
  - Pass means recall ≥ 0.90 and precision ≥ 0.80, both above the CV baseline from Task 3.
  - On a miss: tune `conf`; if that isn't enough, report the per-kit breakdown to the head. Don't relabel held-out to fit.
- [ ] **Step 6: README.** Add a results table (CV vs YOLO on held-out: recall, precision, s/page) and a training how-to. Add the AGPL note from the spec.
- [ ] **Step 7: Re-run steps** for the 20 local sample kits: `cargo run -q -p gunpla-scraper -- steps --kit <id>` for ids 65–84 against local `gunpla_catalog` → `select count(*) from steps` is > 0 for each.
- [ ] **Step 8: Commit** `feat(detector): use trained YOLO boxes when weights exist`.
