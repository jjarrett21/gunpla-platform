"""Exercise the CLI used by the scraper."""

import json
import os
import shutil
import stat
import struct
import subprocess
import sys
import zlib
from pathlib import Path

import pytest
from eval import intersection_over_union, match_panels

ROOT = Path(__file__).resolve().parents[2]
DETECT = ROOT / "tools/steps/detect_steps.py"
FIXTURE_CV_67 = ROOT / "tools/steps/fixtures/cv_67_p2_p3.json"
RUNS_BEST = Path(
    "/Users/jamesjarrett/projects/gunpla-platform/tools/steps/runs/panel/weights/best.pt"
)
RUNS_LAST = Path(
    "/Users/jamesjarrett/projects/gunpla-platform/tools/steps/runs/panel/weights/last.pt"
)
DETECTOR_METADATA_KEYS = frozenset({"printed", "source"})


def without_detector_metadata(boxes: list[dict]) -> list[dict]:
    return [{k: v for k, v in box.items() if k not in DETECTOR_METADATA_KEYS} for box in boxes]


def resolve_weights_for_tests() -> Path | None:
    override = os.environ.get("GUNPLA_PANEL_WEIGHTS")
    if override:
        path = Path(override)
        return path if path.is_file() else None
    default = ROOT / "tools/steps/models/panel-yolo11s.pt"
    if default.is_file():
        return default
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
    steps = run_detect(
        image,
        env={"GUNPLA_PANEL_WEIGHTS": "/nonexistent/panel-yolo11s.pt"},
    )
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
        assert len(match_panels(expected, steps)) == len(expected)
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
    if not all((directory / f"{n}.png").is_file() for n in (2, 3)):
        pytest.skip(f"missing rendered pages in {directory}")
    if not FIXTURE_CV_67.is_file():
        pytest.skip(f"missing {FIXTURE_CV_67}")
    golden = json.loads(FIXTURE_CV_67.read_text())
    warm_cache = tmp_path / "warm-cache"
    warm_cache.mkdir()
    blocked = {
        "GUNPLA_PANEL_WEIGHTS": "/nonexistent/panel-yolo11s.pt",
        "TMPDIR": str(warm_cache),
    }

    cold_page2 = run_detect(directory / "2.png", env=blocked)
    warm_page3 = run_detect(directory / "3.png", env=blocked)
    warm_page2 = run_detect(directory / "2.png", env=blocked)
    assert without_detector_metadata(cold_page2) == golden["page2"]
    assert without_detector_metadata(warm_page3) == golden["page3"]
    assert without_detector_metadata(warm_page2) == golden["page2"]

    cold_page3_cache = tmp_path / "cold-page3-cache"
    cold_page3_cache.mkdir()
    cold_first = {
        "GUNPLA_PANEL_WEIGHTS": "/nonexistent/panel-yolo11s.pt",
        "TMPDIR": str(cold_page3_cache),
    }
    assert without_detector_metadata(run_detect(directory / "3.png", env=cold_first)) == golden["page3"]


def test_yolo_import_failure_falls_back_to_cv(tmp_path: Path):
    directory = ROOT / "data/pages/67"
    weights = resolve_weights_for_tests()
    if weights is None:
        pytest.skip("no panel weights available")
    if not (directory / "2.png").is_file():
        pytest.skip(f"missing {directory / '2.png'}")
    if not FIXTURE_CV_67.is_file():
        pytest.skip(f"missing {FIXTURE_CV_67}")
    golden = json.loads(FIXTURE_CV_67.read_text())
    stub = tmp_path / "import-stub"
    (stub / "ultralytics").mkdir(parents=True)
    (stub / "ultralytics" / "__init__.py").write_text(
        'raise ImportError("ultralytics blocked for test")\n'
    )
    env = {
        k: v
        for k, v in os.environ.items()
        if k != "YOLO_CONFIG_DIR"
    }
    env["PYTHONPATH"] = str(stub) + (
        os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else ""
    )
    env["GUNPLA_PANEL_WEIGHTS"] = str(weights)
    result = subprocess.run(
        ["uv", "run", str(DETECT), str(directory / "2.png")],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        timeout=60,
        env=env,
    )
    assert result.returncode == 0, result.stderr
    steps = json.loads(result.stdout)
    assert all(box["source"] == "cv" for box in steps)
    assert without_detector_metadata(steps) == golden["page2"]


