# Contributing to openmule

Thanks for helping! A few rules keep the project healthy.

## Ground rules

- **English** everywhere: code, comments, docs, commit messages, issues.
- Keep changes small and focused; one logical change per commit.
- Commit messages: imperative subject ≤ 72 chars, optional scope prefix
  (`proto: add OP_HELLO codec`), body explains *why*. No AI/co-author
  attribution trailers.
- Every parser or protocol change comes with tests, including malformed input.
  Treat every length and count read from the network or disk as hostile.
- No `unsafe` (forbidden workspace-wide).
- New dependencies need a reason (size, maintenance, license compatible with
  GPL-3.0-or-later). Prefer small crates; check `cargo tree` growth.

## Before you push

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI runs the same on Linux, Windows and macOS.

## Using upstream code

Protocol behavior must match eMule/aMule. Read their sources with
`scripts/fetch-upstream.sh` (clones outside this repo) and cite the upstream
file in a comment when porting non-obvious logic. Never copy upstream files
into this repository. All contributions are licensed GPL-3.0-or-later.

## Architecture decisions

Significant decisions are written down as ADRs in `docs/adr/`. Propose a new
ADR (or an amendment) in your pull request when you change one.
