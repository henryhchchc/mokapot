# Repository Guidelines

## Project Structure & Module Organization

This repository is a Cargo workspace with the main crate in `crates/mokapot`.
Core library code lives under `crates/mokapot/src`, organized by domain: `jvm/` for class-file parsing and models, `ir/` for Moka IR and analysis backends, `analysis/` for higher-level analyses, and `types/` for descriptors and names.
Java fixture and JDK integration tests live in the test-only package `crates/mokapot-tests`.
Unit tests sit alongside source files in test modules or `tests.rs` files.
Java fixtures used by Rust tests are stored in `crates/mokapot-tests/test_data`.
The JDK benchmarks live in `crates/mokapot/benches`.

## Build, Test, and Development Commands

Run commands from the repository root:

- `cargo build --all-features` builds the workspace with optional features enabled.
- `cargo test --all-features` runs unit and Java fixture tests.
- `MOKAPOT_SKIP_JAVA_TESTS=1 cargo test --all-features` skips Java fixture generation and tests.
- `cargo fmt --all -- --check` verifies formatting.
- `cargo clippy --all-targets --all-features -- -D warnings` matches CI lint strictness.
- `cargo run --example disassembler -- <class-file>` runs the example in `crates/mokapot/examples/disassembler`.
- `cargo run --example moka_ir -- <class-file>` builds and prints scalar SSA Moka IR.
- `cargo hack check --feature-powerset --no-dev-deps` checks feature combinations used in CI.
- On macOS, use `/usr/libexec/java_home` (maybe outside the sandbox) to locate `JAVA_HOME`.

## Coding Style & Naming Conventions

Use Rust 2024 edition defaults and keep code `rustfmt`-clean.
Strict lints are configured in the root `Cargo.toml` and inherited by the crate.
Avoid `pub(in ...)` visibility.
Prefer `pub(super)` when possible; otherwise use `pub(crate)` and constrain visibility through module re-exports.
When the hosting type is already private, its associated items may be `pub`: the type's own visibility already bounds them, and module re-exports guard what is exposed.

## Testing Guidelines

Keep tests only when they validate functional invariants of code we write.
Assume third-party libraries are correct; drop tests that only validate their guarantees.
Unit tests should validate individual units directly, including private functions and methods.
Do not exercise every public interface just for coverage; verify the units and use integration tests to validate how they work together.
Prefer Java source fixtures for integration tests of parsing and IR, rather than assembling instruction fragments by hand.
Keep focused unit tests for malformed inputs, algorithm edge cases, and unsafe code we write.
Keep tests crisp; remove redundant tests and test-only machinery they no longer need.
Opt tests into Miri only when they exercise unsafe code we write.

Add Java integration tests in `crates/mokapot-tests/tests/<feature>.rs` and Rust-only integration tests in `crates/mokapot/tests/<feature>.rs`.
Use the shared test prelude (`crate::ir::test::prelude::*`) and its fixtures where applicable; add reusable test utilities there.
Bind arguments to local variables when this makes calls and assertions shorter.
Assert error kinds, variants, and structured context rather than message text; avoid `should_panic(expected = ...)`.
Java fixture tests require `javac` and `jar` on `PATH`; use the JDK version in `.github/workflows/ci.yml` (currently 27).
`crates/mokapot-tests/build.rs` recompiles files from `crates/mokapot-tests/test_data`.
JDK-wide ignored tests require extracted JDK classes:

- `export JDK_CLASSES=/path/to/jdk_classes`
- `MOKAPOT_SKIP_JAVA_TESTS=1 cargo nextest run --cargo-profile=jdk-smoke --all-features --test jdk_classes --run-ignored=all`

## Documents

Markdown documents should be formatted with `rumdl`.

## Commit & Pull Request Guidelines

Use Conventional Commits with a scope that matches the top-level module or area.
Add a DCO sign-off with `git commit --signoff`.
PRs should target `main`, describe behavior changes, list verification commands, and link issues or discussions when relevant.
Include output samples or screenshots only when the change affects user-visible CLI or docs behavior.
