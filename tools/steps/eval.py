"""Score the detector CLI against manually labeled assembly panels."""

import argparse
import json
import subprocess
from collections import defaultdict
from pathlib import Path
from time import perf_counter

DETECTOR = Path(__file__).with_name("detect_steps.py")


def intersection_over_union(a, b):
    width = min(a["x"] + a["w"], b["x"] + b["w"]) - max(a["x"], b["x"])
    height = min(a["y"] + a["h"], b["y"] + b["h"]) - max(a["y"], b["y"])
    intersection = max(0, width) * max(0, height)
    return intersection / (a["w"] * a["h"] + b["w"] * b["h"] - intersection)


def centered_in(detection, label):
    x = detection["x"] + detection["w"] / 2
    y = detection["y"] + detection["h"] / 2
    return (
        label["x"] <= x <= label["x"] + label["w"]
        and label["y"] <= y <= label["y"] + label["h"]
    )


def summarize(name, matched, expected, detected, overlaps, times):
    recall = len(matched) / expected if expected else 0
    precision = len(matched) / detected if detected else 0
    mean_iou = sum(overlaps) / len(overlaps) if overlaps else 0
    print(
        f"{name}: recall {len(matched)}/{expected} = {recall:.3f}, "
        f"precision {len(matched)}/{detected} = {precision:.3f}, "
        f"mean IoU {mean_iou:.3f}, "
        f"{sum(times) / len(times):.3f} s/page mean, {max(times):.3f} s max"
    )


def evaluate(labels_dir, pages_root):
    total_matched, total_overlaps, total_times = [], [], []
    total_expected = total_detected = 0
    files = sorted(labels_dir.glob("*.json"))
    if not files:
        raise ValueError(f"no label files found in {labels_dir}")
    for file in files:
        by_page = defaultdict(dict)
        for label in json.loads(file.read_text()):
            key = label["step_no"]
            page = by_page[label["page_no"]]
            if key in page:
                raise ValueError(f"duplicate label in {file.name}: {label}")
            page[key] = label

        directory = pages_root / file.stem
        pages = sorted(directory.glob("*.png"), key=lambda path: int(path.stem))
        available = {int(page.stem) for page in pages}
        if not pages or not set(by_page) <= available:
            raise ValueError(f"missing labeled pages in {directory}")
        matched, overlaps, times = [], [], []
        expected = detected = 0
        for page in pages:
            labels = by_page[int(page.stem)]
            start = perf_counter()
            output = subprocess.check_output(
                ["uv", "run", str(DETECTOR), str(page)], text=True
            )
            elapsed = perf_counter() - start
            steps = {step["step_no"]: step for step in json.loads(output)}
            hits = {
                n
                for n in steps.keys() & labels.keys()
                if centered_in(steps[n], labels[n])
            }
            matched.extend(hits)
            overlaps.extend(intersection_over_union(steps[n], labels[n]) for n in hits)
            times.append(elapsed)
            expected += len(labels)
            detected += len(steps)
            print(
                f"  {file.stem}/{page.stem}: {len(hits)}/{len(labels)} matched, "
                f"{elapsed:.3f} s, missed {sorted(labels.keys() - hits)}, "
                f"extra {sorted(steps.keys() - hits)}",
                flush=True,
            )
        summarize(file.stem, matched, expected, detected, overlaps, times)
        total_matched.extend(matched)
        total_overlaps.extend(overlaps)
        total_times.extend(times)
        total_expected += expected
        total_detected += detected
    summarize(
        "Overall",
        total_matched,
        total_expected,
        total_detected,
        total_overlaps,
        total_times,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("labels_dir", type=Path)
    parser.add_argument("pages_root", type=Path)
    args = parser.parse_args()
    evaluate(args.labels_dir, args.pages_root)
