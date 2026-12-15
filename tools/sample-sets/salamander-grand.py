#!/usr/bin/env python3
"""Build the audio of fugue.samples.salamander-grand from the Salamander Grand
Piano V3 download, and check it against the hashes the pack pins.

The audio is never committed. This script turns the published 44.1 kHz, 16-bit
download (SalamanderGrandPianoV3+20161209_44khz16bit.tar.xz, CC BY 3.0,
Alexander Holm) into the pack directory that the product's sample-package
writer reads: the three dynamics the pack plays, each WAV encoded unchanged as
FLAC, beside a copy of the pack's fugue.pkg.json and samples.json.

    python3 -I tools/sample-sets/salamander-grand.py <download>/44.1khz16bit <out>

It then compares every file's SHA-256 and size with packs/<id>/samples.json and
exits non-zero on any difference, so a rebuild either reproduces the pinned
files or says which one moved. FLAC is written with `flac -8 --no-padding`;
the reference build used flac 1.5.0.
"""

import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

PACK = Path(__file__).resolve().parents[2] / "packs" / "fugue.samples.salamander-grand"
NAME = re.compile(r"samples/([A-G]s?\d)v(\d+)\.flac")


def source_name(path):
    """samples/Ds1v4.flac is D#1v4.wav in the download."""
    note, layer = NAME.fullmatch(path).groups()
    return f"{note.replace('s', '#')}v{layer}.wav"


def main(argv):
    if len(argv) != 3:
        sys.exit(__doc__)
    source, out = Path(argv[1]), Path(argv[2])
    if out.exists() and any(out.iterdir()):
        sys.exit(f"{out} is not empty")
    samples = json.loads((PACK / "samples.json").read_text())
    for name in ("fugue.pkg.json", "samples.json"):
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(PACK / name, out / name)
    moved = []
    for entry in samples["files"]:
        wav, flac = source / source_name(entry["path"]), out / entry["path"]
        flac.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["flac", "-8", "--no-padding", "--silent", "-o", str(flac), str(wav)], check=True)
        data = flac.read_bytes()
        if hashlib.sha256(data).hexdigest() != entry["sha256"] or len(data) != entry["size"]:
            moved.append(entry["path"])
    if moved:
        sys.exit(f"{len(moved)} files differ from the pinned hashes, first {moved[0]}")
    print(f"{len(samples['files'])} files match the pinned hashes")


if __name__ == "__main__":
    main(sys.argv)
