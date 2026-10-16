#!/usr/bin/env python3
"""Fetch the app font set pinned in fonts/fonts.lock into a local cache.

Every file is checked against its SHA-256; a mismatch is refused and nothing is written for it.
Archive entries are checked twice: the archive itself, then the member taken out of it.

Usage: scripts/fetch-fonts.py [--lock LOCK] [--dest DIR]
The lock defaults to fonts/fonts.lock; fonts/metric-sources.lock pins the files
crates/slideglance-font/data/extract-metrics.py reads beyond the app set. The destination
defaults to $SLIDEGLANCE_FONTS, then target/fonts under the repository.
"""

import argparse
import hashlib
import io
import os
import sys
import tarfile
import tomllib
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCK = ROOT / "fonts" / "fonts.lock"


class Refused(Exception):
    pass


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def download(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=120) as response:
        return response.read()


def member(archive: bytes, name: str, url: str) -> bytes:
    if url.endswith((".tar.gz", ".tgz")):
        with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tar:
            handle = tar.extractfile(name)
            if handle is None:
                raise Refused(f"{url} holds no file {name}")
            return handle.read()
    if url.endswith(".zip"):
        with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
            return zipped.read(name)
    raise Refused(f"{url} is not an archive this script reads")


def fetch(entry: dict, dest: Path, archives: dict) -> str:
    target = dest / entry["file"]
    if target.exists() and sha256(target.read_bytes()) == entry["sha256"]:
        return "cached"
    url = entry["url"]
    if "member" in entry:
        if url not in archives:
            data = download(url)
            if sha256(data) != entry["archive_sha256"]:
                raise Refused(f"{url}: archive hash {sha256(data)} is not the pinned one")
            archives[url] = data
        data = member(archives[url], entry["member"], url)
    else:
        data = download(url)
    if sha256(data) != entry["sha256"]:
        raise Refused(f"{entry['file']}: hash {sha256(data)} is not the pinned one")
    partial = target.with_suffix(target.suffix + ".part")
    partial.write_bytes(data)
    partial.replace(target)
    return "fetched"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--lock", type=Path, default=LOCK)
    parser.add_argument("--dest", type=Path)
    args = parser.parse_args()
    dest = args.dest or Path(os.environ.get("SLIDEGLANCE_FONTS", ROOT / "target" / "fonts"))
    dest.mkdir(parents=True, exist_ok=True)
    lock = tomllib.loads(args.lock.read_text(encoding="utf-8"))
    archives: dict = {}
    failed = 0
    for entry in lock["file"]:
        try:
            print(f"{fetch(entry, dest, archives):8} {entry['file']}")
        except (Refused, OSError, KeyError, zipfile.BadZipFile, tarfile.TarError) as error:
            failed += 1
            print(f"refused  {entry.get('file', '?')}: {error}", file=sys.stderr)
    print(f"{len(lock['file']) - failed}/{len(lock['file'])} files in {dest}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
