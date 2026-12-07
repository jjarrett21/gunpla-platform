# /// script
# requires-python = ">=3.12"
# dependencies = ["opencv-python-headless", "ultralytics"]
# ///
"""Run the trained panel detector when weights are available."""

from __future__ import annotations

import sys
from contextlib import contextmanager
from pathlib import Path
from tempfile import gettempdir

_MODEL = None
_MODEL_WEIGHTS: Path | None = None


def _prepare_yolo_config_dir() -> bool:
    import os

    if os.environ.get("YOLO_CONFIG_DIR"):
        return True
    config = Path(gettempdir()) / "gunpla-yolo-config"
    try:
        config.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        print(
            f"gunpla: could not create YOLO config directory {config}: {exc}",
            file=sys.stderr,
        )
        return False
    os.environ["YOLO_CONFIG_DIR"] = str(config)
    return True


@contextmanager
def _stdout_to_stderr():
    """Ultralytics may print to stdout on import; the scraper expects pure JSON."""
    import io
    import os

    prior = sys.stdout
    try:
        stdout_fd = sys.stdout.fileno()
    except (AttributeError, io.UnsupportedOperation, ValueError):
        sys.stdout = sys.stderr
        try:
            yield
        finally:
            sys.stdout = prior
        return

    saved_fd = os.dup(stdout_fd)
    try:
        os.dup2(sys.stderr.fileno(), stdout_fd)
        sys.stdout = sys.stderr
        yield
    finally:
        os.dup2(saved_fd, stdout_fd)
        os.close(saved_fd)
        sys.stdout = prior


def _overlap(a, b):
    w = max(0, min(a["x"] + a["w"], b["x"] + b["w"]) - max(a["x"], b["x"]))
    h = max(0, min(a["y"] + a["h"], b["y"] + b["h"]) - max(a["y"], b["y"]))
    return w * h / min(a["w"] * a["h"], b["w"] * b["h"])


def _box_iou(a, b):
    area_a, area_b = a["w"] * a["h"], b["w"] * b["h"]
    intersection = _overlap(a, b) * min(area_a, area_b)
    return intersection / (area_a + area_b - intersection)


def reading_order(boxes):
    """Read separated columns first, then align neighboring panels by row."""
    columns = []
    for box in sorted(boxes, key=lambda b: b["x"]):
        if not columns or box["x"] >= columns[-1][0] - 0.006:
            columns.append((box["x"] + box["w"], [box]))
        else:
            edge, column = columns[-1]
            column.append(box)
            columns[-1] = (max(edge, box["x"] + box["w"]), column)
    steps = []
    for _, column in columns:
        rows = []
        for box in sorted(column, key=lambda b: b["y"]):
            if not rows or box["y"] - rows[-1][0] > 0.014:
                rows.append((box["y"], [box]))
            else:
                rows[-1][1].append(box)
        for _, row in rows:
            steps.extend(sorted(row, key=lambda box: box["x"]))
    return steps


def _predict_device() -> str:
    import torch

    return "mps" if torch.backends.mps.is_available() else "cpu"


def _suppress_duplicates(boxes: list[dict], iou_limit: float = 0.7) -> list[dict]:
    kept: list[dict] = []
    for box in sorted(boxes, key=lambda b: b["confidence"], reverse=True):
        if all(_box_iou(box, other) <= iou_limit for other in kept):
            kept.append(box)
    return kept


def _load_model(weights: Path):
    global _MODEL, _MODEL_WEIGHTS
    if _MODEL is not None and _MODEL_WEIGHTS == weights:
        return _MODEL
    with _stdout_to_stderr():
        from ultralytics import YOLO

        model = YOLO(str(weights))
    _MODEL = model
    _MODEL_WEIGHTS = weights
    return _MODEL


def model_panels(
    image_path: Path, weights: Path, conf: float = 0.25
) -> list[dict] | None:
    """Return normalized panel boxes in reading order, or None if unavailable."""
    if not weights.is_file():
        return None
    try:
        with _stdout_to_stderr():
            from ultralytics import YOLO  # noqa: F401
    except ImportError:
        return None
    if not _prepare_yolo_config_dir():
        return None

    import cv2

    gray = cv2.imread(str(image_path), cv2.IMREAD_GRAYSCALE)
    if gray is None:
        return None
    height, width = gray.shape
    if min(height, width) < 100:
        return []

    model = _load_model(weights)
    with _stdout_to_stderr():
        results = model.predict(
            str(image_path),
            conf=conf,
            imgsz=1024,
            device=_predict_device(),
            verbose=False,
        )
    boxes: list[dict] = []
    for result in results:
        if result.boxes is None:
            continue
        for row in result.boxes:
            score = float(row.conf[0])
            x1, y1, x2, y2 = (float(v) for v in row.xyxy[0])
            x = max(0.0, min(1.0, x1 / width))
            y = max(0.0, min(1.0, y1 / height))
            x2n = max(0.0, min(1.0, x2 / width))
            y2n = max(0.0, min(1.0, y2 / height))
            w = max(0.0, x2n - x)
            h = max(0.0, y2n - y)
            if w <= 0 or h <= 0:
                continue
            boxes.append({"x": x, "y": y, "w": w, "h": h, "confidence": score})

    return reading_order(_suppress_duplicates(boxes))


def _main(argv: list[str] | None = None) -> int:
    import json

    args = argv if argv is not None else sys.argv[1:]
    if len(args) != 2:
        print("usage: yolo_panels.py IMAGE WEIGHTS", file=sys.stderr)
        return 2
    boxes = model_panels(Path(args[0]), Path(args[1]))
    print(json.dumps(boxes))
    return 0


if __name__ == "__main__":
    raise SystemExit(_main())