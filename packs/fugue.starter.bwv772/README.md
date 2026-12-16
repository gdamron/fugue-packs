# Invention No. 1 in C major, BWV 772

Johann Sebastian Bach's composition is public domain. The score data was
transcribed note by note from the Bach-Gesellschaft Ausgabe, Band 3
(Leipzig: Breitkopf und Härtel, 1853), "Inventio 1", plate B.W. III, an
edition in the public domain. The page read is a single page of music with
no title page, so no editor is named here.

The score data, the invention document and the rest of this package are
dedicated to the public domain under CC0 1.0 Universal:
https://creativecommons.org/publicdomain/zero/1.0/

## What the score leaves out

The score holds every note of the 22 measures with its printed pitch and
length. These signs printed in the edition are not realized; each note
they mark plays once, plain:

- Trill signs: measure 1, upper staff, B4 on beat 4; measure 2, upper
  staff, F5 on beat 4; measure 6, upper staff, B4 on beat 4; measure 8,
  upper staff, F#4 on beat 1.
- Mordent signs: measure 5, upper staff, C5 on beat 2; measure 13, lower
  staff, D4 on beat 2.
- The arpeggio sign across both staves before the closing chord.
- The fermatas over and under the closing chord: the chord lasts its
  printed whole note.

## Performance

The invention document supplies a Fugue performance interpretation. It keeps
the score as a separate asset and uses the bundled piano development for every
score lane. The upper and lower staves are the `upper` and `lower` lanes; the
other three lanes hold only the closing chord's extra notes (G4 and E4 in the
upper staff, C2 in the lower).

The clock reads as the score does: a quarter-note beat at 90 beats per
minute, four beats to a bar, so a bar of the piece is a measure of the
score. The clock's bar 1 is measure 1; a note preview counts bars from 0,
so its `start_bar` 0 is measure 1. The score's 32nd-note grid steps on the
clock's `beat_x8` output.
