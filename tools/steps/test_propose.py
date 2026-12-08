"""Tests for CV proposal and overlay tools."""

import json
import shutil
from pathlib import Path

import cv2
import numpy as np
import pytest

from overlay import main as overlay_main
from propose import main as propose_main
from propose import propose_kit, repo_root

ROOT = repo_root()
REQUIRED_KEYS = {"page_no", "step_no", "x", "y", "w", "h"}


def test_propose_kit_tags_page_no(tmp_path: Path):
    source = ROOT / "data/pages/67/2.png"
    if not source.is_file():
        pytest.skip(f"missing {source}")
    for name in ("1.png", "2.png"):
        shutil.copy(source, tmp_path / name)
    rows = propose_kit(tmp_path)
    page_nos = {row["page_no"] for row in rows}
    assert page_nos <= {1, 2}
    assert page_nos  # at least one page produced boxes
    for row in rows:
        assert REQUIRED_KEYS <= row.keys()
        assert "confidence" not in row


def test_main_accepts_multiple_kit_ids(monkeypatch):
    seen: list[str] = []

    def fake_write(kit_id: str) -> tuple[str, int]:
        seen.append(kit_id)
        return kit_id, 0

    class _ImmediateExecutor:
        def __init__(self, **_: object) -> None:
            pass

        def __enter__(self):
            return self

        def __exit__(self, *args: object) -> None:
            return None

        def map(self, fn, items):
            return [fn(item) for item in items]

    monkeypatch.setattr("propose.ProcessPoolExecutor", _ImmediateExecutor)
    monkeypatch.setattr("propose._write_kit", fake_write)
    propose_main(["26", "103", "161"])
    assert sorted(seen) == ["103", "161", "26"]


def test_overlay_writes_every_page(tmp_path: Path):
    pages_dir = tmp_path / "pages"
    out_dir = tmp_path / "out"
    pages_dir.mkdir()
    for stem in ("1", "2"):
        img = np.zeros((100, 200, 3), dtype=np.uint8)
        cv2.imwrite(str(pages_dir / f"{stem}.png"), img)
    labels_path = tmp_path / "labels.json"
    labels_path.write_text(
        json.dumps(
            [
                {
                    "page_no": 1,
                    "step_no": 1,
                    "x": 0.1,
                    "y": 0.1,
                    "w": 0.2,
                    "h": 0.2,
                }
            ]
        )
    )
    overlay_main([str(labels_path), str(pages_dir), str(out_dir)])

    for stem in ("1", "2"):
        src = cv2.imread(str(pages_dir / f"{stem}.png"))
        dst = cv2.imread(str(out_dir / f"{stem}.png"))
        assert dst is not None
        assert src.shape == dst.shape

    unchanged = cv2.imread(str(out_dir / "2.png"))
    source_two = cv2.imread(str(pages_dir / "2.png"))
    assert np.array_equal(unchanged, source_two)

    labeled = cv2.imread(str(out_dir / "1.png"))
    source_one = cv2.imread(str(pages_dir / "1.png"))
    assert not np.array_equal(labeled, source_one)


def test_overlay_missing_pages_dir_exits_nonzero(tmp_path: Path):
    labels_path = tmp_path / "labels.json"
    labels_path.write_text("[]")
    out_dir = tmp_path / "out"
    with pytest.raises(SystemExit) as exc_info:
        overlay_main(
            [str(labels_path), str(tmp_path / "missing_pages"), str(out_dir)]
        )
    assert exc_info.value.code == 1


def test_overlay_output_uses_canonical_page_filename(tmp_path: Path):
    pages_dir = tmp_path / "pages"
    out_dir = tmp_path / "out"
    pages_dir.mkdir()
    cv2.imwrite(str(pages_dir / "001.png"), np.zeros((50, 50, 3), dtype=np.uint8))
    labels_path = tmp_path / "labels.json"
    labels_path.write_text(
        json.dumps(
            [
                {
                    "page_no": 1,
                    "step_no": 1,
                    "x": 0.1,
                    "y": 0.1,
                    "w": 0.2,
                    "h": 0.2,
                }
            ]
        )
    )
    overlay_main([str(labels_path), str(pages_dir), str(out_dir)])
    assert (out_dir / "1.png").is_file()
    assert not (out_dir / "001.png").exists()