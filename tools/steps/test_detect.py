"""Exercise the CLI used by the scraper."""

import json
import os
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import pytest
from eval import intersection_over_union, match_panels

ROOT = Path(__file__).resolve().parents[2]
DETECT = ROOT / "tools/steps/detect_steps.py"
MAIN_CHECKOUT_PANEL_WEIGHTS = Path(
    "/Users/jamesjarrett/projects/gunpla-platform/tools/steps/models/panel-yolo11n.pt"
)
RUNS_BEST = Path(
    "/Users/jamesjarrett/projects/gunpla-platform/tools/steps/runs/panel/weights/best.pt"
)
RUNS_LAST = Path(
    "/Users/jamesjarrett/projects/gunpla-platform/tools/steps/runs/panel/weights/last.pt"
)


def production_weights_path() -> Path:
    sys.path.insert(0, str(ROOT / "tools/steps"))
    from detect_steps import panel_weights_path

    return panel_weights_path()


def resolve_weights_for_tests() -> Path | None:
    override = os.environ.get("GUNPLA_PANEL_WEIGHTS")
    if override:
        path = Path(override)
        return path if path.is_file() else None
    path = production_weights_path()
    if path.is_file():
        return path
    for candidate in (RUNS_LAST, RUNS_BEST):
        if candidate.is_file():
            return candidate
    return None


def run_detect_raw(image: Path, *, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
    merged = {**os.environ, **(env or {})}
    return subprocess.run(
        ["uv", "run", str(DETECT), str(image)],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        timeout=120 if env and "GUNPLA_PANEL_WEIGHTS" in env else 60,
        env=merged,
    )


def run_detect(image: Path, *, env: dict[str, str] | None = None) -> list[dict]:
    result = run_detect_raw(image, env=env)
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


def test_transfer_step_numbers_assigns_each_printed_id_once():
    from detect_steps import box_iou, transfer_step_numbers

    ref = {
        "x": 0.10,
        "y": 0.10,
        "w": 0.20,
        "h": 0.20,
        "step_no": 5,
        "confidence": 0.9,
    }
    overlap_a = {"x": 0.10, "y": 0.10, "w": 0.25, "h": 0.25, "confidence": 0.81}
    overlap_b = {"x": 0.11, "y": 0.11, "w": 0.22, "h": 0.22, "confidence": 0.71}
    assert box_iou(overlap_a, overlap_b) >= 0.5
    assert box_iou(overlap_a, ref) >= 0.5
    assert box_iou(overlap_b, ref) >= 0.5
    boxes = [dict(overlap_a), dict(overlap_b), {"x": 0.7, "y": 0.1, "w": 0.2, "h": 0.2, "confidence": 0.9}]
    transfer_step_numbers(boxes, [ref])
    assert sum(1 for box in boxes if box.get("step_no") == 5) == 1
    assert len({box["step_no"] for box in boxes if "step_no" in box}) == len(
        [box for box in boxes if "step_no" in box]
    )


def test_missing_weights_falls_back(tmp_path: Path):
    directory = ROOT / "data/pages/67"
    if not all((directory / f"{n}.png").is_file() for n in (1, 2, 3)):
        pytest.skip(f"missing rendered pages in {directory}")
    cache_root = tmp_path / "cache"
    cache_root.mkdir()
    env = {
        "GUNPLA_PANEL_WEIGHTS": "/nonexistent/panel-yolo11n.pt",
        "TMPDIR": str(cache_root),
    }

    baseline_root = tmp_path / "baseline"
    baseline_root.mkdir()
    baseline_env = {**env, "TMPDIR": str(baseline_root)}
    assert run_detect(directory / "1.png", env=baseline_env) == []
    baseline_page2 = run_detect(directory / "2.png", env=baseline_env)
    baseline_page3 = run_detect(directory / "3.png", env=baseline_env)

    assert run_detect(directory / "1.png", env=env) == []

    cold_page2 = run_detect(directory / "2.png", env=env)
    warm_page3 = run_detect(directory / "3.png", env=env)
    warm_page2 = run_detect(directory / "2.png", env=env)
    assert warm_page2 == cold_page2

    fresh_root = tmp_path / "cache-fresh"
    fresh_root.mkdir()
    fresh_env = {**env, "TMPDIR": str(fresh_root)}
    fresh_page2 = run_detect(directory / "2.png", env=fresh_env)
    fresh_page3 = run_detect(directory / "3.png", env=fresh_env)
    assert fresh_page2 == cold_page2
    assert fresh_page3 == warm_page3
    assert cold_page2 == baseline_page2
    assert warm_page3 == baseline_page3

    for steps in (cold_page2, warm_page3, baseline_page2, baseline_page3):
        assert len(steps) >= 5
        numbers = [step["step_no"] for step in steps]
        assert numbers == list(range(numbers[0], numbers[0] + len(numbers)))
        assert len(numbers) == len(set(numbers))
        for step in steps:
            assert set(step) == {"step_no", "x", "y", "w", "h", "confidence"}


def test_model_panels_returns_detections():
    weights = resolve_weights_for_tests()
    if weights is None:
        pytest.skip("no panel weights available")
    image = ROOT / "data/pages/67/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    probe = ROOT / "tools/steps/yolo_panels.py"
    payload = json.loads(
        subprocess.check_output(
            ["uv", "run", str(probe), str(image), str(weights)],
            cwd=ROOT,
            text=True,
        )
    )
    assert payload is not None
    assert len(payload) > 0


def test_model_boxes_valid():
    weights = resolve_weights_for_tests()
    if weights is None:
        pytest.skip("no panel weights available")
    image = ROOT / "data/pages/67/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    steps = run_detect(
        image,
        env={"GUNPLA_PANEL_WEIGHTS": str(weights)},
    )
    assert len(steps) > 0
    for step in steps:
        assert 0 <= step["x"]
        assert 0 <= step["y"]
        assert step["x"] + step["w"] <= 1
        assert step["y"] + step["h"] <= 1
    for left, a in enumerate(steps):
        for b in steps[left + 1 :]:
            assert intersection_over_union(a, b) <= 0.7


def test_cli_stdout_is_pure_json(tmp_path: Path):
    weights = resolve_weights_for_tests()
    if weights is None:
        pytest.skip("no panel weights available")
    image = ROOT / "data/pages/67/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    yolo_home = tmp_path / "yolo-config"
    yolo_home.mkdir()
    result = subprocess.run(
        ["uv", "run", str(DETECT), str(image)],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=False,
        timeout=120,
        env={
            **os.environ,
            "GUNPLA_PANEL_WEIGHTS": str(weights),
            "YOLO_CONFIG_DIR": str(yolo_home),
        },
    )
    assert result.returncode == 0, result.stderr.decode()
    payload = json.loads(result.stdout.decode())
    assert isinstance(payload, list)
    assert len(payload) > 0