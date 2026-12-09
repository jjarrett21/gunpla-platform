"""Tests for step/page cropping CLI."""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import pytest
from PIL import Image

STEPS = Path(__file__).resolve().parent
if str(STEPS) not in sys.path:
    sys.path.insert(0, str(STEPS))

from crop_steps import crop_step, main as crop_main


def _page_image(size: tuple[int, int] = (2000, 1000)) -> Image.Image:
    width, height = size
    arr = np.zeros((height, width, 3), dtype=np.uint8)
    arr[:, :, 1] = 127
    return Image.fromarray(arr, mode="RGB")


def test_single_box_crop_size():
    page = _page_image()
    out = crop_step(page, [{"x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2}])
    # margin 0.01 each side -> normalized width 0.22 of page width 2000
    assert abs(out.width - 0.22 * 2000) <= 2
    assert abs(out.height - 0.22 * 1000) <= 2


def test_parts_stacked_vertically():
    page = _page_image()
    boxes = [
        {"x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2},
        {"x": 0.5, "y": 0.5, "w": 0.1, "h": 0.1},
    ]
    out = crop_step(page, boxes)
    # first part: 0.22 * page dims; second: 0.12 * page dims
    w1 = int(round(0.22 * 2000))
    h1 = int(round(0.22 * 1000))
    w2 = int(round(0.12 * 2000))
    h2 = int(round(0.12 * 1000))
    assert out.width == max(w1, w2)
    assert out.height == h1 + h2


def test_empty_pixel_crop_raises():
    page = _page_image(size=(32, 32))
    with pytest.raises(ValueError, match="empty pixel rectangle"):
        crop_step(page, [{"x": 0.999, "y": 0.1, "w": 0.001, "h": 0.2}])


def test_long_edge_capped():
    page = _page_image()
    full = [{"x": 0.0, "y": 0.0, "w": 1.0, "h": 1.0}]
    step = crop_step(page, full, max_edge=1200)
    assert max(step.width, step.height) == 1200

    page_only = page.copy()
    long_edge = max(page_only.width, page_only.height)
    assert long_edge == 2000
    from crop_steps import resize_long_edge

    shrunk = resize_long_edge(page_only, 2000)
    assert max(shrunk.width, shrunk.height) == 2000


def test_manifest_roundtrip(tmp_path: Path, capsys):
    page_path = tmp_path / "p1.png"
    _page_image().save(page_path)

    manifest = {
        "kit_id": 42,
        "pages": [
            {"page_no": 1, "image_path": str(page_path)},
            {"page_no": 2, "image_path": str(tmp_path / "missing-use.png")},
        ],
        "steps": [
            {
                "seq": 1,
                "page_no": 1,
                "boxes": [{"x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2}],
            }
        ],
    }
    (tmp_path / "unused.png").write_bytes(b"x")  # page 2 has no steps

    out_dir = tmp_path / "out"
    crop_main([str(out_dir)], stdin=json.dumps(manifest))

    captured = capsys.readouterr()
    payload = json.loads(captured.out)
    assert len(payload["steps"]) == 1
    assert len(payload["pages"]) == 1
    assert payload["pages"][0]["page_no"] == 1

    step_entry = payload["steps"][0]
    page_entry = payload["pages"][0]
    assert step_entry["file"] == f"steps/{step_entry['seq']}-{step_entry['hash8']}.webp"
    assert page_entry["file"] == f"pages/{page_entry['page_no']}-{page_entry['hash8']}.webp"

    step_file = out_dir / step_entry["file"]
    page_file = out_dir / page_entry["file"]
    assert step_file.is_file()
    assert page_file.is_file()

    for entry, path in ((step_entry, step_file), (page_entry, page_file)):
        digest = hashlib.sha256(path.read_bytes()).hexdigest()[:8]
        assert entry["hash8"] == digest
        with Image.open(path) as img:
            assert img.format == "WEBP"
            assert img.size == (entry["width"], entry["height"])


def test_step_missing_page_errors(tmp_path: Path, capsys):
    page_path = tmp_path / "p1.png"
    _page_image().save(page_path)
    manifest = {
        "kit_id": 1,
        "pages": [{"page_no": 1, "image_path": str(page_path)}],
        "steps": [
            {
                "seq": 1,
                "page_no": 99,
                "boxes": [{"x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2}],
            }
        ],
    }
    out_dir = tmp_path / "out"
    with pytest.raises(SystemExit) as exc:
        crop_main([str(out_dir)], stdin=json.dumps(manifest))
    assert exc.value.code != 0
    err = capsys.readouterr().err
    assert "page" in err.lower()


def test_zero_area_box_errors(tmp_path: Path, capsys):
    page_path = tmp_path / "p1.png"
    _page_image().save(page_path)
    manifest = {
        "kit_id": 1,
        "pages": [{"page_no": 1, "image_path": str(page_path)}],
        "steps": [
            {
                "seq": 1,
                "page_no": 1,
                "boxes": [{"x": 1.5, "y": 0.1, "w": 0.2, "h": 0.2}],
            }
        ],
    }
    out_dir = tmp_path / "out"
    with pytest.raises(SystemExit) as exc:
        crop_main([str(out_dir)], stdin=json.dumps(manifest))
    assert exc.value.code != 0

def test_large_render_pages_allowed():
    import crop_steps

    assert crop_steps.Image.MAX_IMAGE_PIXELS >= 200_000_000
