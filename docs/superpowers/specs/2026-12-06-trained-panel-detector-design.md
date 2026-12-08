# Trained panel detector — design

Date: 2026-12-06 · Status: awaiting approval

## Goal
Find ≥ 90% of assembly panels in a manual (recall, IoU ≥ 0.5) with precision ≥ 80%, on manuals the model never saw. Today's CV detector scores 70.9% recall / 61% precision on the held-out set. The fullscreen viewer waits on this.

## Decisions already made (Inbox, 2026-12-06)
- Improve detection before building the viewer.
- Agents label by correcting the CV detector's proposals; the head spot-checks.

## Data
- **Training set: 30 new manuals**, picked from the local catalog (`gunpla_catalog`) and stratified by grade (HG, RG, MG, PG, EG, SD, RE/100, other) and release era (pre-2010, 2010–2017, 2018+). Excludes the 5 tuning and 3 held-out kits.
- The 5 existing tuning manuals join the training set (35 total, roughly 700–1,000 pages).
- **Held-out set: the 3 existing manuals plus 4 new ones** (one each of HG, MG, SD, and an old-layout kit). New held-out manuals are labeled **from scratch** by a different agent from the one that labels training data, with no CV proposals, so they don't inherit the CV detector's blind spots. They are never trained on.
- Pages come from the existing scraper `pages` command into `data/pages/<kit-id>/` (Bandai politeness rules unchanged).

## Labeling loop
1. Run the CV detector on every training page, then draw its boxes on the page with `tools/steps/overlay.py`, numbering each box.
2. A Codex agent (one per batch of ~6 manuals, in its own worktree) looks at each page and overlay. It writes corrected boxes into `tools/steps/labels/train/<kit-id>.json` in the same format as today's labels, following the annotation rules in `tools/steps/README.md`.
3. Spot check: the head re-renders 10% of pages, chosen at random, with the corrected labels and checks them. If more than 1 page in 10 is wrong, that batch is redone.

## Model
- Ultralytics YOLO11n (detection), one class `panel`, imgsz 1024, trained on this Mac's GPU (MPS). Kit-level 85/15 train/val split inside the training set.
- License note: Ultralytics is AGPL-3.0. That is fine for an offline internal tool whose output is JSON. If the model ever ships inside a public service, revisit this (switch to RT-DETR via HF transformers, Apache-2.0).
- Weights go to `tools/steps/models/panel-yolo11n.pt` (about 6 MB), committed to the repo.

## Integration
- `detect_steps.py` uses the YOLO weights for boxes when they exist, and falls back to CV otherwise. The OCR step-number assignment and the output contract `[{step_no,x,y,w,h,confidence}]` stay unchanged, so the Rust scraper needs no changes.
- `eval.py` is unchanged. Results go in the README: CV vs YOLO on held-out.

## Done when
- YOLO scores ≥ 0.90 recall and ≥ 0.80 precision on the 7-manual held-out set, and beats CV on both.
- Tests pass: the existing pytest, plus one test showing the model path returns valid normalized boxes.
- Steps are re-run for the 20 local sample kits.

## Out of scope
- Putting steps on Railway (still waiting on the rehosting decision).
- The viewer itself.
- Labeling more than 35 manuals. If we land under 90%, the eval breakdown by grade and era tells us where to add the next batch.
