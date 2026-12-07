"""Tests for training-manual kit selection."""

from datetime import date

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