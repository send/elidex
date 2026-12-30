# Contributing to elidex

Thanks for your interest in contributing!

## Getting Started

1. Fork the repository and clone your fork.
2. Install prerequisites: Rust via rustup, which uses the toolchain pinned in
   `rust-toolchain.toml` (moved up to each new stable rather than held at a
   minimum: no MSRV during development — [ADR #36](docs/design/en/28-adr.md)), [mise](https://mise.jdx.dev/),
   [cargo-nextest](https://nexte.st/) (`cargo install cargo-nextest --locked`),
   [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) at the version `.github/actions/pinned-cargo-deny`
   pins (`cargo install cargo-deny@<that version> --locked`; CI's two deny checks install it), and Python at the version
   `.tool-versions` pins (`mise install` installs it; `mise run tools-test` runs the Python suites with it and
   refuses any other version; the pin moves only under the bump rule in `docs/plans/2026-10-python-pin-umbrella.md` §4.1).
3. Optionally run `mise run ci` to verify that everything works locally (it skips the Rust checks when nothing you changed is under `.github/ci-paths.yml`; `mise run ci-full` runs every check).

## Development Workflow

1. Create a feature branch from `main`.
2. Make your changes with clear, focused commits.
3. Add tests for new functionality.
4. Before you push, make the checks of the "Push 前" item in `CLAUDE.md` pass (that item is the source; in short: `cargo test -p <crate> --all-features` and `cargo clippy -p <crate> --all-targets --all-features -- -D warnings` for each crate you changed, and `mise run trip-wires`; for a tools-only change, the suite of that tool; for a docs-only change, only `mise run trip-wires`). CI on GitHub runs the whole verification, rustdoc included. To run everything locally, use `mise run ci`. It always runs the layering trip-wires and the Python suites (these also run as their own ungated CI jobs, `trip-wires` and `tools`, so a drifted trip-wire allowlist or a failing suite reds the PR), and runs formatting, clippy, tests and docs when your change touches a path in `.github/ci-paths.yml`, and the license check (`deny`) only when it touches a path in that file's `config` list — the same filter CI uses. `mise run ci-full` runs everything.
5. Open a pull request against `main`.

## Code Style

- Run `cargo fmt --all` before committing.
- Fix all clippy warnings (`cargo clippy --workspace --all-targets --all-features -- -D warnings`).
- Follow existing patterns in the codebase.

## Commit Messages

- Use imperative mood ("Add feature", not "Added feature").
- Keep the first line under 72 characters.
- Reference relevant issues where applicable.

## CI

Pull requests are tested on Ubuntu, macOS, and Windows. CI checks (the
clippy / test steps run with `--all-features` so feature-gated code
paths like `#![cfg(feature = "engine")]` are exercised; `cargo fmt --check`
doesn't depend on feature selection, and `cargo deny check` takes its feature
selection from `deny.toml` (`[graph] all-features`), so neither needs the
flag; rustdoc and the default-configuration clippy instead run per
feature-profile row — each member's `default` row and each profile it
declares, lib + bin with no dev-only feature on, plus one doc row per member —
in the `feature-profiles` job, whose comment in `.github/workflows/ci.yml`
gives the rationale):

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo nextest run --workspace --all-features` (unit tests, no doc-tests)
- `cargo test --workspace --doc --all-features` (doc-tests only)
- `cargo run -p elidex-feature-profiles` (the `feature-profiles` job: per row,
  `cargo clippy -D warnings` and `cargo doc --document-private-items` with `-D warnings`)
- `cargo deny check` (licenses and vulnerabilities)
- `bash scripts/python-suites.sh` (the `tools` job: every tracked `test_*.py`, offline, on
  the Python version `.tool-versions` pins)
