"""Exercise the CLI used by the scraper."""

import json
import os
import struct
import subprocess
import zlib
from pathlib import Path

import pytest
from eval import intersection_over_union, match_panels

ROOT = Path(__file__).resolve().parents[2]
DETECT = ROOT / "tools/steps/detect_steps.py"
MAIN_WEIGHTS = Path(
    "/Users/jamesjarrett/projects/gunpla-platform/tools/steps/models/panel-yolo11n.pt"
)


def run_detect(image: Path, *, env: dict[str, str] | None = None) -> list[dict]:
    merged = {**os.environ, **(env or {})}
    result = subprocess.run(
        ["uv", "run", str(DETECT), str(image)],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        timeout=120 if env and "GUNPLA_PANEL_WEIGHTS" in env else 60,
        env=merged,
    )
    assert result.returncode == 0, result.stderr
    return json.loads(result.stdout)


def test_sample_page_finds_steps():
    image = ROOT / "data/pages/5019/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    steps = run_detect(image)
    numbers = [step["step_no"] for step in steps]
    assert len(numbers) >= 20
    assert len(numbers) == len(set(numbers))
    assert set(range(50, 91)) <= set(numbers)
    for step in steps:
        assert 0 <= step["x"] < step["x"] + step["w"] <= 1
        assert 0 <= step["y"] < step["y"] + step["h"] <= 1
        assert 0 <= step["confidence"] <= 1


def test_empty_image_returns_empty_list(tmp_path: Path):
    def chunk(kind, data):
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data))
        )

    path = tmp_path / "blank.png"
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", 800, 300, 8, 0, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress((b"\0" + b"\xff" * 800) * 300))
        + chunk(b"IEND", b"")
    )
    assert run_detect(path) == []


@pytest.mark.parametrize(
    "kit,page,expected",
    [
        (4921, 2, {8, 10, 15}),
        (5545, 7, {801, 802, 803, 804, 805, 806, 807, 808}),
    ],
)
def test_badge_styles(kit, page, expected):
    image = ROOT / f"data/pages/{kit}/{page}.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    assert expected <= {step["step_no"] for step in run_detect(image)}


def test_unnumbered_panels_continue_across_pages():
    directory = ROOT / "data/pages/67"
    if not all((directory / f"{n}.png").is_file() for n in (1, 2, 3)):
        pytest.skip(f"missing rendered pages in {directory}")
    labels = json.loads((ROOT / "tools/steps/labels/train/67.json").read_text())
    assert run_detect(directory / "1.png") == []
    offset = 0
    for page in (2, 3):
        steps = run_detect(directory / f"{page}.png")
        expected = [label for label in labels if label["page_no"] == page]
        assert len(match_panels(expected, steps)) >= 5
        assert [box["step_no"] for box in steps] == list(
            range(offset + 1, offset + len(steps) + 1)
        )
        offset += len(steps)


def test_panel_matching_uses_iou_and_credits_duplicates_once():
    label = {"step_no": 1, "x": 0, "y": 0, "w": 0.5, "h": 0.5}
    hit = {**label, "step_no": 10}
    tiny = {**label, "x": 0.1, "y": 0.1, "w": 0.1, "h": 0.1}
    assert match_panels([label], [tiny]) == {}
    assert len(match_panels([label], [hit, hit])) == 1


def test_missing_weights_falls_back():
    image = ROOT / "data/pages/67/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    blocked = {"GUNPLA_PANEL_WEIGHTS": "/nonexistent/panel-yolo11n.pt"}
    forced = run_detect(image, env=blocked)
    raw = json.loads(
        subprocess.check_output(
            [
                "uv",
                "run",
                "python",
                "-c",
                (
                    "import json, sys; sys.path.insert(0, 'tools/steps'); "
                    "from detect_steps import find_panels; "
                    f"print(json.dumps(find_panels({str(image)!r})))"
                ),
            ],
            cwd=ROOT,
            text=True,
        )
    )
    assert len(forced) == len(raw)
    for detected, cv in zip(forced, raw):
        for key in ("x", "y", "w", "h", "confidence"):
            assert detected[key] == pytest.approx(cv[key])


def test_model_boxes_valid():
    if not MAIN_WEIGHTS.is_file():
        pytest.skip(f"missing weights {MAIN_WEIGHTS}")
    image = ROOT / "data/pages/67/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    steps = run_detect(
        image,
        env={"GUNPLA_PANEL_WEIGHTS": str(MAIN_WEIGHTS)},
    )
    for step in steps:
        assert 0 <= step["x"]
        assert 0 <= step["y"]
        assert step["x"] + step["w"] <= 1
        assert step["y"] + step["h"] <= 1
    for left, a in enumerate(steps):
        for b in steps[left + 1 :]:
            assert intersection_over_union(a, b) <= 0.7
