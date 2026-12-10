from bake_covers import cover_key, is_cover_url


def test_cover_key_is_content_addressed():
    assert cover_key(21, b"a").startswith("kits/21/pages/0-")
    assert cover_key(21, b"a") != cover_key(21, b"b")
    assert cover_key(21, b"a").endswith(".webp")


def test_is_cover_url():
    assert is_cover_url(21, "/files/kits/21/pages/0-1234abcd.webp")
    assert not is_cover_url(21, "https://bandai-hobby.net/images/x.jpg")
    assert not is_cover_url(2, "/files/kits/21/pages/0-1234abcd.webp")
    assert not is_cover_url(21, None)
