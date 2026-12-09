# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow"]
# ///
"""Crop manual steps and referenced pages to WebP for publishing."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import sys
from pathlib import Path

from PIL import Image

# Inputs are our own renders of Bandai manual PDFs, some pages render past Pillow's
# 179 MP bomb guard (kit 13: 189 MP). Keep a guard, just a higher one.
Image.MAX_IMAGE_PIXELS = 600_000_000

STEP_MAX_EDGE = 1200
PAGE_MAX_EDGE = 2000
WEBP_QUALITY = 75
DEFAULT_MARGIN = 0.01


def expand_clamp_box(box: dict, margin: float) -> dict:
    """Expand a normalized box by margin and clamp to the unit square."""
    x = box["x"] - margin
    y = box["y"] - margin
    w = box["w"] + 2 * margin
    h = box["h"] + 2 * margin
    x1 = max(0.0, x)
    y1 = max(0.0, y)
    x2 = min(1.0, x + w)
    y2 = min(1.0, y + h)
    nw = x2 - x1
    nh = y2 - y1
    if nw <= 0 or nh <= 0:
        raise ValueError(f"box has zero area after clamp: {box!r}")
    return {"x": x1, "y": y1, "w": nw, "h": nh}


def _pixel_rect(pw: int, ph: int, box: dict) -> tuple[int, int, int, int]:
    left = int(round(box["x"] * pw))
    top = int(round(box["y"] * ph))
    right = int(round((box["x"] + box["w"]) * pw))
    bottom = int(round((box["y"] + box["h"]) * ph))
    if right <= left or bottom <= top:
        raise ValueError(
            "box maps to empty pixel rectangle "
            f"({left}, {top}, {right}, {bottom}) on {pw}x{ph} page: {box!r}"
        )
    return left, top, right, bottom


def _crop_rect(page: Image.Image, box: dict) -> Image.Image:
    pw, ph = page.size
    left, top, right, bottom = _pixel_rect(pw, ph, box)
    return page.crop((left, top, right, bottom))


def resize_long_edge(img: Image.Image, max_edge: int) -> Image.Image:
    """Shrink so the long edge is at most max_edge; never upscale."""
    width, height = img.size
    long_edge = max(width, height)
    if long_edge <= max_edge:
        return img
    scale = max_edge / long_edge
    new_w = max(1, int(round(width * scale)))
    new_h = max(1, int(round(height * scale)))
    return img.resize((new_w, new_h), Image.Resampling.LANCZOS)


def crop_step(
    page_img: Image.Image,
    boxes: list[dict],
    margin: float = DEFAULT_MARGIN,
    max_edge: int = STEP_MAX_EDGE,
) -> Image.Image:
    """Stack cropped parts vertically, centered on a white background."""
    parts: list[Image.Image] = []
    for box in boxes:
        expanded = expand_clamp_box(box, margin)
        parts.append(_crop_rect(page_img, expanded))
    max_w = max(part.width for part in parts)
    total_h = sum(part.height for part in parts)
    canvas = Image.new("RGB", (max_w, total_h), "white")
    y = 0
    for part in parts:
        x = (max_w - part.width) // 2
        canvas.paste(part, (x, y))
        y += part.height
    return resize_long_edge(canvas, max_edge)


def _encode_webp(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format="WEBP", quality=WEBP_QUALITY)
    return buf.getvalue()


def _write_webp(
    out_dir: Path,
    subdir: str,
    name: int,
    img: Image.Image,
) -> dict:
    data = _encode_webp(img)
    hash8 = hashlib.sha256(data).hexdigest()[:8]
    rel = f"{subdir}/{name}-{hash8}.webp"
    path = out_dir / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return {
        "file": rel,
        "width": img.width,
        "height": img.height,
        "hash8": hash8,
    }


def _load_page(path: Path) -> Image.Image:
    with Image.open(path) as opened:
        return opened.convert("RGB")


def process_manifest(out_dir: Path, manifest: dict) -> dict:
    pages_by_no = {int(p["page_no"]): p for p in manifest["pages"]}
    steps_by_page: dict[int, list[dict]] = {}
    for step in manifest["steps"]:
        page_no = int(step["page_no"])
        if page_no not in pages_by_no:
            raise ValueError(f"step references unknown page_no {page_no}")
        steps_by_page.setdefault(page_no, []).append(step)

    step_rows: list[dict] = []
    page_rows: list[dict] = []
    for page_no in sorted(steps_by_page):
        page = _load_page(Path(pages_by_no[page_no]["image_path"]))
        try:
            for step in steps_by_page[page_no]:
                seq = int(step["seq"])
                cropped = crop_step(page, step["boxes"])
                row = _write_webp(out_dir, "steps", seq, cropped)
                step_rows.append({"seq": seq, **row})
            page_out = resize_long_edge(page, PAGE_MAX_EDGE)
            row = _write_webp(out_dir, "pages", page_no, page_out)
            page_rows.append({"page_no": page_no, **row})
        finally:
            page.close()

    step_rows.sort(key=lambda row: row["seq"])
    return {"steps": step_rows, "pages": page_rows}


def main(argv: list[str] | None = None, *, stdin: str | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out_dir", type=Path, help="directory for steps/ and pages/ webp output")
    args = parser.parse_args(argv)

    raw = stdin if stdin is not None else sys.stdin.read()
    try:
        manifest = json.loads(raw)
        result = process_manifest(args.out_dir, manifest)
    except (json.JSONDecodeError, KeyError, TypeError, ValueError, OSError) as exc:
        print(str(exc), file=sys.stderr)
        raise SystemExit(1) from exc

    json.dump(result, sys.stdout)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()