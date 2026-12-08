"""Fast tests for YOLO dataset export (no ultralytics import)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

STEPS = Path(__file__).resolve().parent
if str(STEPS) not in sys.path:
    sys.path.insert(0, str(STEPS))

from train import (  # noqa: E402
    HELDOUT_FILE,
    _validate_and_clamp_box,
    build_dataset,
    load_heldout_ids,
    to_yolo,
)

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


def test_load_heldout_ids_requires_repository_file(tmp_path: Path):
    missing = tmp_path / "heldout.txt"
    with pytest.raises(ValueError, match="held-out kit list missing"):
        load_heldout_ids(missing)


def test_canonical_heldout_from_repository_file_blocks_export(tmp_path: Path):
    """Regression: repository held-out list must always apply (no CLI override)."""
    heldout = load_heldout_ids(HELDOUT_FILE)
    assert 411 in heldout
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / "411.json").write_text("[]")
    kit_dir = tmp_path / "pages" / "411"
    kit_dir.mkdir(parents=True)
    (kit_dir / "1.png").write_bytes(b"x")
    with pytest.raises(ValueError, match="held-out kit 411"):
        build_dataset(labels_dir, tmp_path / "pages", tmp_path / "out", heldout=heldout)


def test_tiny_box_dimension_rejected(tmp_path: Path):
    kit = 8010
    row = {"page_no": 1, "step_no": 1, "x": 0.1, "y": 0.2, "w": 1e-7, "h": 0.4}
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(json.dumps([row]))
    kit_dir = tmp_path / "pages" / str(kit)
    kit_dir.mkdir(parents=True)
    (kit_dir / "1.png").write_bytes(b"x")
    with pytest.raises(ValueError, match=f"kit {kit} page 1 invalid box.*at least 0.001"):
        build_dataset(labels_dir, tmp_path / "pages", tmp_path / "out", heldout=set())


def test_oversized_coordinate_reports_invalid_row(tmp_path: Path):
    kit = 8011
    row = {"page_no": 1, "step_no": 1, "x": 10**400, "y": 0.1, "w": 0.2, "h": 0.3}
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(json.dumps([row]))
    kit_dir = tmp_path / "pages" / str(kit)
    kit_dir.mkdir(parents=True)
    (kit_dir / "1.png").write_bytes(b"x")
    with pytest.raises(ValueError, match=f"kit {kit} page 1 invalid box"):
        build_dataset(labels_dir, tmp_path / "pages", tmp_path / "out", heldout=set())


def test_invalid_box_geometry_raises(tmp_path: Path):
    kit = 8001
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(
        json.dumps(
            [{"page_no": 1, "step_no": 1, "x": 0.9, "y": 0.1, "w": 0.4, "h": 0.2}]
        )
    )
    kit_dir = tmp_path / "pages" / str(kit)
    kit_dir.mkdir(parents=True)
    (kit_dir / "1.png").write_bytes(b"x")
    with pytest.raises(ValueError, match=f"kit {kit} page 1.*outside page bounds"):
        build_dataset(labels_dir, tmp_path / "pages", tmp_path / "out", heldout=set())


def test_box_edge_clamped_within_tolerance():
    row = {"page_no": 1, "step_no": 1, "x": 0.0, "y": 0.0, "w": 1.001, "h": 0.5}
    clamped = _validate_and_clamp_box(row, kit_id=1, page_no=1)
    assert to_yolo(clamped) == "0 0.500000 0.250000 1.000000 0.500000"


def test_zero_pngs_lists_annotated_pages(tmp_path: Path):
    kit = 8012
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(
        json.dumps(
            [
                {"page_no": 1, "step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4},
                {"page_no": 3, "step_no": 2, "x": 0.2, "y": 0.3, "w": 0.3, "h": 0.4},
            ]
        )
    )
    out = tmp_path / "yolo"
    stale = out / "images" / "train" / "stale.png"
    stale.parent.mkdir(parents=True)
    stale.write_text("keep-me")
    with pytest.raises(ValueError, match=f"kit {kit} missing renders.*\\[1, 3\\]"):
        build_dataset(labels_dir, tmp_path / "pages", out, heldout=set())
    assert stale.read_text() == "keep-me"


def test_dangling_page_symlink_counts_as_missing(tmp_path: Path):
    kit = 8013
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(
        json.dumps(
            [{"page_no": 3, "step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4}]
        )
    )
    kit_dir = tmp_path / "pages" / str(kit)
    kit_dir.mkdir(parents=True)
    (kit_dir / "1.png").write_bytes(b"ok")
    (kit_dir / "3.png").symlink_to(tmp_path / "missing.png")
    out = tmp_path / "yolo"
    stale = out / "images" / "train" / "stale.png"
    stale.parent.mkdir(parents=True)
    stale.write_text("keep-me")
    with pytest.raises(ValueError, match=f"kit {kit} missing renders.*\\[3\\]"):
        build_dataset(labels_dir, tmp_path / "pages", out, heldout=set())
    assert stale.read_text() == "keep-me"


def test_annotated_page_without_render_raises_before_clearing(tmp_path: Path):
    kit = 8002
    labels_dir = tmp_path / "labels"
    labels_dir.mkdir()
    (labels_dir / f"{kit}.json").write_text(
        json.dumps(
            [{"page_no": 3, "step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4}]
        )
    )
    kit_dir = tmp_path / "pages" / str(kit)
    kit_dir.mkdir(parents=True)
    for page in (1, 2):
        (kit_dir / f"{page}.png").write_bytes(b"x")

    out = tmp_path / "yolo"
    stale = out / "images" / "train" / "stale.png"
    stale.parent.mkdir(parents=True)
    stale.write_text("keep-me")

    with pytest.raises(ValueError, match=f"kit {kit} missing renders.*\\[3\\]"):
        build_dataset(labels_dir, tmp_path / "pages", out, heldout=set())
    assert stale.read_text() == "keep-me"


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
    out = tmp_path / "yolo"
    for sub in ("images/train", "images/val", "labels/train", "labels/val"):
        stale_dir = out / sub
        stale_dir.mkdir(parents=True)
        (stale_dir / "9999_stale.png").write_text("stale")

    for kit in (101, 102, 103, 104, 105):
        (labels_dir / f"{kit}.json").write_text("[]")
        kit_dir = pages_root / str(kit)
        kit_dir.mkdir(parents=True)
        for page in (1, 2):
            (kit_dir / f"{page}.png").write_bytes(b"x")

    splits = build_dataset(
        labels_dir, pages_root, out, heldout=set(), val_frac=0.4, seed=7
    )
    train = set(splits["train_kits"])
    val = set(splits["val_kits"])
    assert train.isdisjoint(val)
    assert train | val == {101, 102, 103, 104, 105}

    assert not (out / "images" / "train" / "9999_stale.png").exists()
    assert not (out / "images" / "val" / "9999_stale.png").exists()

    for kit in train:
        for page in (1, 2):
            assert (out / "images" / "train" / f"{kit}_{page}.png").is_symlink()
            assert not (out / "images" / "val" / f"{kit}_{page}.png").exists()
    for kit in val:
        for page in (1, 2):
            assert (out / "images" / "val" / f"{kit}_{page}.png").is_symlink()
            assert not (out / "images" / "train" / f"{kit}_{page}.png").exists()


def test_load_heldout_ids_includes_fixed_and_file():
    ids = load_heldout_ids(HELDOUT_FILE)
    assert {1059, 2678, 977} <= ids
    for line in HELDOUT_FILE.read_text().splitlines():
        line = line.strip()
        if line:
            assert int(line) in ids

def test_page_symlink_into_other_kit_rejected(tmp_path: Path):
    pages = tmp_path / "pages"
    (pages / "411").mkdir(parents=True)
    (pages / "411" / "1.png").write_bytes(b"png")
    (pages / "26").mkdir()
    (pages / "26" / "1.png").symlink_to(pages / "411" / "1.png")
    labels = tmp_path / "labels"
    labels.mkdir()
    (labels / "26.json").write_text(json.dumps([{"page_no": 1, "step_no": 1, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2}]))
    with pytest.raises(ValueError, match="resolves outside"):
        build_dataset(labels, pages, tmp_path / "out", heldout={411})
    assert not (tmp_path / "out").exists()
