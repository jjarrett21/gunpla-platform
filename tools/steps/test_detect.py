"""Exercise the CLI used by the scraper."""

import json
import struct
import subprocess
import zlib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
DETECT = ROOT / "tools/steps/detect_steps.py"


def run_detect(image: Path) -> list[dict]:
    result = subprocess.run(
        ["uv", "run", str(DETECT), str(image)],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        timeout=15,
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
    assert numbers == sorted(set(numbers))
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
