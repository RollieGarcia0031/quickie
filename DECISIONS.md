# Decisions

## T1: GUI toolkit and renderer (2026-11-30)

**Decision: eframe 0.37 with the `glow` (OpenGL) renderer.** The task's
"stop and ask" gate was not triggered: both backends were well under 400 ms
median and every required window behavior worked.

### Environment

- Linux Mint 22.1 (Ubuntu 24.04 base), kernel 6.8.0-151
- X11 session (`:0.0`), Xfce 4.18 / Xfwm4 4.18.0
- Intel HD Graphics 520 (Skylake GT2), Mesa 25.2.8
- Display 1366x768 at egui scale factor 1.0833 (so the requested 900x590
  logical points became 975x639 physical pixels)
- Release build (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`,
  `panic = "abort"`, `strip = true`), `eframe 0.37.0`

### First-frame timing (corrected)

Ten fresh-process launches per backend with
`QUICK_HELP_EXIT_AFTER_FIRST_FRAME=1`. In eframe 0.37 both backends tessellate
and paint only after `App::ui` returns, so timing inside the first `App::ui`
call excluded the first frame's rendering work. Those earlier numbers
(145.8 ms glow / 172.8 ms wgpu) are superseded.

The hook now requests a repaint on its first pass and records the elapsed time
on the next pass, when `Frame::info().cpu_usage` is `Some` — eframe sets it
after `post_rendering`, which also makes the window visible. It then requests
closure. These numbers include first-frame paint work:

| Backend | Min | Median | Mean | Max | Binary size |
|---|---:|---:|---:|---:|---:|
| glow | 198.1 ms | **210.3 ms** | 302.5 ms | 1126.7 ms | 10,594,400 B (10.10 MiB) |
| wgpu | 241.2 ms | **263.6 ms** | 267.6 ms | 302.3 ms | 14,524,768 B (13.85 MiB) |

The first glow launch after rebuilding had a 1126.7 ms cold shader-compile
outlier; the other nine were 198.1-222.4 ms. The first wgpu launch was
289.4 ms with a warm shader cache (its earlier cold-cache launch took 530.6 ms
under the old hook). The 400 ms toolkit gate is evaluated on these corrected
medians: both backends pass (210.3 ms and 263.6 ms), so the gate does not
require stopping.

### Window behavior

Verified on X11/Xfwm4 for both backends:

- **Size:** requested 900x590 logical, actual 975x639 physical at 1.0833
  scale, i.e. exactly 900x590 logical.
- **Fixed size:** `WM_NORMAL_HINTS` reports minimum = maximum = 975x639.
- **Centering:** window requested at 196,64 on a 1366x768 screen, the exact
  center for a 975x639 window ((1366-975)/2, (768-639)/2).
- **Esc:** synthetic Escape key closed the window with exit status 0.
- **Always on top:** eframe's creation-time `with_always_on_top()` request is
  dropped by Xfwm4 (the window showed only `_NET_WM_STATE_FOCUSED`). Re-applying
  `egui::ViewportCommand::WindowLevel(AlwaysOnTop)` once after the window is
  mapped works: both backends then report `_NET_WM_STATE_ABOVE`. The spike
  implements this workaround, and the real app will do the same on its first
  frame. Wayland was not tested; per SPEC 11.4 it remains best-effort there.

With the hook disabled, both rebuilt spikes stayed open, printed no timing
line, and still closed on Escape with exit status 0.

### Why glow

glow has the faster measured median (210.3 ms vs 263.6 ms) and about 27%
smaller binary. Both satisfy the startup target and all window requirements.
`quickhelp` therefore defaults to the `glow` feature; the `wgpu` feature is kept
for the comparison build only.

## T2: Model coercions and helper shapes (2026-12-01)

- **Object and array text fields become compact JSON.** `spec_check.py`'s
  `as_text` uses Python `json.dumps` defaults (spaces after `:` and `,`), but
  SPEC 3.2 and T2 both say "compact JSON", and no golden case covers a nested
  value in a text field. `Command::from_value` writes `{"a":1,"b":[2,3]}`.
- **`normalize_name(&str)`, not `normalize_name(&Value)`.** `from_value` handles
  null/missing values through `as_text` first, leaving one string-only code path;
  `categories.rs` reuses the same function for comparison keys.
- **`from_value` reports `ModelError::NotAnObject` without an index.** The
  storage layer owns the 1-based index and file path in the user-facing
  "Entry N is not an object" message.
- **`search_fields()` returns a borrowed struct**, with `tags()` joining keywords
  on demand instead of `[String; 6]`, so the T8 scoring loop can stay
  allocation-free (SPEC 7.7).
- **Key order comes from `serde_json`'s `preserve_order` feature.** Unknown keys
  are cloned in input order, and `to_value` skips an extra key whose name was
  already written by the fixed prefix.

## T3: Category API shapes (2026-12-01)

- **`CommandDatabase` lives in `categories.rs`.** `model.rs` stays entry-level;
  the database type sits with the registry rules that repair it, and storage
  imports it from there.
- **`commands_in` returns indices into `db.commands`.** The main view and the T13
  reorder logic need positions in the global vector; `count_commands` is the
  count-only path for badges and status text.
- **`delete_category` re-points only the removed category's entries.** Entries
  already in the fallback keep their stored spelling until the next
  `merge_categories` pass, which is what load and save always run.
- **`move_category` takes an `isize` delta and returns `bool`.** `false` covers
  both "unknown name" and "target out of range"; the UI disables the matching
  button in those cases. The swap target is computed with checked arithmetic so
  an extreme delta cannot wrap into a valid-looking index.
- **`merge_categories` defers the missing fallback until the end.** A
  blank-category entry met before entry-only categories must not pull
  `Uncategorized` into the middle: SPEC 4 step 3 and T3 require the fallback
  last when absent. No golden fixture distinguishes this edge case, and a
  fallback already in the stored registry keeps its position and spelling.

## T4: Storage errors and atomic writes (2026-12-01)

- **Every `StorageError` message includes the file path.** The ErrorView and the
  Configure save-error modal can show `err.to_string()` unchanged (SPEC 5, 10.1).
- **Invalid UTF-8 is a `Read` error.** The format is UTF-8 text, so
  `fs::read_to_string` reports it alongside other IO failures.
- **`write_atomic` is `pub(crate)`.** T5's settings file reuses the same helper
  (SPEC 6.2) and maps its `io::Error` into the settings error type.
- **New files get `0o644` on Unix.** `NamedTempFile` defaults to `0o600`; the
  helper applies the mode explicitly when the target is absent and copies the
  existing bits (`& 0o7777`) when it is present.
- **The write-failure test uses a directory as the target.** `persist` fails on
  every OS in that case, which is deterministic without permission tricks, and
  the parent directory is checked for stray temporary files.
- **`load_or_create` never replaces a file.** It attempts creation only when the
  load error is `Read`/`NotFound`, and creates with `persist_noclobber`. If
  another process creates the file first, the `AlreadyExists` failure leads to a
  normal `load()` that reports the real contents (or their real error). Invalid
  or unreadable existing files never trigger a write attempt.

## T5: Settings resolution (2026-12-01)

- **`resolve_data_file` also takes `home_dir` and `cwd`.** TASKS names the main
  four inputs, but SPEC 6.2/6.3 expand `~` and resolve relative environment
  values against the current directory. Passing both keeps every directory a
  parameter, so tests never touch real OS directories.
- **`~user/...` is not expanded.** Only `~`, `~/...` and `~\...` use the home
  directory; other forms stay literal and then resolve relative to their base.
- **`Settings::load` returns `SettingsLoad { settings, notice }`.** A missing
  file is silent; unreadable or malformed files return defaults plus a
  path-qualified status-bar notice, and are never written or deleted.
- **An unexpected `version` falls back to 1 silently.** Missing, null, negative,
  fractional or string versions use [`SETTINGS_VERSION`]; only structural
  problems (`commands_path` not a string/null, non-object root, invalid JSON)
  produce a notice.
- **`commands_path` is saved verbatim, and written as `null` when unset.**
  Expansion and relative resolution happen only in `resolve_data_file`, so the
  settings file keeps exactly what the user chose. Blank values load as `None`.
- **Saved key order is `version`, `commands_path`, then the extras.** Extras keep
  their loaded order (`preserve_order`), and an extra key named `version` or
  `commands_path` is skipped rather than written twice.

## T6: Query parsing (2026-12-01)

- **`Query` carries a public `regex_flags` string.** SPEC 7.1's struct does not
  list it, but the T6 acceptance checks `parsed.regex_flags` for slash queries
  and `regex::Regex` exposes no flag getters. The string uses the fixture's
  fixed `i`, `m`, `s`, `x` order. `re:(?i)…` leaves it empty, matching SPEC 15's
  warning that Python's inline-flag report cannot be reproduced.
- **Regex building follows the reference's fallback rules.** Slash syntax
  requires a lowercase-only suffix; uppercase flags like `/foo/I` are literal.
  An unknown flag or a compile error falls back to the raw `joined` text for
  slash syntax, and to the trimmed `re:` pattern otherwise. `size_limit` is
  `1 << 20` and `dfa_size_limit` is `1 << 22`.
- **Tokenization is char-based.** Quotes open only at a token start or after
  `:`, matching the reference's `(not cur) or cur.endswith(":")`; a token that is
  exactly `tag:` stays a word, while an empty quoted tag is discarded.

## T7: Fuzzy ratio and scoring (2026-12-01)

- **`ratio` is a literal `difflib` port.** It works on `Vec<char>`, takes the
  longest common block with a strict `>` comparison (earliest `i`, then earliest
  `j`), and recurses on both remainders. `FUZZ_MIN_RATIO`/`FUZZ_MIN_LEN` live in
  `fuzzy.rs` with it.
- **The longest-block scan uses a rolling DP row.** Each `(i, j)` costs constant
  time instead of extending every matching suffix; strict `>` still selects the
  earliest start, and `tests/golden_fuzzy.rs` checks the result against a
  literal quadratic oracle on random short strings.
- **Word-score helpers stay private in `score.rs`.** `word_start_hit`,
  `is_word` and `words_of` are only used by `word_score`; the weights table and
  `CROSS_FIELD_REGEX_BASELINE` are public consts there.
- **`_` is a word character**, so `x_merge` gets the 0.45 substring weight, not
  the 0.8 word-start weight, exactly like the reference's `isalnum() or "_"`.
- **`match_score` reads the borrowed `SearchFields`.** The `tags` join happens
  only for regex queries, keeping literal scoring allocation-free until the
  T8 `SearchIndex` precomputes the lowercase fields.

## T8: Search driver, groups, spans, index (2026-12-01)

- **Scoring is split into three reusable paths.** `word_score_lower` scores an
  already-lowercased field, `literal_score` handles tokens, the phrase bonus and
  tag filters, and `regex_score` handles patterns. Public `word_score` and
  `match_score` keep their T7 behavior; `match_score` is the naive reference.
- **`SearchIndex` stores lowercase fields only.** Literal queries reuse them, so
  scores and order match the naive path exactly (checked for all 90 cases with
  `<= 1e-12`). Regex queries score the original fields through
  `Command::search_fields()`, because case-sensitive patterns may not match the
  lowercased text; the regex path therefore stays on the naive implementation.
- **The index falls back instead of panicking.** `SearchIndex::match_score` and
  `search` read the caller's `commands` slice, so a shorter slice or an
  out-of-range index returns 0 rather than indexing out of bounds.
- **Ranking is score descending, then original index ascending.** `total_cmp`
  gives a total order over `f64`; a stable sort keeps insertion order for equal
  keys, and the explicit index tie-break makes the order independent of the
  sort's stability guarantees.
- **Groups follow the registry first-seen order.** `category_key` (already the
  reference's `ckey`) seeds the order, categories seen only in results are
  appended with their entry spelling, and live groups are ordered by their best
  ranked index. Out-of-range indices are skipped.
- **`spans` returns byte offsets.** Both ends come from `regex` matches and are
  always char boundaries; the golden test converts them to the fixture's char
  indices. Literal tokens are escaped and matched case-insensitively; empty
  tokens and zero-width regex matches are dropped before merging.
- **Performance is informational, not a test gate.** `examples/bench_search.rs`
  generates 5,000 deterministic entries; release timing on the development
  machine is roughly 17 ms for `docker deploy` and 7 ms for `/docker/i` per
  query, dominated by fuzzy word scoring on multi-token literal queries.

## T9: App shell and startup behavior (2026-12-01)

- **The single-instance lock uses `fs4::FileExt::try_lock` on a normal file.** It
  keeps the handle alive for the process lifetime; lock contention exits with code
  0 and no window. If the lock file cannot be created or locked for a non-contention
  reason, the app continues without enforcement (SPEC 8.1).
- **First-run adoption is handled as an in-app mode before loading the default
  database.** "Use existing file" writes `settings.json` with that path and loads
  it. "Start fresh" saves `settings.json` and creates the default empty database,
  so the dialog does not reappear on the next launch.
- **`QUICK_HELP_DATA` disables file-reassignment UI in ErrorView.** T9 wires the
  "Choose another file" action through `settings.json`; when the environment
  override is active, the action is a no-op and T14 will expose the read-only
  explanation.
- **The main view is a T9 placeholder.** It shows the window/title/search/status
  shell needed by the lifecycle acceptance, but full search, rows, detail, and
  configure behavior remain for T10+.

## T17: Final QA (2026-12-01)

- **Linux first-frame timing:** one release launch on the Linux Mint X11
  environment above, using the T17 missing-file fixture and
  `QUICK_HELP_EXIT_AFTER_FIRST_FRAME=1`, recorded `first_frame_ms=197.29`.
  Startup also created the expected empty database (`Uncategorized`, no
  commands).
- **Linux GUI spot check:** the release window opened with the Quick Help Center
  title, the sample database overview rendered, and the search field showed
  focus. Searching `tag:git` displayed four matching entries in the Git group
  with a CLI detail pane. Screenshots were kept under `/tmp`.
- **Acceptance remains incomplete:** a full pass over all T17 interactions and
  the required second operating system was not completed in this session. The
  T17 checklist is intentionally left unticked rather than treating spot checks
  as cross-platform sign-off.

## Post-T17: Alt+← back navigation (2026-12-02)

- **Alt+← (Option+← on macOS) leaves an open category**, mirroring the Back
  row and browser/file-manager behavior. It is deliberately scoped to
  **Category** mode (a category open and the search empty). In Overview there is
  nothing to go back to, and in Search mode the key keeps its normal
  word-jump meaning in the search field.
- **The key is consumed only when it triggers the navigation**
  (`InputState::consume_key(Modifiers::ALT, Key::ArrowLeft)`). egui's `TextEdit`
  also treats Alt/Option+← as "move one word", so consuming it in Category mode
  stops the search cursor from moving at the same time.
- **No selection is restored in the overview.** SPEC 4.3 specifies no
  auto-selection there, and this change does not alter that.
- **Some Linux window managers grab Alt+←** before the app sees it (e.g. for
  tiling or window movement). When that happens the shortcut is simply
  unavailable; the Back row and Esc still work.

## Post-T17: Dark-first theme and higher-contrast palette (2026-12-02)

- **Dark mode is the default regardless of OS theme.** `ui::theme::apply` sets
  `egui::Theme::Dark` and applies a custom slate-charcoal dark palette instead
  of falling back to `Visuals::light()` when `system_theme()` is `None` or
  `Light` (superseding SPEC 11.1's OS-theme follow rule for now).
- **Explicit secondary text color instead of `0.6` alpha.** egui's default
  dark `weak_text_color` multiplied `gray(140)` by `0.6`, yielding low
  contrast against dark backgrounds and selection fills. Explicit light-slate
  colors (`TEXT_PRIMARY`, `TEXT_SECONDARY`, `TEXT_SELECTED_SECONDARY`) and
  distinct surface layers keep list rows, search highlights, badges, and cards
  legible.

## User request: Dark/Light theme (2026-12-06)

- **Dark remains the default and is omitted from `settings.json`.** The new
  top-level `theme` key accepts `"dark"` or `"light"`. A missing value means
  dark; `Settings::save` writes the key only for light, so a default settings
  file stays byte-identical to the previous output. `version` stays 1.
- **Theme values are tolerated like cosmetic preferences.** An unknown string,
  a non-string value, or `null` falls back to dark without a settings notice or
  making the whole file invalid. Structural errors in the known path and
  remembering keys keep their existing strict behavior.
- **The palette is runtime data, not `const`s.** `ui::theme` now exposes a
  `Palette` with `DARK` and `LIGHT` variants and a process-wide active mode.
  Every custom surface, text, border, row, button, badge, chip, highlight, and
  widget color is read through `palette()`. egui's `Visuals` are installed for
  both themes once per mode change, so a theme switch does not repaint every
  frame.
- **Theme changes save immediately.** The Settings page radio buttons mirror the
  "Remember the last viewed category" checkbox: selecting a theme applies on the
  next frame and writes `settings.json` right away. Configure's Cancel does not
  revert the appearance. A failed write keeps the previous theme and reports the
  error on the Settings page.
- **The Settings page scrolls.** Adding Appearance made the three sections
  taller than the fixed 900x590 window; the page now uses a vertical scroll area
  so the Startup card and its description remain reachable at any font size.

## User request: category selection persistence (2026-12-06)

- **In-session selection is always preserved.** Returning from a category
  (clicking the Back row or pressing `Alt+←`) rebuilds the overview and selects
  that category's row, so `Enter` reopens it. This intentionally deviates from
  SPEC 9.4's "Overview ... No auto-selection": the first overview and resets
  after Configure still start unselected; only the back-navigation path selects
  a row.
- **Cross-launch remembering is opt-in.** New `settings.json` keys
  `remember_last_category` (bool, default `false`) and `last_category`
  (string, optional). Both are omitted when unset, so the default settings file
  is byte-identical to the previous output. `version` stays 1 because the keys
  are additive and missing keys fall back to defaults.
- **Write timing.** `last_category` is written when a category is opened rather
  than on exit, so a crash during use does not lose the value. Writes are
  skipped when the value is unchanged and failures are non-blocking (a status
  notice). Turning the option off also clears the stored category. A category
  deleted or renamed in Configure is dropped from the setting on the next
  successful save because it no longer matches the registry.

## User request: multi-step "process" entry type (2026-12-07)

- **New `Kind::Process` with an array of typed steps.** Each step has a
  `kind` ("command" or "text") and `text`. The `steps` array is a known key
  (so it no longer leaks into `extra`) and is written only when non-empty.
  This keeps all golden fixture saves byte-identical.
- **Tolerant load mirrors existing coercions.** Missing/null `steps` → empty
  array. A non-array value becomes one command step. A string step becomes a
  command step. An object step reads `kind` ("text" → Text, anything else →
  Command) and `text`. Empty/missing step text is dropped on load and on editor
  commit. If `kind` is absent but `steps` exists, `Process` is inferred so
  hand-edited files work.
- **Search includes step text at command weight.** `search_fields()` folds
  command steps into the command field (using `Cow` to keep the borrowed
  signature for regular entries). `SearchFields::command` became `Cow<'a, str>`
  to support both borrowed and owned text without allocations in the hot path.
- **Copy semantics:** Enter / primary Copy on a process joins all *command*
  steps in order, one per line. Text steps are guidance and are skipped. The
  detail pane shows a numbered list with per-step `Copy` buttons on command
  steps and a `Copy All Commands` primary action.
- **List snippet** uses the first command step (or first text step), with a
  `+N` hint when there are more steps.
- **Configure editor** gains `Process (multi-step)` in the Type combo; the
  Command card becomes a Steps card with a per-step kind toggle (Command/Text),
  multiline text, Up/Down/Remove, and `+ Add step`.
- **Empty steps are dropped on save/commit** (trim + filter), so placeholder
  rows do not survive a round-trip.
