# Fugue Packs

First-party content for [Fugue](https://github.com/gdamron/fugue), a platform
for creating interactive and generative music.

Each directory under `packs/` is an independently versioned package with a
`fugue.pkg.json` manifest and the assets named by its `entry` field:

```text
packs/
  fugue.demo.pulse-skill/
    fugue.pkg.json
    SKILL.md
```

The initial reference collection demonstrates the five content package kinds:

| Package | Manifest kind | Entry |
| --- | --- | --- |
| `fugue.demo.pulse-skill` | `skill` | `SKILL.md` |
| `fugue.demo.pulse-agent` | `agent` | `agent.json` |
| `fugue.demo.pulse-samples` | `sample-pack` | `samples.json` |
| `fugue.demo.pulse-development` | `development` | `pulse.development.json` |
| `fugue.demo.pulse-study` | `invention` | `pulse.invention.json` |

The `agent.json` and `samples.json` payloads are illustrative until their
kind-specific schemas are finalized. Their package manifests use Fugue's
current authoritative schema.

## Check the repository

Install a stable Rust toolchain, then run:

```sh
cargo run --locked --manifest-path tools/check-packs/Cargo.toml -- .
```

The checker validates every manifest with the Fugue library, verifies package
layout and entry paths, and checks the top-level registry index. It also fails
on any file under `packs/` that names a tool the product no longer lists: the
product has twelve tools (`find`, `help`, `describe`, `check`, `install`,
`open`, `read`, `edit`, `set`, `play`, `show`, `keep`), and the names they
replaced are in `tools/check-packs/src/tool_names.rs`. CI also runs the
checker's unit tests, formatting, and Clippy.

## Registry index

`registry/index.json` lists every pack version `fyug install <id>@<version>`
can fetch. It is edited and reviewed here and published to
`https://assets.fyug.fm/index.json`, which fyug reads. Each entry is exactly an
`id`, an exact `version` and a `source` naming the entry's own package:

- `packs:<id>@<version>` for a pack published from its files here, served at
  `https://assets.fyug.fm/packs/<id>@<version>/`;
- `samples:<id>@<version>` for a sample package, a pack with a
  `tools/sample-sets/<id>.json` descriptor whose recordings are published
  apart from the repository, served at
  `https://assets.fyug.fm/samples/<id>@<version>/`.

Published files never change, so neither does an entry. When a pack's version
is raised, its new version gets a new entry and the earlier entry stays, so a
piece pinned to the earlier version still installs. The checker fails when a
pack's current version has no entry, an entry names a pack this repository
does not hold (or a version newer than it holds; a retired pack, listed in
the checker's `RETIRED`, keeps its entries and gets no new version), a version is not exact, an
id and version are listed twice, or a source is not the entry's own. With
`--base <revision>` it also fails when an entry listed at that revision is
gone or different, or when an entry is added for an earlier version that no
commit in that revision's history held (a version is published from the
commit that held it); CI passes the pull request's base:

```sh
cargo run --locked --manifest-path tools/check-packs/Cargo.toml -- . --base origin/main
```

The root `index.json` is read by fyug releases that look the index up on
GitHub. They cannot install a `packs:` source, so it holds only `samples:`
entries the registry index also lists, and its entries never change either.

Listing a version here does not publish it: fyug-product's publishing
workflows upload the pack's files, then the index, which refuses to list a
version whose files are not on the host.

See [CONTRIBUTING.md](CONTRIBUTING.md) before proposing a pack and
[LICENSING.md](LICENSING.md) for the repository's licensing model.

## Policies

A `policy` pack holds rules that skills and agent definitions require by id
instead of restating them: one Markdown file, opened with a `#` title and no
frontmatter. Policies here are about making music: `fugue.policy.clean-audio`,
`fugue.policy.musical-intent` and `fugue.policy.listening` are the core
musical policies (protecting the sound, making musical choices, and judging by
ear; the pulse demos require the first two), and `fugue.policy.rhythm` is the
rhythm reference: meter, grid, triplets and polyrhythm, swing and groove, tied
to the clock, sequencer and drum map modules that realize them.
How to work the tools is not a pack. It is a help topic the product serves
(`help {"topic": "<id>"}`), and a skill points at it by id. The four policies
that were about the tools, `fugue.policy.authoring`, `fugue.policy.player`,
`fugue.policy.surfaces` and `fugue.policy.files`, are retired from this
repository; their registry entries stay, so a piece pinned to one still
installs. A skill links each policy it requires in a sentence that says when to
open it ("Before choosing levels, read ..."), and check-packs fails a link
without one; a skill's `help` pointer names a topic id check-packs knows.
`fugue.policy.theory` is the theory reference: choosing a mode, spelling a scale
for the sequencers, keeping `chance` and `melody` in key, and changing key while
a piece plays.
`fugue.policy.harmony` is the harmony reference: building chords with the macro
oscillator or one sequencer per voice, carrying a progression, re-voicing a
playing piece one voice at a time, and what has no module.

A policy's manifest may also declare `keywords`, the everyday words it is
found by, and `when`, one line (at most 200 characters) on when an agent
should read it. A host that serves policies as guidance shows that line with
the policy's text and finds the policy by its words; check-packs fails a
`when` that is not one such line, or one declared by anything but a policy.
A policy may name up to five other policies of this repository a reader may
open next (`related`, by package id) and one line, at most 160 characters,
the agent may pass on to the person in plain words (`for_person`, naming no
tool or module). check-packs fails a `related` id that is not another policy
here and a `for_person` that is not one such line.

## Skills

A `skill` pack holds one `SKILL.md`: a thin procedure an agent host loads as
a skill, which requires the policies it follows instead of restating them.
`fugue.skill.entry` is the `fugue` skill, the `/fugue` entry point for
external agents: it works out which surface the agent is on, says which route
will play the piece, and has it authored and played through that route.
Its `scripts/write_preview.py` (Python 3 standard library only) puts a piece
into a release's single-file browser player for surfaces with no engine and
no hosted connector; the player and its supported-modules list come from the
release, not from this repository.

`fugue.development.author` packages a reusable voice or subgraph as a
development, which requires the clean-audio policy and the `help` topics for
writing a document: exposed ports and controls, names, version, and defaults
that stay clean wherever it is dropped in, with an example development to
start from.

`fugue.invention.author` builds a new invention from a request, for external
agents: it plans the piece, writes one complete document, loads
it, listens and refines it, and ships a small example invention.

`fugue.review.listener` is a listening critique for external agents: it
hears the loaded piece through the local audio preview and meters (or, in the
hosted in-chat player, measures its levels and notes), says what it found
against the piece's intent, and proposes one change.

## Release musical content

`fugue.instruments.piano`, `fugue.instruments.modeled-piano`,
`fugue.instruments.marimba`, `fugue.instruments.vibraphone`,
`fugue.instruments.pluck`, and `fugue.instruments.pad` are the reusable
instruments bundled with the daemon. The piano plays recordings, the
Salamander Grand Piano V3 in `fugue.samples.salamander-grand`, a hash-pinned
sample pack whose audio is published with its package rather than kept here.
The modeled piano is eight voices of core's `struck_string` behind
`sustain`, into a soundboard made of `filter` modes that the hammers' blow
also rings.
`fugue.effects.stereo-delay`, `fugue.effects.ping-pong-delay` and
`fugue.effects.tape-delay` are the bundled delay effects, built from core's
`delay` module (the tape delay adds `drive` saturation and wow and flutter).
`fugue.effects.compressor` is the bundled compressor, stereo-linked with a
sidechain input, built from core's `follower`, `gain_curve` and `gain` atoms.
`fugue.effects.eq` is the bundled parametric EQ: low and high cuts, two
shelves and three bells per side, each one of core's `filter` modes.
`fugue.effects.granular` is the bundled granular texture processor, core's
`granular` module with dry/wet levels and a send to core's `reverb`; its
looping delay can glide to a new length tape-style.
`fugue.effects.chorus` and `fugue.effects.flanger` are the bundled
modulation effects, swept core `delay`s driven by tempo-syncable `lfo`s (the
flanger feeds back through a `gain` that can invert).
`fugue.starter.bwv772` is the bundled playable invention: its score, transcribed
from the public-domain Bach-Gesellschaft edition, remains a separate asset and
its arrangement depends on the exact piano package version. Their canonical
definitions and license notices live here.

`fugue.starter.rainy-window`, `fugue.starter.focus-loop`,
`fugue.starter.morning-light` and `fugue.starter.music-box` are original
starter pieces a person can ask for by mood or activity, small enough for an
agent to reshape. Each document has a `title`, a one-line `description` and
a plain `name` on the modules a person plays. Each manifest description
leads with everyday words and ends with three controls worth showing, as
`module.key` with what it does. `tools/check-packs/tests/starter_packs.rs`
loads and renders every `fugue.starter.*` pack.

The CLI release generates a hash-pinned snapshot from a pinned tag of this
repository at build time and embeds it, so no copy of these definitions lives
in the host repository. Change package versions when changing content;
installed versions are immutable. Bundling does not require publishing the
registry index.
