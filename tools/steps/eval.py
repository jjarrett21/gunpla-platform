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


def match_panels(labels, detections):
    # Maximum one-to-one matching credits each labeled box and detection once.
    candidates = [
        [
            j
            for iou, j in sorted(
                (
                    (intersection_over_union(label, box), j)
                    for j, box in enumerate(detections)
                ),
                reverse=True,
            )
            if iou >= 0.5
        ]
        for label in labels
    ]
    owners = {}

    def assign(index, seen):
        for j in candidates[index]:
            if j in seen:
                continue
            seen.add(j)
            if j not in owners or assign(owners[j], seen):
                owners[j] = index
                return True
        return False

    for index in range(len(labels)):
        assign(index, set())
    return owners


def summarize(name, matched, expected, detected, times):
    recall = matched / expected if expected else 0
    precision = matched / detected if detected else 0
    print(
        f"{name}: panel recall {matched}/{expected} = {recall:.3f}, "
        f"precision {matched}/{detected} = {precision:.3f}, "
        f"{sum(times) / len(times):.3f} s/page mean, {max(times):.3f} s max"
    )


def evaluate(labels_dir, pages_root):
    total_times = []
    total_matched = total_expected = total_detected = 0
    files = sorted(labels_dir.glob("*.json"))
    if not files:
        raise ValueError(f"no label files found in {labels_dir}")
    for file in files:
        by_page = defaultdict(list)
        for label in json.loads(file.read_text()):
            by_page[label["page_no"]].append(label)

        directory = pages_root / file.stem
        pages = sorted(directory.glob("*.png"), key=lambda path: int(path.stem))
        available = {int(page.stem) for page in pages}
        if not pages or not set(by_page) <= available:
            raise ValueError(f"missing labeled pages in {directory}")
        times = []
        matched = expected = detected = 0
        for page in pages:
            labels = by_page[int(page.stem)]
            start = perf_counter()
            output = subprocess.check_output(
                ["uv", "run", str(DETECTOR), str(page)], text=True
            )
            elapsed = perf_counter() - start
            steps = json.loads(output)
            hits = match_panels(labels, steps)
            matched += len(hits)
            times.append(elapsed)
            expected += len(labels)
            detected += len(steps)
            print(
                f"  {file.stem}/{page.stem}: {len(hits)}/{len(labels)} matched, "
                f"{len(steps) - len(hits)} extra, {elapsed:.3f} s",
                flush=True,
            )
        summarize(file.stem, matched, expected, detected, times)
        total_matched += matched
        total_times.extend(times)
        total_expected += expected
        total_detected += detected
    summarize("Overall", total_matched, total_expected, total_detected, total_times)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("labels_dir", type=Path)
    parser.add_argument("pages_root", type=Path)
    args = parser.parse_args()
    evaluate(args.labels_dir, args.pages_root)
