# AGENTS.md: Quick Help Center (Rust rewrite)

Read this file first, then `SPEC.md`, then work through `TASKS.md` in order.

## 1. What you are building

A **single, cross-platform (Windows, macOS, Linux) desktop executable** that opens a small popup for searching a personal JSON database of shell commands, notes and links. The user binds the executable to a hotkey with their OS, so **every key press launches a fresh process**. Closing the window quits the process.

It is a rewrite of an existing Python/GTK app. You do **not** have the Python source, and you do not need it. Everything you need is in:

| File | What it is | Authority |
|---|---|---|
| `golden/*.json` | Test vectors produced by running the original app | **Highest.** Never edit them |
| `tools/spec_check.py` | Independent Python reference of the search, model and storage rules. It passes 100% of the golden fixtures | Second. Mirror it function by function |
| `SPEC.md` | Full behavior, UI and platform specification | Third |
| `TASKS.md` | Ordered work plan with acceptance criteria | Your checklist |

If two sources disagree, follow the order above. If you must make a judgment call, write it in `DECISIONS.md` (create it) with one line of reasoning.

## 2. Hard rules

1. **Work one task at a time**, in the order in `TASKS.md`. Do not start a task until the previous one's acceptance criteria pass.
2. **Never edit or delete anything in `golden/`.** If a golden test fails, fix the code. If you truly believe a fixture is wrong, stop and record it in `DECISIONS.md` for the human.
3. **Never weaken a test to make it pass.** No `#[ignore]`, no loosened tolerances (tolerances are stated in the fixture `note` fields), no deleted assertions.
4. **Core stays UI-free.** `quickhelp-core` must not depend on egui, eframe, rfd, arboard, open or any windowing crate. The compiler must enforce it (check `Cargo.toml`).
5. **Never overwrite a `commands.json` that failed to load.** Only create the file when it does not exist. This is the user's data.
6. **All disk writes of `commands.json` are atomic** (temp file in the same directory, `sync_all`, rename).
7. **No panics on user data.** No `unwrap()`/`expect()`/indexing that can panic outside tests. Bad input falls back to defaults or returns an error value. Searching arbitrary text must never panic. No `unsafe` unless unavoidable. If used, comment why.
8. **No network access at runtime. No telemetry.**
9. **Verify crate APIs; do not trust memory.** GUI crates change their APIs often. Add dependencies with `cargo add <crate>`, then read the installed version's docs (`cargo doc --open`, docs.rs, or the crate's `examples/` in `~/.cargo/registry`) before writing code against them. Compile early and often.
10. **Keep each task small and committed.** After a task passes, run the checks in section 4, tick its box in `TASKS.md`, and commit with message `T<number>: <summary>`.

## 3. Repository layout (create exactly this)

```
quick-help/
  AGENTS.md  SPEC.md  TASKS.md  DECISIONS.md  README.md
  Cargo.toml                     # [workspace], resolver = "2"
  rust-toolchain.toml            # stable
  golden/                        # PROVIDED, read-only
  tools/                         # PROVIDED (gen_golden.py, spec_check.py), read-only
  crates/
    quickhelp-core/              # library: no UI deps
      Cargo.toml
      src/{lib.rs, model.rs, categories.rs, storage.rs, settings.rs}
      src/search/{mod.rs, query.rs, score.rs, fuzzy.rs, spans.rs, groups.rs}
      tests/{golden_model.rs, golden_load.rs, golden_search.rs, golden_fuzzy.rs, golden_spans.rs, categories.rs, settings.rs}
    quickhelp/                   # binary: the app
      Cargo.toml
      src/{main.rs, app.rs, instance.rs, clipboard.rs, links.rs}
      src/ui/{mod.rs, theme.rs, widgets.rs, main_view.rs, detail.rs, config_view.rs, editor.rs, settings_view.rs, error_view.rs}
  .github/workflows/{ci.yml, release.yml}
```

Golden tests load fixtures with a path relative to the crate: `concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/search_cases.json")`.

## 4. Commands you must run (and keep green)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 tools/spec_check.py golden     # sanity check that the reference still passes (should print 0 failures)
cargo build --release -p quickhelp
```

For manual GUI checks always use a throwaway database so you never touch real data:

```bash
QUICK_HELP_DATA=/tmp/qh-test.json QUICK_HELP_LOCK=/tmp/qh-test.lock cargo run -p quickhelp
cp golden/sample_commands.json /tmp/qh-test.json     # start with realistic data
```

## 5. Style

- Rust 2021 edition, stable toolchain, `#![forbid(unsafe_code)]` in `quickhelp-core`.
- Errors: `thiserror` in core, with an enum `StorageError { Read, Parse, Shape, Write, ... }` that carries a human-readable message including the path. The UI shows `err.to_string()`.
- Public items have `///` doc comments that state behavior, not implementation.
- Prefer small pure functions in core (easy to test). Keep egui code thin: it draws state and emits `Action`s.
- Use `f64` for scores. Sort with `total_cmp` and a stable sort.
- Strings are Unicode. Never slice a `&str` at a computed byte index without checking `is_char_boundary`.

## 6. Definition of done (whole project)

- `cargo test --workspace` passes, including all golden tests.
- Release binaries build on Windows, macOS and Linux in CI.
- Every feature row in `SPEC.md` section 2 is implemented, or listed in section 14 as an intentional deviation.
- The manual QA checklist in `TASKS.md` (T17) is fully ticked on at least Linux plus one other OS.
- `README.md` explains installation, binding a key on each OS, where data lives, and the regex differences.

## 7. When you are stuck

- Re-read the relevant `SPEC.md` section and the matching function in `tools/spec_check.py`.
- Print the failing golden case (query, expected, got) and diff the intermediate values (parsed query, per-field scores).
- Prefer the simplest implementation that passes. Do not optimize before the golden tests pass; then profile (see `SPEC.md` section 13).