def test_detect_imports_on_read_only_source(tmp_path: Path):
    directory = ROOT / "data/pages/67"
    if not (directory / "2.png").is_file():
        pytest.skip(f"missing {directory / '2.png'}")
    read_only = tmp_path / "steps-ro"
    shutil.copytree(
        ROOT / "tools/steps",
        read_only,
        ignore=shutil.ignore_patterns("__pycache__", "fixtures"),
    )
    for path in sorted(read_only.rglob("*"), reverse=True):
        if path.is_dir():
            path.chmod(stat.S_IREAD | stat.S_IEXEC)
        else:
            path.chmod(stat.S_IREAD)
    read_only.chmod(stat.S_IREAD | stat.S_IEXEC)
    yolo_home = tmp_path / "writable-yolo"
    yolo_home.mkdir()
    result = subprocess.run(
        ["uv", "run", str(read_only / "detect_steps.py"), str(directory / "2.png")],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        timeout=60,
        env={
            **os.environ,
            "GUNPLA_PANEL_WEIGHTS": "/nonexistent/panel-yolo11s.pt",
            "YOLO_CONFIG_DIR": str(yolo_home),
        },
    )
    assert result.returncode == 0, result.stderr
    json.loads(result.stdout)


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
    assert all(step["source"] == "yolo" for step in steps)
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

def test_mixed_printed_and_generated_numbers():
    from detect_steps import mark_printed, number_panels

    boxes = [
        {"step_no": 3, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2},
        {"x": 0.4, "y": 0.1, "w": 0.2, "h": 0.2},
        {"step_no": 4, "x": 0.7, "y": 0.1, "w": 0.2, "h": 0.2},
    ]
    mark_printed(boxes)
    number_panels(boxes, 0)
    assert boxes[0]["printed"] is True and boxes[0]["step_no"] == 3
    assert boxes[1]["printed"] is False and boxes[1]["step_no"] == 1
    assert boxes[2]["printed"] is True and boxes[2]["step_no"] == 4


def test_boxes_report_printed_and_source():
    image = ROOT / "data/pages/5545/7.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    steps = run_detect(image)
    for box in steps:
        assert isinstance(box["printed"], bool)
        assert box["source"] in {"yolo", "cv"}
    printed_boxes = [box for box in steps if 801 <= box["step_no"] <= 808]
    assert printed_boxes
    assert all(box["printed"] is True for box in printed_boxes)


def test_generated_numbers_not_printed():
    image = ROOT / "data/pages/67/2.png"
    if not image.is_file():
        pytest.skip(f"missing {image}")
    steps = run_detect(
        image,
        env={"GUNPLA_PANEL_WEIGHTS": "/nonexistent/x.pt"},
    )
    assert steps
    assert all(box["source"] == "cv" for box in steps)
    assert all(box["printed"] is False for box in steps)


def test_multiple_pages_print_one_json_line_each():
    pages = [ROOT / f"data/pages/67/{n}.png" for n in (1, 2, 3)]
    if not all(p.is_file() for p in pages):
        pytest.skip("missing rendered pages for kit 67")
    single = [run_detect(p) for p in pages]
    result = subprocess.run(
        ["uv", "run", str(DETECT), *map(str, pages)],
        cwd=ROOT, check=True, capture_output=True, text=True, timeout=180,
    )
    assert [json.loads(line) for line in result.stdout.splitlines()] == single
