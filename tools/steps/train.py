# /// script
# requires-python = ">=3.12"
# dependencies = ["ultralytics"]
# ///
"""Export labeled manual pages to a YOLO dataset and train yolo11s."""

from __future__ import annotations

import argparse
import json
import math
import random
import shutil
import sys
from collections import defaultdict
from pathlib import Path

STEPS = Path(__file__).resolve().parent

FIXED_HELDOUT_IDS = {1059, 2678, 977}
EDGE_EPS = 0.002
MIN_BOX_DIM = 0.001


def repo_root() -> Path:
    current = STEPS
    for _ in range(8):
        if (current / "tools").is_dir():
            return current
        current = current.parent
    raise RuntimeError(f"could not locate repo root from {STEPS}")


ROOT = repo_root()

DEFAULT_LABELS_DIR = STEPS / "labels" / "train"
DEFAULT_WEIGHTS = STEPS / "models" / "panel-yolo11s.pt"
DEFAULT_PAGES = ROOT / "data" / "pages"
DEFAULT_YOLO_OUT = ROOT / "data" / "yolo"
HELDOUT_FILE = STEPS / "kits" / "heldout.txt"


def to_yolo(row: dict) -> str:
    cx = row["x"] + row["w"] / 2
    cy = row["y"] + row["h"] / 2
    return f"0 {cx:.6f} {cy:.6f} {row['w']:.6f} {row['h']:.6f}"


def _validate_and_clamp_box(row: dict, *, kit_id: int, page_no: int) -> dict:
    try:
        x = float(row["x"])
        y = float(row["y"])
        w = float(row["w"])
        h = float(row["h"])
    except (KeyError, OverflowError, TypeError, ValueError) as exc:
        raise ValueError(
            f"kit {kit_id} page {page_no} invalid box {row!r}: {exc}"
        ) from exc
    for name, value in (("x", x), ("y", y), ("w", w), ("h", h)):
        if not math.isfinite(value):
            raise ValueError(
                f"kit {kit_id} page {page_no} invalid box {row!r}: non-finite {name}"
            )
    if w < MIN_BOX_DIM or h < MIN_BOX_DIM:
        raise ValueError(
            f"kit {kit_id} page {page_no} invalid box {row!r}: "
            f"width and height must be at least {MIN_BOX_DIM}"
        )
    x2 = x + w
    y2 = y + h
    if (
        x < -EDGE_EPS
        or y < -EDGE_EPS
        or x2 > 1 + EDGE_EPS
        or y2 > 1 + EDGE_EPS
    ):
        raise ValueError(
            f"kit {kit_id} page {page_no} invalid box {row!r}: outside page bounds"
        )
    if x < 0 or y < 0 or x2 > 1 or y2 > 1:
        x = max(0.0, x)
        y = max(0.0, y)
        x2 = min(1.0, x2)
        y2 = min(1.0, y2)
        w = x2 - x
        h = y2 - y
        if w < MIN_BOX_DIM or h < MIN_BOX_DIM:
            raise ValueError(
                f"kit {kit_id} page {page_no} invalid box {row!r}: "
                f"width and height must be at least {MIN_BOX_DIM}"
            )
    return {**row, "x": x, "y": y, "w": w, "h": h}


def load_heldout_ids(path: Path | None = None) -> set[int]:
    path = path or HELDOUT_FILE
    if not path.is_file():
        raise ValueError(f"held-out kit list missing: {path}")
    ids = set(FIXED_HELDOUT_IDS)
    for line in path.read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            ids.add(int(line))
    return ids


def _kit_pages(pages_root: Path, kit_id: int) -> list[int]:
    directory = pages_root / str(kit_id)
    if not directory.is_dir():
        return []
    page_numbers: list[int] = []
    for path in sorted(directory.glob("*.png"), key=lambda item: int(item.stem)):
        if path.resolve().is_file():
            page_numbers.append(int(path.stem))
    return page_numbers


