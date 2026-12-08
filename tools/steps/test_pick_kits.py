"""Tests for training-manual kit selection."""

from datetime import date

import pytest

from pick_kits import pick, stratum


def test_stratum():
    assert stratum("HG", None, date(2005, 1, 1)) == ("HG", "pre-2010")
    assert stratum("RG", None, date(2015, 6, 1)) == ("RG", "2010-2017")
    assert stratum("MGSD", None, date(2023, 1, 1)) == ("SD", "2018+")
    assert stratum(None, "ENTRY GRADE RX-78-2", date(2021, 1, 1)) == ("EG", "2018+")
    assert stratum(None, None, None) == ("other", "unknown")


def test_pick_respects_quota_and_exclude():
    rows = [
        {
            "id": i,
            "grade": "HG",
            "name_en": f"KIT {i}",
            "release_date": date(2020, 1, 1),
        }
        for i in range(1, 11)
    ]
    quota = {("HG", "2018+"): 2}
    first = pick(rows, quota, exclude={rows[0]["id"]}, seed=7)
    second = pick(rows, quota, exclude={rows[0]["id"]}, seed=7)
    assert len(first) == 2
    assert rows[0]["id"] not in first
    assert first == second


def test_pick_skips_failed():
    rows = [
        {
            "id": i,
            "grade": "HG",
            "name_en": f"KIT {i}",
            "release_date": date(2020, 1, 1),
        }
        for i in range(1, 6)
    ]
    quota = {("HG", "2018+"): 1}
    chosen = pick(rows, quota, exclude=set(), seed=7)[0]
    replacement = pick(rows, quota, exclude={chosen}, seed=7)[0]
    assert replacement != chosen
    assert stratum(rows[replacement - 1]["grade"], rows[replacement - 1]["name_en"], rows[replacement - 1]["release_date"]) == (
        "HG",
        "2018+",
    )


def test_pick_keeps_available_exact_matches_when_stratum_is_short():
    rows = [
        {
            "id": 1,
            "grade": "HG",
            "name_en": "OLD",
            "release_date": date(2005, 1, 1),
        },
        *[
            {
                "id": i,
                "grade": "HG",
                "name_en": f"NEW {i}",
                "release_date": date(2020, 1, 1),
            }
            for i in range(2, 6)
        ],
    ]
    chosen = pick(rows, {("HG", "pre-2010"): 2}, exclude=set(), seed=7)
    assert 1 in chosen
    assert len(chosen) == 2


def test_pick_pre2010_wildcard_raises_when_pool_exhausted():
    rows = [
        {
            "id": 1,
            "grade": "MG",
            "name_en": "OLD",
            "release_date": date(2005, 1, 1),
        },
        {
            "id": 2,
            "grade": "HG",
            "name_en": "NEW",
            "release_date": date(2021, 1, 1),
        },
    ]
    with pytest.raises(ValueError, match="pre-2010"):
        pick(rows, {("*", "pre-2010"): 1}, exclude={1}, seed=7)