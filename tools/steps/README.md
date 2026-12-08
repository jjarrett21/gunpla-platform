Install Tesseract with `brew install tesseract`. Run `uv run tools/steps/detect_steps.py PAGE.png` for normalized assembly-panel boxes in reading order. Printed numbers are retained when recognized. A printed substep such as `6 ‹10›` uses `major * 100 + substep` (610). For rendered pages named `1.png`, `2.png`, and so on in a manual's directory, generated IDs carry forward across pages and skip any printed ID already used on the same page.

Download manuals sequentially from Bandai into `data/pdfs` with user agent `gunpla-platform-crawler/0.1 (personal project)`. Render with `pdftoppm -r 150 -png` into `data/pages/<kit-id>/` and rename each PNG to its 1-based page number without zero padding.

```sh
uv run tools/steps/eval.py tools/steps/labels/train data/pages
uv run tools/steps/eval.py tools/steps/labels/held-out data/pages
uv run --with pytest --with opencv-python-headless --with pytesseract --with numpy pytest tools/steps -q
```

The evaluator pairs labels and detections one-to-one by box IoU ≥ 0.5. Label IDs are ignored for scoring. All rendered pages count toward timing, including pages with zero labels. Timing includes CLI startup and reflects the scraper's sequential page calls.

Tuning uses the original labels for 4921, 5019, and 5545 plus visually annotated panels for 67 and 69. The original labels retain their numbered foldout bounds. The held-out labels for PG Exia (1059), RG 00 Qan[T] Full Saber (2678), and ENTRY GRADE RX-78-2 Gundam (977) were recorded from the rendered pages before the detector changed. The new label IDs are annotation indices. Boxes follow the visible action cells, including weapon and display-base attachment. Inset callouts, reference images, part lists, decal and paint guides, warnings, and ads are excluded. Faint or open dividers make some panel boundaries approximate.

## Trained YOLO detector

When `tools/steps/models/panel-yolo11s.pt` exists (or the path in `GUNPLA_PANEL_WEIGHTS`), `detect_steps.py` uses the model for panel boxes and falls back to the CV pipeline otherwise. Model `confidence` scores pass through unchanged; printed step numbers still come from badge OCR and corner text when needed.

Train or refresh weights:

```sh
uv run tools/steps/train.py
```

`train.py` exports labeled pages from `tools/steps/labels/train/` into `data/yolo/`, trains YOLO11s at `imgsz=1024` with `batch=8`, `epochs=100`, `device=mps`, and `patience=20`, and copies `best.pt` to `tools/steps/models/panel-yolo11s.pt`. Use `--export-only` to build the dataset without training. Kits listed in `tools/steps/kits/heldout.txt` are excluded from training and validation export.

Labels follow one rule: one box per printed step number (sub-steps like "3-3" are their own step, a step that wraps into another column gets one box per part with the same `step_no`, and pages without printed numbers use solid-bordered cells).

Held-out results (`eval.py`, 7 kits, 412 panels, IoU ≥ 0.5):

| Detector | Recall | Precision | s/page |
|---|---|---|---|
| CV pipeline | 0.655 | 0.616 | 1.3 |
| YOLO11s, shipped weights | 0.985 | 0.896 | 2.9 |

`eval.py` times one CLI call per page, so its s/page includes model startup each time. The scraper passes all of a kit's pages to one `detect_steps.py` call (one JSON line per page), which measured 0.86 s/page on a 26-page kit.

`detect_steps.py` lists `ultralytics` in its inline dependencies, so `uv` must be able to resolve it (cached or online) even for a CV-only run. Hosts without it fall back to CV only when the import fails inside Python.

**License:** Ultralytics is AGPL-3.0. That is fine for this offline tool whose output is JSON. If the model ever ships inside a public service, revisit and switch to RT-DETR via HF transformers (Apache-2.0).