def build_dataset(
    labels_dir: Path,
    pages_root: Path,
    out: Path,
    heldout: set[int],
    val_frac: float = 0.15,
    seed: int = 7,
) -> dict:
    label_files = sorted(labels_dir.glob("*.json"))
    if not label_files:
        raise ValueError(f"no label files found in {labels_dir}")

    kit_ids: list[int] = []
    for file in label_files:
        kit_id = int(file.stem)
        if kit_id in heldout:
            raise ValueError(f"held-out kit {kit_id} must not appear in {labels_dir}")
        kit_ids.append(kit_id)

    rng = random.Random(seed)
    shuffled = kit_ids[:]
    rng.shuffle(shuffled)
    if len(shuffled) <= 1:
        val_kits: list[int] = []
        train_kits = shuffled
    else:
        n_val = max(1, int(round(len(shuffled) * val_frac)))
        n_val = min(n_val, len(shuffled) - 1)
        val_kits = sorted(shuffled[:n_val])
        train_kits = sorted(shuffled[n_val:])

    split_for = {kit: "val" for kit in val_kits}
    for kit in train_kits:
        split_for[kit] = "train"

    kits: list[tuple[int, dict[int, list[dict]], list[int]]] = []
    for file in label_files:
        kit_id = int(file.stem)
        by_page: dict[int, list[dict]] = defaultdict(list)
        for row in json.loads(file.read_text()):
            by_page[int(row["page_no"])].append(row)

        page_numbers = _kit_pages(pages_root, kit_id)
        rendered = set(page_numbers)
        missing = sorted(page for page in by_page if page not in rendered)
        if missing:
            raise ValueError(
                f"kit {kit_id} missing renders for annotated pages: {missing}"
            )
        if not page_numbers:
            raise ValueError(f"no pages found for kit {kit_id} under {pages_root}")

        kit_dir = pages_root.resolve() / str(kit_id)
        for page_no in page_numbers:
            src = (pages_root / str(kit_id) / f"{page_no}.png").resolve()
            if src.parent != kit_dir:
                raise ValueError(f"kit {kit_id} page {page_no} resolves outside {kit_dir}: {src}")

        for page_no, rows in list(by_page.items()):
            by_page[page_no] = [
                _validate_and_clamp_box(row, kit_id=kit_id, page_no=page_no)
                for row in rows
            ]

        kits.append((kit_id, by_page, page_numbers))

    for sub in ("images/train", "images/val", "labels/train", "labels/val"):
        target = out / sub
        if target.exists():
            for child in target.iterdir():
                child.unlink()
        target.mkdir(parents=True, exist_ok=True)

    for kit_id, by_page, page_numbers in kits:
        split = split_for[kit_id]
        for page_no in page_numbers:
            src = (pages_root / str(kit_id) / f"{page_no}.png").resolve()
            if not src.is_file():
                raise ValueError(f"missing page image {src}")
            stem = f"{kit_id}_{page_no}"
            image_dest = out / "images" / split / f"{stem}.png"
            if image_dest.exists() or image_dest.is_symlink():
                image_dest.unlink()
            image_dest.symlink_to(src)

            lines = [to_yolo(row) for row in by_page.get(page_no, ())]
            label_dest = out / "labels" / split / f"{stem}.txt"
            label_dest.write_text(("\n".join(lines) + "\n") if lines else "")

    yaml_path = out / "data.yaml"
    yaml_path.write_text(
        "\n".join(
            [
                f"path: {out.resolve()}",
                "train: images/train",
                "val: images/val",
                "names:",
                "  0: panel",
                "nc: 1",
                "",
            ]
        )
    )

    return {"train_kits": train_kits, "val_kits": val_kits}


def run_training(
    data_yaml: Path,
    *,
    epochs: int,
    weights_out: Path,
    device: str,
    project: Path,
    name: str = "panel",
) -> Path:
    from ultralytics import YOLO

    model = YOLO("yolo11s.pt")
    results = model.train(
        data=str(data_yaml),
        epochs=epochs,
        imgsz=1024,
        batch=8,
        device=device,
        patience=20,
        project=str(project),
        name=name,
        exist_ok=True,
    )
    best = Path(results.save_dir) / "weights" / "best.pt"
    if not best.is_file():
        raise RuntimeError(f"training finished without weights at {best}")
    weights_out.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(best, weights_out)
    return best


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--labels-dir",
        type=Path,
        default=DEFAULT_LABELS_DIR,
        help=f"directory of per-kit label JSON (default: {DEFAULT_LABELS_DIR})",
    )
    parser.add_argument(
        "--pages-root",
        type=Path,
        default=DEFAULT_PAGES,
        help=f"root of rendered manual pages (default: {DEFAULT_PAGES})",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=DEFAULT_YOLO_OUT,
        help=f"YOLO dataset output directory (default: {DEFAULT_YOLO_OUT})",
    )
    parser.add_argument("--epochs", type=int, default=100)
    parser.add_argument("--device", default="mps")
    parser.add_argument(
        "--weights",
        type=Path,
        default=DEFAULT_WEIGHTS,
        help=f"copy training best.pt here (default: {DEFAULT_WEIGHTS})",
    )
    parser.add_argument(
        "--project",
        type=Path,
        default=STEPS / "runs",
        help="ultralytics project directory for run artifacts",
    )
    parser.add_argument("--name", default="panel", help="ultralytics run name")
    parser.add_argument(
        "--export-only",
        action="store_true",
        help="only build the YOLO dataset, do not train",
    )
    args = parser.parse_args(argv)

    heldout = load_heldout_ids()
    splits = build_dataset(
        args.labels_dir, args.pages_root, args.out, heldout=heldout
    )
    print(
        f"exported {args.out}: "
        f"{len(splits['train_kits'])} train kits, {len(splits['val_kits'])} val kits"
    )
    if args.export_only:
        return 0

    best = run_training(
        args.out / "data.yaml",
        epochs=args.epochs,
        weights_out=args.weights,
        device=args.device,
        project=args.project,
        name=args.name,
    )
    print(f"best weights: {best} -> {args.weights}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())