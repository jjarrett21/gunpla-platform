# /// script
# requires-python = ">=3.12"
# dependencies = ["ultralytics"]
# ///
"""Export labeled manual pages to a YOLO dataset and train yolo11n."""

from __future__ import annotations

import argparse
import json
import random
import shutil
import sys
from collections import defaultdict
from pathlib import Path

STEPS = Path(__file__).resolve().parent

FIXED_HELDOUT_IDS = {1059, 2678, 977}


def repo_root() -> Path:
    current = STEPS
    for _ in range(8):
        if (current / "tools").is_dir():
            return current
        current = current.parent
    raise RuntimeError(f"could not locate repo root from {STEPS}")


ROOT = repo_root()

DEFAULT_LABELS_DIR = STEPS / "labels" / "train"
DEFAULT_WEIGHTS = STEPS / "models" / "panel-yolo11n.pt"
DEFAULT_PAGES = ROOT / "data" / "pages"
DEFAULT_YOLO_OUT = ROOT / "data" / "yolo"
HELDOUT_FILE = STEPS / "kits" / "heldout.txt"


def to_yolo(row: dict) -> str:
    cx = row["x"] + row["w"] / 2
    cy = row["y"] + row["h"] / 2
    return f"0 {cx:.6f} {cy:.6f} {row['w']:.6f} {row['h']:.6f}"


def load_heldout_ids(path: Path) -> set[int]:
    ids = set(FIXED_HELDOUT_IDS)
    if path.is_file():
        for line in path.read_text().splitlines():
            line = line.strip()
            if line and not line.startswith("#"):
                ids.add(int(line))
    return ids


def _kit_pages(pages_root: Path, kit_id: int) -> list[int]:
    directory = pages_root / str(kit_id)
    pages = sorted(directory.glob("*.png"), key=lambda path: int(path.stem))
    return [int(page.stem) for page in pages]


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

    for sub in ("images/train", "images/val", "labels/train", "labels/val"):
        target = out / sub
        if target.exists():
            for child in target.iterdir():
                child.unlink()
        target.mkdir(parents=True, exist_ok=True)

    for file in label_files:
        kit_id = int(file.stem)
        split = split_for[kit_id]
        by_page: dict[int, list[dict]] = defaultdict(list)
        for row in json.loads(file.read_text()):
            by_page[int(row["page_no"])].append(row)

        page_numbers = _kit_pages(pages_root, kit_id)
        if not page_numbers:
            raise ValueError(f"no pages found for kit {kit_id} under {pages_root}")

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

    model = YOLO("yolo11n.pt")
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
    parser.add_argument(
        "--heldout-file",
        type=Path,
        default=HELDOUT_FILE,
        help=f"extra held-out kit ids, one per line (default: {HELDOUT_FILE})",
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

    heldout = load_heldout_ids(args.heldout_file)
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