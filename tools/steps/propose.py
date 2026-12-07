# /// script
# requires-python = ">=3.12"
# dependencies = ["opencv-python-headless", "pytesseract", "numpy"]
# ///
"""Run the CV detector over manual pages and write label-format proposals."""

from __future__ import annotations

import argparse
import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

STEPS = Path(__file__).resolve().parent


def repo_root() -> Path:
    """Directory that contains ``tools/`` (never cwd or a worktrees parent)."""
    current = STEPS
    for _ in range(8):
        if (current / "tools").is_dir():
            return current
        current = current.parent
    raise RuntimeError(f"could not locate repo root from {STEPS}")


ROOT = repo_root()

if str(STEPS) not in sys.path:
    sys.path.insert(0, str(STEPS))


def _max_workers() -> int:
    return max(1, (os.cpu_count() or 2) - 2)


def _worker_init() -> None:
    os.environ.setdefault("OMP_THREAD_LIMIT", "1")
    import cv2

    cv2.setNumThreads(1)


def propose_kit(pages_dir: Path) -> list[dict]:
    """Detect panels on every page; rows are sorted by page."""
    from detect_steps import detect_steps

    pages = sorted(pages_dir.glob("*.png"), key=lambda path: int(path.stem))
    rows: list[dict] = []
    for page in pages:
        page_no = int(page.stem)
        for step in detect_steps(page):
            rows.append(
                {
                    "page_no": page_no,
                    "step_no": step["step_no"],
                    "x": step["x"],
                    "y": step["y"],
                    "w": step["w"],
                    "h": step["h"],
                }
            )
    return rows


def _write_kit(kit_id: str) -> tuple[str, int]:
    pages_dir = ROOT / "data/pages" / kit_id
    if not pages_dir.is_dir():
        raise FileNotFoundError(pages_dir)
    rows = propose_kit(pages_dir)
    out = ROOT / "data/proposals" / f"{kit_id}.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(rows, indent=2) + "\n")
    return kit_id, len(rows)


def main(argv: list[str] | None = None) -> None:
    _worker_init()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit_ids", nargs="+", help="manual kit id(s)")
    args = parser.parse_args(argv)
    kit_ids = [str(kit_id) for kit_id in args.kit_ids]
    if len(kit_ids) == 1:
        kit_id, count = _write_kit(kit_ids[0])
        print(f"{kit_id}: {count} proposals", flush=True)
        return
    with ProcessPoolExecutor(
        max_workers=_max_workers(), initializer=_worker_init
    ) as pool:
        for kit_id, count in pool.map(_write_kit, kit_ids):
            print(f"{kit_id}: {count} proposals", flush=True)


if __name__ == "__main__":
    main()