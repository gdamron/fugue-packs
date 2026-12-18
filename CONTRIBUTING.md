# Contributing packs

Fugue packs are music-making materials. Contributions should be useful to a
composer, clearly described, and small enough to understand and audition.

## Package layout

Create one directory at `packs/<package-id>/`. The directory name must exactly
match the `id` in its `fugue.pkg.json` manifest. Every package must include:

- a manifest accepted by Fugue's package validator;
- the file named by the manifest's kind-specific `entry` field;
- an SPDX license identifier and at least one author in the manifest;
- only assets that the contributor has the right to publish.

Package IDs use lowercase reverse-DNS form such as `fugue.composing.harmony`.
Package versions use semantic-version syntax. First-party packs number them
by date, YYYY.M.P (for example 2026.11.1). Entry paths must be relative,
remain inside the package directory, and name a file. Skill entries must be
named `SKILL.md`.

Sample-pack entries (`samples.json`) follow the schema documented in the
`fugue` repository at `src/pkg/SAMPLE_PACK.md`; `fugue.demo.808-kit` is the
reference pack. Agent-definition payloads are provisional. Until their
kind-specific schema lands, keep those payloads minimal and mark assumptions in
the package README or description.

## Before opening a pull request

Run the same checks as CI:

```sh
cargo fmt --manifest-path tools/check-packs/Cargo.toml -- --check
cargo clippy --locked --manifest-path tools/check-packs/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path tools/check-packs/Cargo.toml
cargo run --locked --manifest-path tools/check-packs/Cargo.toml -- .
```

Every policy and skill has a size cap, and an agent reads them whole. To see
how much room each has left, from the caps the tests hold them to
(`tools/check-packs/src/size_caps.rs`):

```sh
cargo run --locked --manifest-path tools/check-packs/Cargo.toml -- --sizes .
```

Never raise a cap to fit more words; free room in the same change.

A new pack, or a pack whose version is raised, adds an entry for that version
to `registry/index.json` (see the README); never edit or remove an existing
entry, and leave the root `index.json` alone. Publishing the files and the
index is a separate release step in fyug-product.
