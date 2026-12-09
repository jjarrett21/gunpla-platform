# /// script
# requires-python = ">=3.12"
# dependencies = ["opencv-python-headless", "pytesseract", "numpy", "ultralytics"]
# ///
"""Detect assembly panels in rendered Bandai manual pages."""

import argparse
import json
import os
import re
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
from tempfile import NamedTemporaryFile, TemporaryDirectory, gettempdir

import cv2
import numpy as np
import pytesseract
from PIL import Image

from yolo_panels import model_available, model_panels

STEPS_DIR = Path(__file__).resolve().parent
DEFAULT_PANEL_WEIGHTS = STEPS_DIR / "models" / "panel-yolo11s.pt"


def panel_weights_path() -> Path:
    override = os.environ.get("GUNPLA_PANEL_WEIGHTS")
    if override:
        return Path(override)
    return DEFAULT_PANEL_WEIGHTS


@dataclass(frozen=True)
class Badge:
    x: int
    y: int
    side: int
    inverted: bool
    score: float


def dark_badges(gray):
    height, width = gray.shape
    short = min(gray.shape)
    dark = (gray < 130).astype(np.uint8)
    light = (gray > 180).astype(np.uint8)
    integral = cv2.integral(light)

    def count(x1, y1, x2, y2):
        return integral[y2, x2] - integral[y1, x2] - integral[y2, x1] + integral[y1, x1]

    for side in range(max(12, round(short * 0.019)), round(short * 0.0265) + 1):
        # Find square dark borders even when they touch a panel rule.
        span = side - 4
        rows = cv2.boxFilter(
            dark, cv2.CV_16U, (span, 1), anchor=(0, 0), normalize=False
        )
        cols = cv2.boxFilter(
            dark, cv2.CV_16U, (1, span), anchor=(0, 0), normalize=False
        )
        h, w = height - side - 3, width - side - 3
        top = rows[:h, 2 : w + 2]
        bottom = rows[side - 1 : h + side - 1, 2 : w + 2]
        left = cols[2 : h + 2, :w]
        right = cols[2 : h + 2, side - 1 : w + side - 1]
        edge = span * 0.76
        ys, xs = np.nonzero(
            (top >= edge) & (bottom >= edge) & (left >= edge) & (right >= edge)
        )
        inside = count(xs + 2, ys + 2, xs + side - 2, ys + side - 2) / span**2
        outside = np.maximum(
            count(xs + 2, ys + side, xs + side - 2, ys + side + 3),
            count(xs + side, ys + 2, xs + side + 3, ys + side - 2),
        ) / (3 * span)
        keep = (inside > 0.07) & (inside < 0.80) & (outside > 0.35)
        for y, x, exposure in zip(ys[keep], xs[keep], outside[keep]):
            perimeter = (top[y, x] + bottom[y, x] + left[y, x] + right[y, x]) / (
                4 * span
            )
            yield Badge(
                int(x), int(y), side, True, float(exposure + perimeter + side / short)
            )


def white_badges(gray):
    short = min(gray.shape)
    contours, _ = cv2.findContours(
        cv2.inRange(gray, 185, 255),
        cv2.RETR_LIST,
        cv2.CHAIN_APPROX_SIMPLE,
    )
    for contour in contours:
        x, y, w, h = cv2.boundingRect(contour)
        if not (
            short * 0.020 <= min(w, h) <= max(w, h) <= short * 0.029
            and abs(w - h) <= max(w, h) * 0.13
        ):
            continue
        if cv2.contourArea(contour) < 0.70 * w * h:
            continue
        crop = gray[y : y + h, x : x + w]
        if 0.10 < np.mean(crop < 85) < 0.60:
            yield Badge(x, y, min(w, h), False, 2.1)


def panel_lines(gray):
    # Keep line runs individually so a rule survives contact with dark artwork.
    span = max(20, round(min(gray.shape) * 0.042))
    lines = []
    for source in (gray, gray.T):
        runs = []
        for threshold in (95, 155, 210):
            dark = cv2.inRange(source, 0, threshold)
            dark = cv2.morphologyEx(dark, cv2.MORPH_CLOSE, np.ones((1, 5), np.uint8))
            padded = np.pad(dark, ((0, 0), (1, 1)))
            rows, edges = np.nonzero(padded[:, :-1] != padded[:, 1:])
            lengths = edges[1::2] - edges[::2]
            long = lengths >= span
            runs.extend(zip(edges[::2][long], rows[::2][long], lengths[long]))
        ordered = np.array(runs, dtype=int).reshape(-1, 3)
        lines.append(ordered[np.argsort(ordered[:, 1])])
    return lines


