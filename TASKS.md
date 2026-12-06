# TASKS.md: ordered work plan

Rules: do tasks **in order**; a task is done only when every **Accept** item passes. Then tick the box, run the checks in `AGENTS.md` section 4, and commit as `T<n>: <summary>`.
Spec references like (SPEC 7.4) point into `SPEC.md`. Feature IDs (M1, S4, C3, ...) are in SPEC 2.

---

## Phase A: Foundations

### [x] T0. Workspace scaffold
**Do**
- Create the layout in `AGENTS.md` section 3: workspace `Cargo.toml` (resolver 2, release profile from SPEC 13), `rust-toolchain.toml` (stable), both crates with empty `lib.rs`/`main.rs`, `README.md` stub, `DECISIONS.md` (empty heading), `.gitignore` (`/target`).
- `quickhelp-core` has **no** GUI dependencies. Add `#![forbid(unsafe_code)]`.
- `.github/workflows/ci.yml`: matrix `ubuntu-latest`, `windows-latest`, `macos-latest`; steps: fmt check, clippy `-D warnings`, `cargo test --workspace`. On Ubuntu install any system packages the GUI crate needs for building (look up the eframe requirements for the chosen backend).
- Confirm `golden/` and `tools/` are present and untouched.

**Accept**
- `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` pass (no tests yet is fine).
- `cargo tree -p quickhelp-core` shows no egui, eframe, rfd, arboard, open.
- `python3 tools/spec_check.py golden` prints `SEARCH FAILURES: 0` and `MODEL/LOAD FAILURES: 0`.

### [x] T1. Spike: toolkit gate (throwaway, in `crates/quickhelp/examples/spike.rs`)
**Do** a minimal eframe window: a text box and a scrollable list of 200 rows. Window 900x590, not resizable, always on top, centered, `Esc` closes. Implement the `QUICK_HELP_EXIT_AFTER_FIRST_FRAME` hook (SPEC 8.4). Try both the `glow` and `wgpu` backends and compare `first_frame_ms` over 10 runs each.

**Accept**
- Written result in `DECISIONS.md`: chosen backend, median `first_frame_ms` for each, binary sizes, and whether always-on-top, centering, fixed size and Esc worked on the OS you are on.
- Decision rule: if `first_frame_ms` median is over 400 ms on both backends, or a required window flag cannot work, write that down and **stop and ask the human** before continuing (the fallback toolkit is Slint).

---

## Phase B: Core library (`quickhelp-core`), pure logic, fully tested

### [x] T2. Model (`model.rs`) (D2, D3, C8)
**Do** `Kind`, `Command`, `normalize_name`, `Command::from_value(&Value) -> Result<Command, ...>`, `Command::to_value()`, `Command::clone` (derive), helper `search_fields()` (SPEC 3, 7.2).
**Accept**
- `tests/golden_model.rs` runs every case in `golden/model_cases.json`: `to_value(from_value(input))` equals `output` **and has identical key order** (compare `serde_json::to_string` of both, with `preserve_order` on).
- Extra unit tests: bool becomes `"true"`, nested value in a text field becomes compact JSON, `tags` never survives in `extra`, an entry that is not an object is an error.

### [x] T3. Categories (`categories.rs`) (C2, C3, C4, D7)
**Do** `CommandDatabase`, and every function in the SPEC 4 table with the exact error messages.
**Accept** unit tests (`tests/categories.rs`) covering each function:
- `find_name` ignores case/whitespace; `validate_new_name` messages; case-only rename is allowed when `current` matches.
- `merge_categories`: dedupe, backfill from commands, rewrite entry categories to the registry spelling, `Uncategorized` appended last when absent, kept in place when present.
- `delete_category` moves entries to `Uncategorized`, appends `Uncategorized` if missing, errors for `Uncategorized` itself and for unknown names.
- `move_category` returns false at both ends; swap semantics.

### [x] T4. Storage (`storage.rs`) (D1, D4, D5)
**Do** `StorageError`, `CommandStore::{new, path, load, load_or_create, save}` exactly per SPEC 5.
**Accept**
- `tests/golden_load.rs` over `golden/load_cases.json`: write `input`/`input_text` to a temp file, `load`; error cases return `Err` and the file is byte-identical afterward; success cases give the expected `categories`, and `save` then produces **exactly** `saved_text`.
- Tests: `load_or_create` creates a missing file (and parent dirs) with the empty database; leaves an invalid existing file untouched; `save` creates parent dirs; `save` keeps permission bits of an existing file (`#[cfg(unix)]`); a simulated write failure leaves the original and no stray `.tmp` file.
- Round-trip: load `golden/sample_commands.json`, save, reload, and the result equals `golden/sample_loaded.json` parsed as JSON.

