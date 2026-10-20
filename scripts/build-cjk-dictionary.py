#!/usr/bin/env python3
"""Build the CJK word dictionary blob the glossary's term matching loads at run time.

The blob holds the icu_segmenter 2.3.0 data a build without the compiled dictionary
(`cjk-dictionary` feature of slideglance-text) loads through `install_dictionary`: the word
break rules and the Chinese and Japanese dictionary. It is made by icu4x-datagen 2.3.0
(`cargo install icu4x-datagen --version 2.3.0 --locked`, or $ICU4X_DATAGEN), from the same
source data tag as the compiled data, and checked against the SHA-256 pinned in
crates/slideglance-text/src/terms/dictionary.rs (`DICTIONARY_SHA256`).

The blob is committed as crates/slideglance-text/data/cjk-dictionary.blob, which the tests read
and the web app serves; run this script only to rebuild it after a change to the pinned
icu_segmenter version.

Usage: scripts/build-cjk-dictionary.py [--dest FILE]
The destination defaults to the committed file.
"""

import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMMITTED = ROOT / "crates" / "slideglance-text" / "data" / "cjk-dictionary.blob"
PINNED = ROOT / "crates" / "slideglance-text" / "src" / "terms" / "dictionary.rs"


def pinned_hash() -> str:
    found = re.search(r'DICTIONARY_SHA256: &str =\s*"([0-9a-f]{64})"', PINNED.read_text())
    if not found:
        sys.exit(f"{PINNED}: no DICTIONARY_SHA256")
    return found.group(1)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dest")
    args = parser.parse_args()
    dest = Path(args.dest or COMMITTED)
    tool = os.environ.get("ICU4X_DATAGEN") or shutil.which("icu4x-datagen")
    if not tool:
        sys.exit("icu4x-datagen 2.3.0 not found: cargo install icu4x-datagen --version 2.3.0 --locked")
    dest.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            tool, "--format", "blob", "--overwrite",
            "-m", "SegmenterBreakGraphemeClusterV1", "SegmenterBreakWordV1",
            "SegmenterBreakWordOverrideV1", "SegmenterDictionaryAutoV1",
            "SegmenterDictionaryExtendedV1",
            "--locales", "und", "--attribute-filter", "segmenter=/^cjdict$/",
            "-o", str(dest),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    digest = hashlib.sha256(dest.read_bytes()).hexdigest()
    if digest != pinned_hash():
        dest.unlink()
        sys.exit(f"the blob's SHA-256 is {digest}, the code pins {pinned_hash()}; nothing written")
    print(f"{dest} {digest}")


if __name__ == "__main__":
    main()
