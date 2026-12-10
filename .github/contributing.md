# Contributing to Aqloss

Thanks for wanting to contribute. Here's what you need to know.

## Project structure

```
lib/                     → Flutter frontend (Dart)
rust/src/                → Audio backend and plugin runtime (Rust)
linux/runner/src/        → GTK/Flutter Linux host (Rust)
tools/aqloss-build/src/  → Flutter and native build orchestration (Rust)
```

## Getting started

1. Install Flutter (stable), Rust (stable), and the Linux development dependencies listed in [README.md](../README.md#build).
2. Fork the repo and clone your fork.
3. From the repository root, run `cargo run --profile fullnative` to build and launch Aqloss.
4. Use `cargo run --profile fullnative -- build` to create the Linux bundle without launching it.

## Before submitting a PR

- Keep changes focused - one fix or feature per PR.
- If you're fixing a bug, mention the issue number (`Fixes #123`).
- Test the Linux application when possible; note any tests you could not run.
- For Rust changes, make sure there are no new `unwrap()`/`expect()` on hot paths - use `?` or `global_opt()` instead.
- For Flutter changes, run `flutter analyze` and `flutter test`.

## Code style

- Rust: `cargo fmt --all` before committing.
- Dart: `dart format lib test` before committing.
- Comments are welcome but keep them brief - `// ...` style, not paragraph essays.

## What to work on

Check issues labeled `good first issue` or `help wanted`. If you want to work on something, leave a comment first so we don't duplicate effort.

Translations: copy [assets/l10n/en.json](../assets/l10n/en.json) to `assets/l10n/<code>.json` and replace the values. Leave the short keys as they are. Details: [docs/translations.md](../docs/translations.md).

## Reporting bugs

Use the bug report template. Logs are really helpful - especially backend logs and `RUST_BACKTRACE=1` output for panics.