def corner_rules(badge, lines):
    """Panel rules continue right and down from a badge's top-left corner."""
    x, y, s = badge.x, badge.y, badge.side
    nearby = []
    for (starts, positions, lengths), start, position in (
        (lines[0].T, x, y),
        (lines[1].T, y, x),
    ):
        tolerance = max(5, s // 5)
        first, last = np.searchsorted(
            positions, (position - tolerance, position + tolerance + 1)
        )
        ends = starts[first:last] + lengths[first:last]
        valid = (starts[first:last] <= start + s + tolerance) & (
            ends >= start + s * 1.8
        )
        nearby.append(ends[valid])
    return nearby


def find_badges(gray, lines):
    short = min(gray.shape)
    boxes = sorted(
        [*dark_badges(gray), *white_badges(gray)],
        key=lambda b: b.score,
        reverse=True,
    )
    kept = []
    for badge in boxes:
        tops, lefts = corner_rules(badge, lines)
        if not (len(tops) and len(lefts)):
            continue
        if any(
            abs(badge.x - old.x) < short * 0.011
            and abs(badge.y - old.y) < short * 0.011
            for old in kept
        ):
            continue
        kept.append(badge)
    return kept


def digit_image(crop, inverted):
    ink = cv2.inRange(crop, 150, 255) if inverted else cv2.inRange(crop, 0, 130)
    # Ignore border spill from a neighboring panel or the badge outline.
    count, labels, stats, _ = cv2.connectedComponentsWithStats(ink)
    h, w = crop.shape
    for index in range(1, count):
        x, y, cw, ch, area = stats[index]
        if area < 4 or cw >= w * 0.95 or ch >= h * 0.95:
            ink[labels == index] = 0
    bounds = cv2.findNonZero(ink)
    if bounds is None:
        return None
    x, y, w, h = cv2.boundingRect(bounds)
    return 255 - ink[y : y + h, x : x + w]


def read_numbers(images):
    """Run one Tesseract process for a column of independent number crops."""
    cell_height, cell_width = 84, 140
    indexed = [(i, crop) for i, crop in enumerate(images) if crop is not None]
    if not indexed:
        return {}
    # Tesseract limits the height of a single image to about 32k pixels.
    if len(indexed) > 300:
        split = indexed[300][0]
        return read_numbers(images[:split]) | {
            i + split: reading for i, reading in read_numbers(images[split:]).items()
        }
    sheet = np.full((cell_height * len(indexed), cell_width), 255, dtype=np.uint8)
    for row, (_, crop) in enumerate(indexed):
        h, w = crop.shape
        scale = min(45 / h, (cell_width - 24) / w)
        glyphs = cv2.resize(
            crop, None, fx=scale, fy=scale, interpolation=cv2.INTER_CUBIC
        )
        h, w = glyphs.shape
        y = row * cell_height + (cell_height - h) // 2
        sheet[y : y + h, 12 : 12 + w] = glyphs
    words = pytesseract.image_to_data(
        sheet,
        config="--psm 6 -c tessedit_char_whitelist=0123456789",
        output_type=pytesseract.Output.DICT,
    )
    result = {}
    for i, word in enumerate(words["text"]):
        if not word.isascii() or not word.isdecimal():
            continue
        row = (words["top"][i] + words["height"][i] // 2) // cell_height
        index = indexed[row][0]
        confidence = max(0, words["conf"][i]) / 100
        previous, previous_confidence = result.get(index, ("", confidence))
        result[index] = previous + word, min(previous_confidence, confidence)
    return {
        index: (int(number), confidence)
        for index, (number, confidence) in result.items()
    }


def read_isolated(images, psm, glyph_height=30):
    """Batch difficult crops as separate TIFF pages to avoid line grouping."""
    indices = []
    tiles = []
    for index, crop in enumerate(images):
        if crop is None:
            continue
        scale = glyph_height / crop.shape[0]
        crop = cv2.resize(crop, None, fx=scale, fy=scale, interpolation=cv2.INTER_CUBIC)
        padded = cv2.copyMakeBorder(
            crop, 14, 14, 14, 14, cv2.BORDER_CONSTANT, value=255
        )
        tiles.append(Image.fromarray(padded))
        indices.append(index)
    if not tiles:
        return {}
    with TemporaryDirectory() as directory:
        path = Path(directory) / "digits.tiff"
        tiles[0].save(path, save_all=True, append_images=tiles[1:], dpi=(300, 300))
        words = pytesseract.image_to_data(
            str(path),
            config=f"--psm {psm} -c tessedit_char_whitelist=0123456789",
            output_type=pytesseract.Output.DICT,
        )
    return {
        indices[page - 1]: (int(word), max(0, confidence) / 100)
        for word, page, confidence in zip(
            words["text"], words["page_num"], words["conf"]
        )
        if word.isascii() and word.isdecimal()
    }


def suffix_image(gray, badge):
    # A suffix is framed by two narrow angle brackets just below the badge.
    x, y, s = badge.x, badge.y, badge.side
    if not badge.inverted or x < 4:
        return None
    tab = gray[y + s - 4 : y + s + round(s * 0.72), x - 4 : x + s + 4]
    if tab.shape != (4 + round(s * 0.72), s + 8):
        return None
    ink = cv2.inRange(tab, 0, 145)
    _, labels, stats, _ = cv2.connectedComponentsWithStats(ink)
    glyphs = sorted(
        (gx, gy, w, h, index)
        for index, (gx, gy, w, h, area) in enumerate(stats[1:], 1)
        if 3 <= gy <= s * 0.30 and s * 0.25 <= h <= s * 0.47 and area >= 8
    )
    if not 3 <= len(glyphs) <= 4:
        return None
    left, *digits, right = glyphs
    if not (
        left[0] <= s * 0.30
        and right[0] >= s * 0.64
        and left[2] <= s * 0.25
        and right[2] <= s * 0.25
    ):
        return None
    if max(g[1] + g[3] for g in glyphs) - min(g[1] for g in glyphs) > s * 0.5:
        return None
    x1, x2 = digits[0][0], digits[-1][0] + digits[-1][2]
    y1 = min(g[1] for g in digits)
    y2 = max(g[1] + g[3] for g in digits)
    inside = labels[y1:y2, x1:x2]
    return np.where(np.isin(inside, [g[4] for g in digits]), 0, 255).astype(np.uint8)


# Block display digits can be ambiguous to a text OCR model (especially 2 and 7).
# Compare their filled strokes on a coarse grid, independently of the manual.
BLOCK_DIGITS = [
    np.array([[c == "#" for c in row] for row in digit], np.float32)
    for digit in (
        ["#####", "##.##", "##.##", "##.##", "##.##", "##.##", "#####"],
        ["###", ".##", ".##", ".##", ".##", ".##", ".##"],
        ["#####", "#..##", "...##", "..###", ".###.", "###..", "#####"],
        ["#####", "##.##", "...##", ".####", "...##", "##.##", "#####"],
        ["##.##", "##.##", "##.##", "#####", "...##", "...##", "...##"],
        ["#####", "##...", "##...", "#####", "...##", "##.##", "#####"],
        ["####.", "##...", "##...", "#####", "##.##", "##.##", "#####"],
        ["#####", "##.##", "...##", "...##", "..##.", ".##..", "##..."],
        ["#####", "##.##", "##.##", "#####", "##.##", "##.##", "#####"],
        ["#####", "##.##", "##.##", "#####", "...##", "...##", ".####"],
    )
]


def glyph_images(crop):
    if crop is None:
        return []
    columns = (crop < 128).any(axis=0)
    edges = np.flatnonzero(np.diff(np.r_[False, columns, False]))
    glyphs = []
    for left, right in zip(edges[::2], edges[1::2]):
        image = crop[:, left:right]
        x, y, w, h = cv2.boundingRect(255 - image)
        if h >= crop.shape[0] * 0.80 and w >= 3:
            glyphs.append(image[y : y + h, x : x + w])
    return glyphs


def read_block_number(glyphs, side):
    if not 1 <= len(glyphs) <= 3:
        return None
    digits = []
    scores = []
    for image in glyphs:
        height, width = image.shape
        if not side * 0.44 <= height <= side * 0.64:
            return None
        ink = (image < 128).astype(np.uint8)
        contours, hierarchy = cv2.findContours(
            ink, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE
        )
        holes = [
            cv2.boundingRect(c)
            for c, info in zip(contours, hierarchy[0])
            if info[3] >= 0 and cv2.contourArea(c) >= width * height * 0.025
        ]
        if len(holes) == 2:
            options = (8,)
        elif len(holes) == 1:
            _, y, _, h = holes[0]
            center = (y + h / 2) / height
            options = (9,) if center < 0.43 else (6,) if center > 0.57 else (0,)
        else:
            options = (1, 2, 3, 4, 5, 7)
        errors = {
            n: np.mean(
                abs(
                    cv2.resize(
                        ink.astype(np.float32),
                        (BLOCK_DIGITS[n].shape[1], 7),
                        interpolation=cv2.INTER_AREA,
                    )
                    - BLOCK_DIGITS[n]
                )
            )
            + abs(width / height - (0.43 if n == 1 else 0.75)) * 0.4
            for n in options
        }
        best = min(errors, key=errors.get)
        if errors[best] > 0.28:
            return None
        digits.append(str(best))
        scores.append(1 - errors[best])
    return int("".join(digits)), float(min(scores))


def region(badge, badges, lines, shape):
    """Clip a step at the nearest connected panel rules or neighboring badge."""
    height, width = shape
    x, y, s = badge.x, badge.y, badge.side
    tops, lefts = corner_rules(badge, lines)
    slop = max(6, s // 4)
    top_end = int(np.max(tops))
    left_end = int(np.max(lefts))
    bounds = []
    for (starts, positions, lengths), start, position, far, end in (
        (lines[1].T, y, x, left_end, top_end),
        (lines[0].T, x, y, top_end, left_end),
    ):
        valid = (
            (positions > position + 2 * s)
            & (positions <= end + slop)
            & (starts <= start + slop)
            & (starts + lengths >= far - slop)
        )
        bounds.append(int(np.min(positions[valid], initial=end)))
    right, bottom = bounds
    for other in badges:
        if x + 2 * s < other.x < right and abs(other.y - y) < slop:
            right = other.x
        if y + 2 * s < other.y < bottom and abs(other.x - x) < slop:
            bottom = other.y

    # The rule at a step's top can continue past the right edge of its panel.
    # Check whether a shorter vertical rule connects the top and bottom.
    starts, positions, lengths = lines[1].T
    connected = (
        (positions > x + 3 * s)
        & (positions < right)
        & (starts <= y + slop)
        & (starts + lengths >= bottom - slop)
    )
    right = int(np.min(positions[connected], initial=right))

    if not badge.inverted:
        # A chapter badge may sit on a small dark title cell within a foldout.
        # Continue to the enclosing column if a rule ends at that title cell.
        if right - x < max(4 * s, height * 0.15):
            column_end = (positions > x + max(4 * s, height * 0.15)) & (
                lengths >= height * 0.88
            )
            right = int(np.min(positions[column_end], initial=width))
        starts, positions, lengths = lines[0].T
        across = (
            (positions >= y + max(3 * s, height * 0.15))
            & (starts <= x + slop)
            & (starts + lengths >= right - slop)
        )
        if bottom - y < max(4 * s, height * 0.15):
            bottom = int(np.min(positions[across], initial=height))

    return x, y, min(right, width), min(bottom, height)


def numbered_panels(gray):
    height, width = gray.shape
    lines = panel_lines(gray)
    badges = find_badges(gray, lines)
    crops = [
        digit_image(gray[b.y : b.y + b.side, b.x : b.x + b.side], b.inverted)
        for b in badges
    ]
    glyphs = [glyph_images(crop) for crop in crops]
    block_numbers = {
        i: match
        for i, (badge, digits) in enumerate(zip(badges, glyphs))
        if badge.inverted and (match := read_block_number(digits, badge.side))
    }
    majors = read_numbers(
        [None if i in block_numbers else crop for i, crop in enumerate(crops)]
    )
    majors.update(block_numbers)

    # If OCR dropped a leading digit, retry the separated glyphs.
    retry = {
        i: digits
        for i, digits in enumerate(glyphs)
        if 1 <= len(digits) <= 3
        and i not in block_numbers
        and (i not in majors or len(str(majors[i][0])) != len(digits))
    }
    isolated = read_isolated(
        [glyph for digits in retry.values() for glyph in digits], 7, 44
    )
    offset = 0
    for index, digits in retry.items():
        readings = [isolated.get(j) for j in range(offset, offset + len(digits))]
        offset += len(digits)
        if all(reading is not None and 0 <= reading[0] <= 9 for reading in readings):
            number = int("".join(str(reading[0]) for reading in readings))
            majors[index] = number, min(reading[1] for reading in readings)

    tabs = [suffix_image(gray, badge) for badge in badges]
    suffixes = read_numbers(tabs)
    for mode, glyph_height in ((7, 22), (7, 30), (8, 30)):
        uncertain = [
            crop if suffixes.get(i, (0, 0))[1] < 0.76 else None
            for i, crop in enumerate(tabs)
        ]
        for index, reading in read_isolated(uncertain, mode, glyph_height).items():
            if (
                len(str(reading[0])) == len(glyph_images(tabs[index]))
                and reading[1] > suffixes.get(index, (0, -1))[1]
            ):
                suffixes[index] = reading

    subdivided = {major for i, (major, _) in majors.items() if i in suffixes}
    recognized = {}
    for index, (major, confidence) in majors.items():
        if not 0 < major < 1000:
            continue
        badge = badges[index]
        suffix, suffix_confidence = suffixes.get(index, (0, confidence))
        if not suffix and major in subdivided:
            continue
        step_no = major * 100 + suffix if 0 < suffix < 100 else major
        confidence = min(confidence, suffix_confidence)
        # An enclosed white contour provides more shape evidence than four
        # near-dark edges in a dark illustration.
        strength = confidence + (
            0.30 if not badge.inverted else 0.12 if index in block_numbers else 0
        )
        old = recognized.get(step_no)
        if old is None or strength > old[2]:
            recognized[step_no] = (badge, confidence, strength)
    selected = [badge for badge, _, _ in recognized.values()]
    steps = []
    for step_no, (badge, confidence, _) in sorted(recognized.items()):
        x, y, right, bottom = region(badge, selected, lines, gray.shape)
        if min(right - x, bottom - y) < badge.side * 2.5:
            continue
        steps.append(
            {
                "step_no": step_no,
                "x": x / width,
                "y": y / height,
                "w": (right - x) / width,
                "h": (bottom - y) / height,
                "confidence": confidence,
            }
        )
    return steps


def border_panels(gray):
    """Extract rectangular cells from horizontal and vertical rules."""
    short = min(gray.shape)
    if short > 1200:
        gray = cv2.resize(
            gray, None, fx=1200 / short, fy=1200 / short, interpolation=cv2.INTER_AREA
        )
    height, width = gray.shape
    short = min(gray.shape)
    panels = []
    segments, _, _, _ = cv2.createLineSegmentDetector(
        cv2.LSD_REFINE_STD, scale=0.9, quant=1.0
    ).detect(gray)
    if segments is None:
        return []
    for minimum, extension in ((0.062, 0.012), (0.036, 0.023), (0.050, 0.028)):
        rules = np.zeros_like(gray)
        for x1, y1, x2, y2 in segments.reshape(-1, 4):
            dx, dy = abs(x2 - x1), abs(y2 - y1)
            gap = short * extension
            if dx >= short * minimum and dy < dx * 0.021:
                y = round((y1 + y2) / 2)
                cv2.line(
                    rules,
                    (round(min(x1, x2) - gap), y),
                    (round(max(x1, x2) + gap), y),
                    255,
                    3,
                )
            if dy >= short * minimum and dx < dy * 0.021:
                x = round((x1 + x2) / 2)
                cv2.line(
                    rules,
                    (x, round(min(y1, y2) - gap)),
                    (x, round(max(y1, y2) + gap)),
                    255,
                    3,
                )
        contours, hierarchy = cv2.findContours(
            rules, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE
        )
        if hierarchy is None:
            continue
        for contour, info in zip(contours, hierarchy[0]):
            if info[3] < 0:
                continue
            x, y, w, h = cv2.boundingRect(contour)
            if min(w, h) < short * 0.046 or w * h < short**2 * 0.009:
                continue
            if cv2.contourArea(contour) < w * h * 0.80:
                continue
            if x == 0 or y == 0 or x + w == width or y + h == height:
                continue
            crop = gray[y : y + h, x : x + w]
            if not 0.025 < np.mean(crop < 175) < 0.58:
                continue
            box = {
                "x": x / width,
                "y": y / height,
                "w": w / width,
                "h": h / height,
                "confidence": 0.65,
            }
            if all(box_iou(box, old) < 0.75 for old in panels):
                panels.append(box)
    # A looser connection can resolve the dividers inside a closed outer box.
    panels.sort(key=lambda box: box["w"] * box["h"])
    selected = []
    for box in panels:
        area = box["w"] * box["h"]
        inside = [old for old in selected if overlap(box, old) >= 0.88]
        covered = sum(old["w"] * old["h"] for old in inside)
        if covered > area * 0.72:
            continue
        selected = [old for old in selected if old not in inside]
        selected.append(box)
    panels = []
    for box in reversed(selected):
        if all(overlap(box, old) < 0.32 for old in panels):
            panels.append(box)
    return panels


def box_iou(a, b):
    area_a, area_b = a["w"] * a["h"], b["w"] * b["h"]
    intersection = overlap(a, b) * min(area_a, area_b)
    return intersection / (area_a + area_b - intersection)


def overlap(a, b):
    """Fraction of the smaller box covered by their intersection."""
    w = max(0, min(a["x"] + a["w"], b["x"] + b["w"]) - max(a["x"], b["x"]))
    h = max(0, min(a["y"] + a["h"], b["y"] + b["h"]) - max(a["y"], b["y"]))
    return w * h / min(a["w"] * a["h"], b["w"] * b["h"])


def page_text(gray):
    """Read captions and isolated labels in a single sparse OCR pass."""
    height, width = gray.shape
    scale = min(1, 1150 / height, 3900 / width)
    image = cv2.resize(gray, None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
    try:
        data = pytesseract.image_to_data(
            image,
            config="--psm 11 -c thresholding_method=2",
            output_type=pytesseract.Output.DICT,
            timeout=3.5,
        )
    except RuntimeError:
        return {}
    lines = {}
    for i, word in enumerate(data["text"]):
        if not word.strip():
            continue
        key = (data["block_num"][i], data["par_num"][i], data["line_num"][i])
        x = (data["left"][i] + data["width"][i] / 2) / image.shape[1]
        y = (data["top"][i] + data["height"][i] / 2) / image.shape[0]
        h = data["height"][i] / image.shape[0]
        lines.setdefault(key, []).append((x, y, h, word.lower()))
    return lines


def ignored_panels(lines, panels, has_numbered_layout):
    captions = []
    for words in lines.values():
        first_x, y, _, _ = words[0]
        text = " ".join(word for _, _, _, word in words)
        if re.search(
            r"markings? (locations?|guide)|^markings?$|color guide|realistic decals?",
            text,
        ):
            captions.append((first_x, y, "marking"))
        elif re.search(r"parts? list|water-based paint|parts are not needed", text):
            captions.append((first_x, y, "parts"))
        elif re.search(r"nippers to trim|modeling [nr]ippers", text):
            captions.append((first_x, y, "prep"))
        elif re.search(
            r"warning|caution|choking hazard|notes on assembly|avoid suffocation|"
            r"following instructions before use|soft material|"
            r"moving the .{2,18}(arm|leg)|check the part numbers|^move this part",
            text,
        ):
            captions.append((first_x, y, "notice"))
        elif re.search(
            r"^painting|for painting|customize (plans?|examples?)|^how to apply", text
        ):
            captions.append((first_x, y, "marking"))
        elif re.search(r"\((?:ps|pe|abs|pp)\)", text):
            captions.append((first_x, y, "runner"))

    if not has_numbered_layout and any(
        kind == "marking" and (y < 0.13 or len(panels) == 1) for _, y, kind in captions
    ):
        return panels

    runner_blocks = [
        box
        for box in panels
        if sum(
            kind == "runner"
            and box["x"] <= x <= box["x"] + box["w"]
            and box["y"] <= y <= box["y"] + box["h"]
            for x, y, kind in captions
        )
        >= 3
    ]
    prep = [
        box
        for box in panels
        if any(
            kind == "prep"
            and box["x"] <= x <= box["x"] + box["w"]
            and box["y"] <= y <= box["y"] + box["h"]
            for x, y, kind in captions
        )
    ]
    ignored = []
    for box in panels:
        x, y, w, h = (box[key] for key in ("x", "y", "w", "h"))
        near = [
            kind
            for cx, cy, kind in captions
            if x - 0.008 <= cx <= x + w and y - 0.025 <= cy <= y + h
        ]
        heading = [
            kind
            for cx, cy, kind in captions
            if x - 0.008 <= cx <= x + w and y - 0.025 <= cy <= y + h * 0.44
        ]
        above_parts = any(
            runner["x"] - 0.018 <= x
            and x + w <= runner["x"] + runner["w"] + 0.018
            and y + h <= runner["y"] + 0.018
            for runner in runner_blocks
        )
        same_prep_row = any(
            abs(y - other["y"]) < 0.015 and abs(h - other["h"]) < 0.025
            for other in prep
        )
        if (
            above_parts
            or same_prep_row
            or any(kind != "runner" for kind in heading)
            or near.count("runner") >= 2
            or near.count("notice") >= 2
        ):
            ignored.append(box)
    return ignored


def reading_order(boxes):
    """Read separated columns first, then align neighboring panels by row."""
    columns = []
    for box in sorted(boxes, key=lambda b: b["x"]):
        if not columns or box["x"] >= columns[-1][0] - 0.006:
            columns.append((box["x"] + box["w"], [box]))
        else:
            edge, column = columns[-1]
            column.append(box)
            columns[-1] = (max(edge, box["x"] + box["w"]), column)
    steps = []
    for _, column in columns:
        rows = []
        for box in sorted(column, key=lambda b: b["y"]):
            if not rows or box["y"] - rows[-1][0] > 0.014:
                rows.append((box["y"], [box]))
            else:
                rows[-1][1].append(box)
        for _, row in rows:
            steps.extend(sorted(row, key=lambda box: box["x"]))
    return steps


def read_corner_numbers(lines, panels):
    """Read larger printed corner labels outside the square badge styles."""
    used = {box["step_no"] for box in panels if "step_no" in box}
    for box in panels:
        if "step_no" in box:
            continue
        x, y, w, h = (box[key] for key in ("x", "y", "w", "h"))
        for words in lines.values():
            cx, cy, size, word = words[0]
            if not (
                x - 0.010 <= cx <= x + w * 0.22 and y - 0.012 <= cy <= y + h * 0.20
            ):
                continue
            match = re.fullmatch(r"([0-9]{1,3})(?:[-–]([0-9]{1,2}))?", word)
            if not match or size < 0.014:
                continue
            major, suffix = match.groups()
            number = int(major) * 100 + int(suffix) if suffix else int(major)
            if number > 0 and number not in used:
                box["step_no"] = number
                used.add(number)
                break


def adjacent(a, b):
    same_row = abs(a["y"] - b["y"]) < 0.018 and abs(a["h"] - b["h"]) < 0.055
    same_column = abs(a["x"] - b["x"]) < 0.014 and abs(a["w"] - b["w"]) < 0.035
    return (
        same_row
        and min(abs(a["x"] + a["w"] - b["x"]), abs(b["x"] + b["w"] - a["x"])) < 0.025
        or same_column
        and min(abs(a["y"] + a["h"] - b["y"]), abs(b["y"] + b["h"] - a["y"])) < 0.035
    )


def find_panels(image_path):
    gray = cv2.imread(str(image_path), cv2.IMREAD_GRAYSCALE)
    if gray is None:
        raise ValueError(f"could not read image: {image_path}")
    if min(gray.shape) < 100:
        return []
    scale = min(1, 2000 / min(gray.shape), 5500 / max(gray.shape))
    local = cv2.resize(gray, None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
    numbered = numbered_panels(local)
    borders = border_panels(local)
    reliable = [box for box in numbered if box["confidence"] >= 0.45]
    numbers = {box["step_no"] for box in reliable}
    consecutive = any(
        all(n + offset in numbers for offset in range(5)) for n in numbers
    )
    majors = [n // 100 for n in numbers if n >= 100]
    if consecutive or len(majors) >= 3 or len(reliable) >= 12:
        if len(majors) >= 3 and not consecutive:
            numbered = [
                box
                for box in numbered
                if box["step_no"] >= 100
                or min(majors) <= box["step_no"] <= max(majors) + 1
            ]
        additions = [
            box
            for box in borders
            if all(overlap(box, old) < 0.15 for old in numbered)
            and sum(adjacent(box, old) for old in numbered) >= 2
        ]
        if additions:
            lines = page_text(local)
            rejected = ignored_panels(lines, additions, True)
            additions = [box for box in additions if box not in rejected]
            read_corner_numbers(lines, numbered + additions)
            numbered.extend(additions)
        if consecutive and not additions and all(n < 100 for n in numbers):
            return sorted(numbered, key=lambda box: box["step_no"])
        return reading_order(numbered)

    if not borders and not reliable:
        return []
    lines = page_text(local)
    rejected = ignored_panels(lines, borders + reliable, len(reliable) >= 3)
    borders = [box for box in borders if box not in rejected]
    for badge in reliable:
        if badge in rejected:
            continue
        # In foldouts the badge may be in a section tab beside the action cell.
        candidates = [
            box
            for box in borders
            if "step_no" not in box
            and abs(box["y"] - badge["y"]) < 0.028
            and box["x"] - badge["x"] < 0.08
            and badge["x"] < box["x"] + box["w"]
            and overlap(box, badge) >= 0.22
        ]
        if candidates:
            box = min(candidates, key=lambda b: abs(b["x"] - badge["x"]))
            box["step_no"] = badge["step_no"]
        elif len(reliable) >= 3 and all(overlap(badge, box) < 0.5 for box in borders):
            borders.append(badge)
    read_corner_numbers(lines, borders)
    return reading_order(borders)


def number_panels(steps, last):
    printed = {box["step_no"] for box in steps if "step_no" in box}
    for box in steps:
        if "step_no" in box:
            continue
        last += 1
        while last in printed:
            last += 1
        box["step_no"] = last
    return last


def _scaled_gray(image_path: Path):
    gray = cv2.imread(str(image_path), cv2.IMREAD_GRAYSCALE)
    if gray is None:
        raise ValueError(f"could not read image: {image_path}")
    if min(gray.shape) < 100:
        return None, None
    scale = min(1, 2000 / min(gray.shape), 5500 / max(gray.shape))
    local = cv2.resize(gray, None, fx=scale, fy=scale, interpolation=cv2.INTER_AREA)
    return gray, local


def cv_numbered_refs(local) -> list[dict]:
    """Badge-OCR panels with printed step numbers, for YOLO step_no transfer."""
    numbered = numbered_panels(local)
    return [
        box
        for box in numbered
        if "step_no" in box and box.get("confidence", 0) >= 0.45
    ]


def _tag_source(boxes: list[dict], source: str) -> list[dict]:
    for box in boxes:
        box["source"] = source
    return boxes


def mark_printed(steps: list[dict]) -> None:
    for box in steps:
        box["printed"] = "step_no" in box


def transfer_step_numbers(model_boxes: list[dict], cv_refs: list[dict]) -> None:
    candidates: list[tuple[float, int, int]] = []
    for index, box in enumerate(model_boxes):
        for ref in cv_refs:
            iou = box_iou(box, ref)
            if iou >= 0.5:
                candidates.append((iou, index, ref["step_no"]))
    candidates.sort(reverse=True)
    used_boxes: set[int] = set()
    used_numbers: set[int] = set()
    for iou, index, step_no in candidates:
        if index in used_boxes or step_no in used_numbers:
            continue
        model_boxes[index]["step_no"] = step_no
        used_boxes.add(index)
        used_numbers.add(step_no)


def find_panels_with_model(page: Path) -> list[dict]:
    weights = panel_weights_path()
    if not weights.is_file():
        return _tag_source(find_panels(page), "cv")
    _, local = _scaled_gray(page)
    if local is None:
        return []
    cv_refs = cv_numbered_refs(local)
    model_boxes = model_panels(page, weights)
    if model_boxes is None:
        return _tag_source(find_panels(page), "cv")
    # Zero model boxes is valid (covers, parts lists); do not fall back to CV.
    transfer_step_numbers(model_boxes, cv_refs)
    if any("step_no" not in box for box in model_boxes):
        read_corner_numbers(page_text(local), model_boxes)
    return _tag_source(model_boxes, "yolo")


def detector_version_material(page_parent: Path) -> bytes:
    material = Path(__file__).read_bytes() + os.fsencode(page_parent)
    material += (STEPS_DIR / "yolo_panels.py").read_bytes()
    weights = panel_weights_path()
    # Key on the detector that will actually run, so CV and YOLO prefixes never mix.
    if model_available(weights):
        stat = weights.stat()
        material += (
            f"{weights.resolve()}:{stat.st_size}:{stat.st_mtime_ns}".encode()
        )
    return material


def detect_steps(image_path: str | Path) -> list[dict]:
    """Read a rendered page and carry generated numbering across its siblings."""
    os.environ.setdefault("OMP_THREAD_LIMIT", "1")
    page = Path(image_path).resolve()
    steps = find_panels_with_model(page)
    if not page.stem.isdecimal():
        mark_printed(steps)
        number_panels(steps, 0)
        return steps
    needs_offset = any("step_no" not in box for box in steps)

    earlier = sorted(
        (
            path
            for path in page.parent.glob(f"*{page.suffix}")
            if path.stem.isdecimal() and int(path.stem) < int(page.stem)
        ),
        key=lambda path: int(path.stem),
    )
    # The scraper starts a fresh process per page. Cache only the prefix counts,
    # keyed by the detector version and the metadata for each preceding image.
    version = sha256(detector_version_material(page.parent)).hexdigest()
    cache = Path(gettempdir()) / f"gunpla-panels-{version}.json"
    try:
        previous = json.loads(cache.read_text())
    except (OSError, ValueError):
        previous = []
    if not isinstance(previous, list):
        previous = []
    prefix = []
    last = 0
    for path in [*earlier, page]:
        stat = path.stat()
        identity = [path.name, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns]
        i = len(prefix)
        if path == page:
            mark_printed(steps)
            last = number_panels(steps, last)
        elif i < len(previous) and previous[i][:4] == identity:
            last = previous[i][4]
        elif not needs_offset:
            mark_printed(steps)
            return steps
        else:
            previous = []
            last = number_panels(find_panels_with_model(path), last)
        prefix.append([*identity, last])
    if prefix == previous[: len(prefix)]:
        return steps
    try:
        with NamedTemporaryFile(mode="w", dir=cache.parent, delete=False) as output:
            temp = Path(output.name)
            json.dump(prefix, output)
        try:
            temp.replace(cache)
        finally:
            temp.unlink(missing_ok=True)
    except OSError:
        pass  # A missing cache only costs time on the next call.
    return steps


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    # Several pages in one call print one JSON line each, so the model loads once per kit.
    parser.add_argument("pages", nargs="+")
    args = parser.parse_args()
    cv2.setNumThreads(1)
    try:
        for page in args.pages:
            print(json.dumps(detect_steps(page)), flush=True)
    except ValueError as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
