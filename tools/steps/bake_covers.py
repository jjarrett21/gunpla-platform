"""Bake kit cover images from page 1 of each downloaded manual PDF.

Bandai's box-art URLs (kits.image_url) are dead, so each kit's picture becomes its manual cover,
uploaded to the bucket and served via /files. Idempotent: kits already pointing at a cover are skipped.

Env: PUBLISH_DATABASE_URL, BUCKET_NAME, BUCKET_ENDPOINT, BUCKET_ACCESS_KEY_ID,
BUCKET_SECRET_ACCESS_KEY, BUCKET_REGION.
Run: uv run --with pillow --with boto3 --with 'psycopg[binary]' tools/steps/bake_covers.py data/pdfs
"""

from __future__ import annotations

import hashlib
import io
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

COVER_EDGE = 800


def cover_key(kit_id: int, data: bytes) -> str:
    # "page 0" fits the API's existing kits/<id>/pages/<n>-<hash>.webp allowlist.
    return f"kits/{kit_id}/pages/0-{hashlib.sha256(data).hexdigest()[:8]}.webp"


def is_cover_url(kit_id: int, url: str | None) -> bool:
    return bool(url) and url.startswith(f"/files/kits/{kit_id}/pages/0-")


def render_cover(pdf: Path) -> bytes:
    png = subprocess.run(
        ["pdftoppm", "-f", "1", "-l", "1", "-scale-to", str(COVER_EDGE), "-png", str(pdf)],
        check=True,
        capture_output=True,
    ).stdout
    out = io.BytesIO()
    Image.open(io.BytesIO(png)).convert("RGB").save(out, "WEBP", quality=80)
    return out.getvalue()


def main(pdf_dir: Path) -> None:
    import boto3
    import psycopg

    s3 = boto3.client(
        "s3",
        endpoint_url=os.environ["BUCKET_ENDPOINT"],
        aws_access_key_id=os.environ["BUCKET_ACCESS_KEY_ID"],
        aws_secret_access_key=os.environ["BUCKET_SECRET_ACCESS_KEY"],
        region_name=os.environ["BUCKET_REGION"],
    )
    bucket = os.environ["BUCKET_NAME"]

    with psycopg.connect(os.environ["PUBLISH_DATABASE_URL"]) as db:
        current = dict(db.execute("select id, image_url from kits").fetchall())
        todo = [
            (int(p.stem), p)
            for p in sorted(pdf_dir.glob("*.pdf"))
            if p.stem.isdigit() and int(p.stem) in current and not is_cover_url(int(p.stem), current[int(p.stem)])
        ]
        print(f"{len(todo)} kits need a cover", flush=True)

        def bake(item: tuple[int, Path]) -> tuple[int, str | None, str | None]:
            kit_id, pdf = item
            try:
                data = render_cover(pdf)
                key = cover_key(kit_id, data)
                s3.put_object(Bucket=bucket, Key=key, Body=data, ContentType="image/webp")
                return kit_id, f"/files/{key}", None
            except Exception as e:  # one bad PDF must not stop the batch
                return kit_id, None, str(e)[:200]

        done = failed = 0
        with ThreadPoolExecutor(8) as pool:
            for kit_id, url, err in pool.map(bake, todo):
                if err:
                    failed += 1
                    print(f"kit {kit_id}: {err}", file=sys.stderr)
                    continue
                db.execute("update kits set image_url = %s where id = %s", (url, kit_id))
                db.commit()
                done += 1
                if done % 100 == 0:
                    print(f"{done} done", flush=True)
        print(f"covers: {done} ok, {failed} failed")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
