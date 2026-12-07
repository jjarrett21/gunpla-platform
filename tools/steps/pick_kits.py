# /// script
# requires-python = ">=3.12"
# dependencies = ["psycopg[binary]"]
# ///
"""Pick stratified training and held-out manuals from the local catalog."""

from __future__ import annotations

import argparse
import random
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KITS_DIR = Path(__file__).resolve().parent / "kits"

EXISTING_LABELED = {4921, 5019, 5545, 67, 69, 1059, 2678, 977}

TRAIN_QUOTAS: dict[tuple[str, str], int] = {
    ("HG", "pre-2010"): 3,
    ("HG", "2010-2017"): 3,
    ("HG", "2018+"): 3,
    ("MG", "pre-2010"): 2,
    ("MG", "2010-2017"): 2,
    ("MG", "2018+"): 2,
    ("RG", "2010-2017"): 2,
    ("RG", "2018+"): 2,
    ("PG", "*"): 3,
    ("EG", "*"): 2,
    ("SD", "*"): 2,
    ("RE/100", "*"): 2,
    ("other", "*"): 2,
}

HELDOUT_QUOTAS: dict[tuple[str, str], int] = {
    ("HG", "*"): 1,
    ("MG", "*"): 1,
    ("SD", "*"): 1,
    ("*", "pre-2010"): 1,
}

WILDCARD = "*"
ERAS = ("pre-2010", "2010-2017", "2018+", "unknown")


def _as_date(release_date: date | str | None) -> date | None:
    if release_date is None or isinstance(release_date, date):
        return release_date
    text = release_date.strip()
    if len(text) == 7 and text[4] == "-":
        return date(int(text[:4]), int(text[5:7]), 1)
    return date.fromisoformat(text)


def era(release_date: date | str | None) -> str:
    release_date = _as_date(release_date)
    if release_date is None:
        return "unknown"
    if release_date < date(2010, 1, 1):
        return "pre-2010"
    if release_date < date(2018, 1, 1):
        return "2010-2017"
    return "2018+"


def normalize_grade(grade: str | None, name_en: str | None) -> str:
    if grade in ("SD", "MGSD"):
        return "SD"
    if grade == "MGEX":
        return "MG"
    if grade is None:
        if name_en and "ENTRY GRADE" in name_en.upper():
            return "EG"
        return "other"
    if grade in {"HG", "MG", "RG", "PG", "EG", "SD", "RE/100"}:
        return grade
    return "other"


def stratum(
    grade: str | None,
    name_en: str | None,
    release_date: date | str | None,
) -> tuple[str, str]:
    return normalize_grade(grade, name_en), era(release_date)


def _row_stratum(row: dict) -> tuple[str, str]:
    return stratum(row.get("grade"), row.get("name_en"), row.get("release_date"))


def _candidates(
    rows: list[dict],
    grade_key: str,
    era_key: str,
    exclude: set[int],
    picked: set[int],
    need: int,
) -> list[dict]:
    blocked = exclude | picked
    out: list[dict] = []

    def matches(row: dict) -> bool:
        if row["id"] in blocked:
            return False
        g, e = _row_stratum(row)
        grade_ok = grade_key == WILDCARD or g == grade_key
        era_ok = era_key == WILDCARD or e == era_key
        return grade_ok and era_ok

    for row in rows:
        if matches(row):
            out.append(row)

    if era_key != WILDCARD and len(out) < need:
        fallback: list[dict] = []
        for row in rows:
            if row["id"] in blocked:
                continue
            g, e = _row_stratum(row)
            if grade_key != WILDCARD and g != grade_key:
                continue
            if e == era_key:
                continue
            fallback.append(row)
        seen = {r["id"] for r in out}
        for row in fallback:
            if row["id"] not in seen:
                out.append(row)
                seen.add(row["id"])
    return out


def pick(
    rows: list[dict],
    quotas: dict[tuple[str, str], int],
    exclude: set[int],
    seed: int = 7,
) -> list[int]:
    rng = random.Random(seed)
    picked: set[int] = set()
    result: list[int] = []

    for grade_key, era_key in sorted(quotas):
        need = quotas[(grade_key, era_key)]
        pool = _candidates(rows, grade_key, era_key, exclude, picked, need)
        if len(pool) < need:
            raise ValueError(
                f"not enough kits for ({grade_key!r}, {era_key!r}): "
                f"need {need}, have {len(pool)}"
            )
        chosen = rng.sample(pool, need)
        for row in chosen:
            picked.add(row["id"])
            result.append(row["id"])
    return result


def load_failed() -> set[int]:
    path = KITS_DIR / "failed.txt"
    if not path.is_file():
        return set()
    ids: set[int] = set()
    for line in path.read_text().splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            ids.add(int(line))
    return ids


def fetch_rows(dbname: str) -> list[dict]:
    import psycopg

    with psycopg.connect(f"dbname={dbname}") as conn:
        with conn.cursor() as cur:
            cur.execute(
                """
                SELECT id, grade, name_en, release_date
                FROM kits
                WHERE pdf_url IS NOT NULL
                ORDER BY id
                """
            )
            rows = []
            for kit_id, grade, name_en, release_date in cur.fetchall():
                rows.append(
                    {
                        "id": kit_id,
                        "grade": grade,
                        "name_en": name_en,
                        "release_date": _as_date(release_date),
                    }
                )
            return rows


def write_ids(path: Path, ids: list[int]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f"{kit_id}\n" for kit_id in sorted(ids)))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db", default="gunpla_catalog")
    args = parser.parse_args()

    exclude = EXISTING_LABELED | load_failed()
    rows = fetch_rows(args.db)

    train_ids = pick(rows, TRAIN_QUOTAS, exclude)
    exclude |= set(train_ids)
    heldout_ids = pick(rows, HELDOUT_QUOTAS, exclude)

    write_ids(KITS_DIR / "train.txt", train_ids)
    write_ids(KITS_DIR / "heldout.txt", heldout_ids)


if __name__ == "__main__":
    main()