# /// script
# requires-python = ">=3.12"
# dependencies = ["opencv-python-headless"]
# ///
"""Draw proposal boxes on rendered manual pages."""

from __future__ import annotations

import argparse
import json
from collections import defaultdict
from pathlib import Path

import cv2


def draw(page_png: Path, boxes: list[dict], out: Path) -> None:
    """Red 3 px boxes with a 1-based index label at each top-left."""
    image = cv2.imread(str(page_png))
    if image is None:
        raise ValueError(f"could not read {page_png}")
    height, width = image.shape[:2]
    for index, box in enumerate(boxes, start=1):
        x1 = int(box["x"] * width)
        y1 = int(box["y"] * height)
        x2 = int((box["x"] + box["w"]) * width)
        y2 = int((box["y"] + box["h"]) * height)
        cv2.rectangle(image, (x1, y1), (x2, y2), (0, 0, 255), 3)
        label = str(index)
        cv2.putText(
            image,
            label,
            (x1, max(y1 - 4, 12)),
            cv2.FONT_HERSHEY_SIMPLEX,
            0.5,
            (0, 0, 255),
            2,
            cv2.LINE_AA,
        )
    out.parent.mkdir(parents=True, exist_ok=True)
    if not cv2.imwrite(str(out), image):
        raise OSError(f"could not write {out}")


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("labels_json", type=Path)
    parser.add_argument("pages_dir", type=Path)
    parser.add_argument("out_dir", type=Path)
    args = parser.parse_args(argv)

    if not args.pages_dir.is_dir():
        parser.exit(1, f"pages directory not found: {args.pages_dir}\n")

    by_page: dict[int, list[dict]] = defaultdict(list)
    for row in json.loads(args.labels_json.read_text()):
        by_page[int(row["page_no"])].append(row)

    pages = sorted(args.pages_dir.glob("*.png"), key=lambda path: int(path.stem))
    for page in pages:
        page_no = int(page.stem)
        draw(page, by_page.get(page_no, []), args.out_dir / f"{page_no}.png")


if __name__ == "__main__":
    main()