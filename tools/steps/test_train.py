"""Fast tests for YOLO dataset export (no ultralytics import)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

STEPS = Path(__file__).resolve().parent
if str(STEPS) not in sys.path:
    sys.path.insert(0, str(STEPS))

from train import build_dataset, load_heldout_ids, to_yolo  # noqa: E402

ROOT = STEPS.parents[1]


def test_to_yolo():
    assert to_yolo({"x": 0.1, "y": 0.2, "w": 0.4, "h": 0.2}) == (
        "0 0.300000 0.300000 0.400000 0.200000"
    )


def test_heldout_leak_raises(tmp_path: Path):
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / "1059.json").write_text("[]")
    pages_root = tmp_path / "pages"
    pages_root.mkdir()
    with pytest.raises(ValueError, match="held-out"):
        build_dataset(labels_dir, pages_root, tmp_path / "out", heldout={1059})


def test_empty_pages_exported(tmp_path: Path):
    kit = 9999
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(
        json.dumps(
            [{"page_no": 2, "step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4}]
        )
    )
    pages_root = tmp_path / "pages"
    kit_dir = pages_root / str(kit)
    kit_dir.mkdir(parents=True)
    for page in (1, 2, 3):
        (kit_dir / f"{page}.png").write_bytes(b"png")

    out = tmp_path / "yolo"
    splits = build_dataset(labels_dir, pages_root, out, heldout=set(), val_frac=0.5, seed=7)
    split = "train" if kit in splits["train_kits"] else "val"
    images = sorted((out / "images" / split).glob(f"{kit}_*.png"))
    label_files = sorted((out / "labels" / split).glob(f"{kit}_*.txt"))
    assert len(images) == 3
    assert len(label_files) == 3
    assert (out / "labels" / split / f"{kit}_1.txt").read_text() == ""
    assert (out / "labels" / split / f"{kit}_3.txt").read_text() == ""
    page2 = (out / "labels" / split / f"{kit}_2.txt").read_text().strip()
    assert page2 == "0 0.250000 0.400000 0.300000 0.400000"


def test_split_is_by_kit(tmp_path: Path):
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    pages_root = tmp_path / "pages"
    for kit in (101, 102, 103, 104, 105):
        (labels_dir / f"{kit}.json").write_text("[]")
        kit_dir = pages_root / str(kit)
        kit_dir.mkdir(parents=True)
        (kit_dir / "1.png").write_bytes(b"x")

    splits = build_dataset(
        labels_dir, pages_root, tmp_path / "yolo", heldout=set(), val_frac=0.4, seed=7
    )
    train = set(splits["train_kits"])
    val = set(splits["val_kits"])
    assert train.isdisjoint(val)
    assert train | val == {101, 102, 103, 104, 105}


def test_load_heldout_ids_includes_fixed_and_file():
    heldout_file = STEPS / "kits" / "heldout.txt"
    ids = load_heldout_ids(heldout_file)
    assert {1059, 2678, 977} <= ids
    for line in heldout_file.read_text().splitlines():
        line = line.strip()
        if line:
            assert int(line) in ids