### [x] T5. Settings (`settings.rs`) (C9, SPEC 6)
**Do** `Settings { version, commands_path: Option<String>, extra }`, `load/save` (atomic, tolerant), `resolve_data_file(env_value, settings, config_dir, data_dir) -> (PathBuf, Source)` where `Source` is `Environment | Settings | Default`, `~` expansion, relative-path resolution, `legacy_candidate(exe_dir, default_path, settings_exists) -> Option<PathBuf>` (SPEC 6.5). All directory inputs are **parameters** so tests need no real OS dirs.
**Accept** `tests/settings.rs`: env beats settings beats default; empty env value is ignored; `~/x.json` expands; relative path resolves against the settings directory; invalid settings JSON yields defaults without error and without being deleted; unknown keys preserved on save; legacy candidate only when all three conditions in SPEC 6.5 hold.

### [x] T6. Query parsing (`search/query.rs`) (S1-S5)
**Do** `tokenize`, `parse_query`, `Query` (SPEC 7.1), regex building with flags and size limits.
**Accept** `tests/golden_search.rs` (first part): for all 90 cases `parsed.tokens` and `parsed.tags` match exactly, `parsed.pattern` matches the pattern text (or none), `empty` matches, and `regex_flags` is checked only for `/…/flags` queries (SPEC 15 notes). Plus unit tests: `don't` stays one token; `tag:"audio files"` yields tag `audio files`; `"unclosed quote` does not panic; `/foo/I` and `/foo/z` fall back to literal; `re:(` falls back to literal `(`.

### [x] T7. Fuzzy + word score (`search/fuzzy.rs`, `search/score.rs`) (S6, S7)
**Do** `ratio(&str,&str) -> f64` (Ratcliff/Obershelp, SPEC 7.3), `word_score`, `match_score` (SPEC 7.4) with the weights table as `const`s.
**Accept**
- `tests/golden_fuzzy.rs`: all 30 cases within 1e-9.
- `tests/golden_search.rs` (second part): for every case, every `results[i]` entry's `match_score` is within 1e-3 of `score`.
- Unit tests: word-start vs substring vs exact weights (e.g. `word_score("Merge video","merge",100,false) == 80.0`; `word_score("merge","merge",100,false) == 100.0`; `word_score("remerge","merge",100,false) == 45.0`).

### [x] T8. Search driver, groups, spans (`search/mod.rs`, `groups.rs`, `spans.rs`) (S8, S9, M4, M5)
**Do** `search_commands`, `ranked_groups`, `spans` (SPEC 7.5, 7.8, 7.6), and `SearchIndex` (precomputed lowercase fields, SPEC 7.7). The index must produce identical results to the naive path.
**Accept**
- Golden: for every case the returned **index order equals** `results` order, `groups` equals `ranked_groups` output, `golden_spans` passes (convert byte offsets to char offsets).
- A test that `SearchIndex` results equal naive results for all 90 queries.
- `proptest` (or a randomized loop with a fixed seed): arbitrary Unicode query strings never panic; every span lies on char boundaries.
- `examples/bench_search.rs` (informational): generates 5,000 entries and prints per-query time for a literal and a regex query.

---

## Phase C: Application shell

### [x] T9. App shell (`main.rs`, `app.rs`, `instance.rs`, `ui/error_view.rs`) (D4, D6)
**Do** SPEC 8: resolve settings and data path, single-instance lock, first-run adoption dialog (SPEC 6.5), `load_or_create`, ErrorView with Retry / Choose another file / Open folder / Quit, `QUICK_HELP_EXIT_AFTER_FIRST_FRAME`, window flags (SPEC 9.1), light/dark theme, `theme.rs` colors. App state is a single struct; UI code emits `Action`s which are applied once per frame.
**Accept**
- Launching with a missing path creates an empty database and shows an empty main window.
- Launching with a corrupt file shows ErrorView and the file is byte-identical afterward.
- Running two instances: the second exits immediately, code 0, no window.
- `QUICK_HELP_EXIT_AFTER_FIRST_FRAME=1` prints `first_frame_ms=`.

