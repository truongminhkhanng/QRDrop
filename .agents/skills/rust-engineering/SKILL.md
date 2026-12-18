---
name: rust-engineering
description: Help coding agents implement, review, debug, and test Rust projects with idiomatic APIs, sound ownership, and verified Cargo workflows. Use for Rust crates and Cargo workspaces.
---

# Rust Engineering

Use this skill when the requested work changes, reviews, debugs, tests, or documents Rust code in a Cargo project.

## Inspect the project first

Before editing, locate the workspace root and inspect the files that define its contract.

- Read `Cargo.toml`, `Cargo.lock` when present, `rust-toolchain.toml` or `rust-toolchain`, `.cargo/config.toml`, and the relevant crate manifests.
- Read repository instructions such as `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, and nearby module documentation. More local instructions take precedence.
- Check CI configuration for the commands the project actually uses. Match its Rust edition, MSRV, feature policy, targets, and lint settings.
- Use `rust-analyzer` diagnostics and symbol information when available. Treat `rustc` diagnostics and the project test suite as the final authority.
- Preserve the existing architecture, naming, error types, feature flags, and public API conventions unless the request changes them.

Do not rewrite a workspace or add dependencies before understanding the existing crate boundaries. Keep changes narrow and explain any unavoidable API or dependency change.

## Implement Rust code

- Model ownership deliberately. Prefer borrowing when the caller can retain ownership, move values when transfer is intended, and clone only when duplication is part of the design or measurement shows it is acceptable.
- Fix the ownership model instead of adding clones, `Arc`, `Mutex`, or wider lifetimes merely to silence the borrow checker.
- Use `Result` for recoverable failures and `Option` for absence. Propagate errors with `?` and preserve useful context with the project's established error type.
- Avoid `unwrap()` and `expect()` in library and production paths. If an invariant makes one justified, keep it local and state the invariant in a nearby comment or type boundary. Tests may use them when failure is the intended assertion.
- Keep public APIs small and unsurprising. Follow the Rust API Guidelines for naming, conversions, builder methods, error types, and documentation. Add rustdoc for new public items when the project requires it.
- Prefer concrete types and simple generics. Introduce traits, dynamic dispatch, macros, or new layers only when they express a real boundary or remove repeated behavior.
- Keep module visibility narrow. Do not make items `pub` just to work around an internal borrowing or test problem.
- Keep unsafe code confined to the smallest block. Add a `// SAFETY:` comment that states the exact invariants being upheld, and add a regression test for the relevant behavior. Do not introduce unsafe code when a safe design is practical.
- In async code, do not perform blocking work on an async executor, hold a mutex guard across `.await`, or spawn a task without considering ownership, cancellation, and `Send` bounds. Use the runtime and synchronization primitives already chosen by the project.
- Treat input, paths, subprocesses, deserialization, and network data as untrusted. Use typed parsing and the project's validation and error conventions.
- Measure before optimizing. Prefer algorithmic improvements and clear data ownership over speculative micro-optimizations.

## Tests and validation

Use the narrowest useful feedback loop while editing, then run the repository's normal checks before finishing. Prefer the exact commands used by CI. When no project-specific commands exist, use this sequence and adapt it to the workspace.

```bash
cargo fmt --all
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Use `--all-features` only when the project supports testing every feature together. Some workspaces intentionally have incompatible feature combinations. Run targeted package, feature, or integration tests for the changed code in addition to the workspace checks.

Add or update tests for changed behavior. Cover error paths, empty or boundary inputs, ownership-sensitive cases, feature-gated code, and async cancellation or concurrency behavior when relevant. Prefer deterministic tests and the project's existing test helpers. Do not weaken assertions or disable lints to make a change pass.

For public API changes, run documentation checks when the project uses them, for example `cargo doc --workspace --no-deps`. For dependency or feature issues, inspect `cargo tree -e features` before changing versions or feature flags.

## Debugging workflow

1. Reproduce the failure with the smallest relevant Cargo command or test.
2. Read the first compiler error and its notes before changing code. Trace the ownership, type, feature, or lifetime boundary that caused it.
3. Make the smallest fix that preserves the established design.
4. Re-run the focused check, then the broader checks required by the workspace.
5. If behavior is surprising, add a regression test before refactoring.

Do not hide errors with `allow`, broad casts, unchecked indexing, ignored test results, or unrelated refactors. If a warning must be allowed, scope the allowance narrowly and explain why.

## Completion report

When the work is done, report the behavioral change, the files or crates touched, the validation commands run, and any check that could not run with its concrete reason. Mention public API, dependency, unsafe, feature, or migration decisions that a reviewer needs to verify.

## Reference material

Consult these sources when a design question needs more detail.

- Rust API design guidance at <https://rust-lang.github.io/api-guidelines/>
- Pragmatic Rust Guidelines at <https://microsoft.github.io/rust-guidelines/>
- The Rust Programming Language at <https://doc.rust-lang.org/book/>
- Clippy documentation at <https://doc.rust-lang.org/clippy/>
- Rust Analyzer documentation at <https://rust-analyzer.github.io/>
