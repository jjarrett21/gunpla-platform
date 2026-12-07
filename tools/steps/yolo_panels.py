"""Run the trained panel detector when weights are available."""

from __future__ import annotations

from pathlib import Path

_MODEL = None
_MODEL_WEIGHTS: Path | None = None


def _suppress_duplicates(boxes: list[dict], iou_limit: float = 0.7) -> list[dict]:
    from detect_steps import box_iou

    kept: list[dict] = []
    for box in sorted(boxes, key=lambda b: b["confidence"], reverse=True):
        if all(box_iou(box, other) <= iou_limit for other in kept):
            kept.append(box)
    return kept


def _load_model(weights: Path):
    global _MODEL, _MODEL_WEIGHTS
    if _MODEL is not None and _MODEL_WEIGHTS == weights:
        return _MODEL
    from ultralytics import YOLO

    _MODEL = YOLO(str(weights))
    _MODEL_WEIGHTS = weights
    return _MODEL


def model_panels(
    image_path: Path, weights: Path, conf: float = 0.25
) -> list[dict] | None:
    """Return normalized panel boxes in reading order, or None if unavailable."""
    if not weights.is_file():
        return None
    try:
        from ultralytics import YOLO  # noqa: F401
    except ImportError:
        return None

    import cv2

    from detect_steps import reading_order

    gray = cv2.imread(str(image_path), cv2.IMREAD_GRAYSCALE)
    if gray is None:
        return None
    height, width = gray.shape
    if min(height, width) < 100:
        return []

    model = _load_model(weights)
    results = model.predict(str(image_path), conf=conf, verbose=False)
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