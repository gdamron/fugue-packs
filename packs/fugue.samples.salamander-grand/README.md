# fugue.samples.salamander-grand

The recordings the piano (`fugue.instruments.piano`) plays: the Salamander
Grand Piano V3 by Alexander Holm, a Yamaha C5, CC BY 3.0.

## Contents

Thirty notes a minor third apart, A0 to C8, each at three of the set's
sixteen recorded dynamics: `v4` (soft), `v10` (medium) and `v15` (loud). Ninety
44.1 kHz, 16-bit stereo files, FLAC-encoded from the published WAVs with the
audio unchanged, about 31 MB.

The three dynamics were chosen by measurement: of the sets spanning soft to
loud, these need the least per-note level correction to keep every note
within 3 dB of its neighbors and every step from one dynamic to the next
even, and their two gaps are equal (5.4 and 5.5 dB). The quietest layers
(`v1` to `v3`) vary by up to 13 dB from note to note.

## Where the audio is

Not in this repository. The pack is hash-pinned: `samples.json` lists each
file's SHA-256 and size. The audio is published with the sample package,
`fugue.samples.salamander-grand@2026.12.0`, and the product downloads it from
wherever that package is served, checking each file against its hash. To
rebuild the files from the original download and confirm they match the
pinned hashes:

```sh
python3 -I tools/sample-sets/salamander-grand.py <download>/44.1khz16bit <empty dir>
```

`tools/sample-sets/fugue.samples.salamander-grand.json` records how: the
download's address, SHA-256 and size, the folder inside it that holds the
recordings, the build script, and the FLAC encoder version that reproduces the
pinned files.

## Credit

Salamander Grand Piano V3 by Alexander Holm, licensed under CC BY 3.0
(https://creativecommons.org/licenses/by/3.0/). Source:
https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html. The recordings
are re-encoded losslessly; nothing in them is changed.