### [x] T10. Main view: rows and search (M2, M3, M4, M5, M9, M10, S1-S9)
**Do** `ui/main_view.rs`, `ui/widgets.rs`: search box (focus on start, `Ctrl/Cmd+F`), the three modes with the row types of SPEC 9.4, highlighting with `LayoutJob`, category navigation, back row, status bar (SPEC 9.6), empty-search row. Search over `SearchIndex`. Keyboard: Up/Down selection skipping headers, Enter behavior, `Esc` behavior, selection scrolls into view.
**Accept** (manual, with `cp golden/sample_commands.json /tmp/qh-test.json`):
- Overview lists 5 categories in this order with these counts: `Video` 4 items, `Git` 4, `Web` 4, `System` 7, `Uncategorized` 4 (23 total; the status bar reads `5 categories · 23 entries`).
- Typing `merge video` shows 2 results, both in the `Uncategorized` group: the entry `Merge video and audio` first, then the entry titled `Video`; status reads `2 matching of 23 total entries`. Typing `video` shows two groups, `Uncategorized` first (its best hit is the entry titled `Video`) then `Video`, exactly as in `golden/search_cases.json`.
- `re:^git`, `/GIT/i`, `tag:docker`, `"merge audio"`, and the typo `dokcer` all behave like the fixture results.
- Clicking a category enters it (back row at top). Esc clears search first, then closes the window on a second press.
- Highlighted spans are visible and correct for `ffmpeg mp4`.

### [x] T11. Detail pane, copy, open (M6, M7, M8, SPEC 9.5, 11.2, 11.3)
**Do** `ui/detail.rs`, `clipboard.rs` (including the Linux `--hold-clipboard` child, SPEC 11.2), `links.rs` (scheme allow-list and normalization).
**Accept**
- Selecting an entry fills every part of the pane; empty notes hide the notes card; URL entries show **Open in Browser**; an empty command disables **Copy**.
- Copy changes the button to `Copied!` for about 1.5 s and the status to `Copied to clipboard`; the pasted text equals the command exactly (including multi-line `Docker cleanup`).
- Linux: copy, close the window, paste in another app: text still there (test with and without a clipboard manager if possible).
- Unit tests for `links::normalize` (`example.com` becomes `https://example.com`; `javascript:alert(1)` rejected; `file:///etc/passwd` rejected; `mailto:a@b.c` allowed).
- Enter on the empty-command URL entry (`Open example site`) tries to open and does not copy.

---

## Phase D: Configure

### [x] T12. Configure: Categories page (C1-C4, C7)
**Do** `ui/config_view.rs`: clone-based `ConfigState`, Categories page, add (modal prompt + validation errors), delete (confirmation modal, default button Cancel), Up/Down, single-click select + double-click open, header `Settings` button (page stub), footer Cancel/Save with the discard confirmation, Save wiring (`store.save`, error modal showing the real path, success resets the main view and sets `Saved changes`).
**Accept** (manual): add `Test`, move it to the top, Save, relaunch: order persists. Add duplicate `test`: error `Category "Test" already exists.`. Delete `Git` (4 entries): confirmation says `Its 4 commands will move to Uncategorized.`, entries land in `Uncategorized`. `Uncategorized`'s Delete button is disabled. Cancel after edits asks to discard. A save to a read-only path shows an error and keeps Configure open.

### [ ] T13. Configure: Commands page + Editor (C5, C6, C8)
**Do** `Commands` and `Editor` pages (SPEC 10.3, 10.4), swap logic within a category, delete with selection rule, commit/normalization (SPEC 10.6), focus and select-all on add.
**Accept** (manual and unit tests where pure):
- Add a command to `Web`: it opens the editor with `New command` selected. Set type to URL and enter a link. Save. It appears under `Web` in the main view with a `URL` badge and an Open button.
- Up/Down reorder inside `Video` changes display order after Save, and other categories' relative order is unchanged.
- Delete the last entry in a category: selection moves to the previous one. Delete the only entry: empty-category card is shown.
- Blank title saves as `Untitled`; keywords `a, A, b,,` save as `["a","b"]`.
- Unit-test the pure helper functions (`swap_within_category`, `commit_entry`, `next_selection_after_delete`).
- Re-open the saved file with `python3 tools/spec_check.py` style check, or just `load` it in a test: it parses and unknown keys (`x_custom`) survived.

### [ ] T14. Settings page and migration (C9, SPEC 6.4, 6.5)
**Do** `ui/settings_view.rs`: current path and source, Choose location (`rfd`), Reveal, Reset to default, Reload from disk, move/copy/overwrite flows with the dialogs in SPEC 6.4, disabled state when `QUICK_HELP_DATA` is set. The first-run adoption dialog from T9 is fully wired here.
**Accept** (manual with temporary directories):
- Choose a new empty location with **Move**: new file contains the data, old file is removed, `settings.json` updated, relaunch uses the new path.
- Choose an existing file: offered **Use that file** / **Overwrite** / **Cancel**; Cancel changes nothing.
- With `QUICK_HELP_DATA` set the page is read-only with an explanation.
- Corrupt `settings.json`: app still starts using defaults, with a status notice.

---

## Phase E: Polish and release

### [ ] T15. Fonts, theme, accessibility polish
**Do** lazy fallback font loading (SPEC 11.1), consistent spacing, selection and hover colors in light and dark, large clickable rows, all text labels present without emoji, tab order sensible in Configure forms, `Enter` activates default dialog button, `Esc` cancels dialogs.
**Accept** screenshots (kept out of the repo) in both themes; Japanese text `日本語` and `café` render in titles and commands; no tofu boxes for text that has a system font.

### [ ] T16. Packaging, CI release, README
**Do**
- `release.yml`: on a version tag, build `--release` for Linux x86_64, Windows x86_64, macOS (aarch64 and x86_64, optionally `lipo` into a universal binary), upload artifacts and SHA-256 checksums to the GitHub release.
- `README.md`: what it is; download/install per OS; **how to bind a key** (XFCE/GNOME/KDE keyboard settings; Windows shortcut-key field or PowerToys/AutoHotkey; macOS Shortcuts/Automator or a launcher); where `settings.json` and `commands.json` live per OS; how to change the location (Settings page); the data format; search syntax; the regex dialect note (no lookaround/backreferences); known limits (Wayland always-on-top); migration from the Python version; build from source; running tests.
- Windows binary uses the `windows` subsystem. macOS: document the Gatekeeper workaround (`xattr -d com.apple.quarantine`), and signing/notarization as a future option.

**Accept** CI release dry-run (workflow dispatch) produces three binaries; each starts on its OS and shows the main window using a copy of `golden/sample_commands.json`.

### [ ] T17. Final QA (all must be ticked, on Linux plus at least one other OS)
Use `QUICK_HELP_DATA=/tmp/qh-test.json` with a copy of `golden/sample_commands.json`.

- [ ] Window: 900x590, centered, on top, not resizable, title correct (M1)
- [ ] Search box focused at launch; `Ctrl/Cmd+F` refocuses it (M2)
- [ ] Overview, category and search modes render and navigate (M3)
- [ ] Group ordering for `video` matches `search_cases.json` (M4)
- [ ] Highlighting for a literal, a quoted phrase, and a regex query (M5)
- [ ] Detail pane complete for CLI and URL entries; notes card hidden when empty (M6)
- [ ] Copy works, feedback lasts about 1.5 s, multi-line command copied exactly (M7)
- [ ] Open link works for `https://doc.rust-lang.org/std/`; unsupported scheme refused (M8)
- [ ] Status texts match SPEC 9.6 (M9) and empty states appear (M10)
- [ ] Keyboard map in SPEC 2.2 works, including `Enter` on category/back/entry rows
- [ ] Queries: `tag:git`, `tag:git undo`, `re:^git`, `/GIT/i`, `"merge video"`, `don't`, `re:(`, `/home/file`, `dokcer`, `re:` all behave per fixtures (S1-S9)
- [ ] Configure: every item in C1-C9 exercised (add/delete/reorder category; add/edit/reorder/delete entry; cancel discards; save persists; unknown keys preserved)
- [ ] A file saved by this app loads in `tools/spec_check.py`-style parsing; `x_custom` preserved
- [ ] Corrupt `commands.json`: ErrorView, file unchanged, Retry works after fixing it
- [ ] Missing file: created empty
- [ ] Two instances: second exits quietly
- [ ] Settings page: move/copy/overwrite flows; env override read-only
- [ ] Linux: clipboard text survives closing the window
- [ ] `first_frame_ms` recorded in `DECISIONS.md` for each OS tested
- [ ] `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace` all green in CI on three OSes

### [x] T18. Category selection persistence (user request)
**Do** Keep the category just left selected when returning to the overview (Back row and `Alt+←`). Add an opt-in Settings-page checkbox (`remember_last_category`, default off) that stores the last opened category in `settings.json` and restores it as the selected overview row on the next launch.

**Accept**
- Clicking Back or pressing `Alt+←` from a category highlights that category row; `Enter` reopens it.
- With the setting on, reopening the app selects the last opened category; with it off, the overview starts unselected.
- Default `settings.json` output is unchanged; the new keys are omitted while unset.
