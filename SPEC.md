# SPEC.md: Quick Help Center

Normative specification. Where it says "see `spec_check.py`", that file is the exact reference for the rule. Port it function by function.

Key words: **MUST**, **SHOULD**, **MAY** have their usual meaning.

---

## 1. Product summary

A popup window with a search box over a personal database of "entries" (shell commands, snippets, links). The user finds an entry, copies its command text (or opens its URL), and closes the window. Entries are grouped into user-ordered categories. A built-in "Configure" area lets the user add, edit, reorder and delete categories and entries, and choose where the database file lives.

- Platforms: Windows 10+, macOS 12+, Linux (X11 and Wayland, desktop distros).
- Launch model: one process per launch. No tray, no global hotkey, no background service. Closing the window exits.
- Database: one human-readable JSON file (`commands.json`) that the user may also edit by hand.

---

## 2. Feature inventory (parity checklist)

IDs are referenced by `TASKS.md`.

### 2.1 Main window
| ID | Requirement |
|---|---|
| M1 | Window about 900x590 logical px, **not resizable**, centered, **always on top**, title `Quick Help Center` |
| M2 | Search box, focused on launch, always keeps keyboard focus in the main view |
| M3 | Three list modes: **Overview** (list of categories), **Category** (back row + that category's entries), **Search** (flat results grouped by category) |
| M4 | Search results are grouped by category. Groups are ordered by the best-ranked entry in each group (SPEC 7.8) |
| M5 | Matched text is highlighted in the title, snippet and description of result rows |
| M6 | Detail pane shows: title, category badge, kind badge, keyword chips, action buttons, description, command box, notes card |
| M7 | Copy button with a transient "Copied!" state (1.5 s) plus status-bar message |
| M8 | Open-link button, shown only for URL entries |
| M9 | Status bar texts (SPEC 9.6) |
| M10 | Empty states: no matches, no entries, nothing selected |

### 2.2 Keyboard (Cmd replaces Ctrl on macOS)
| Key | Behavior |
|---|---|
| `Esc` | If the search box has text: clear it. Otherwise: close the window. In Configure: go back one page (SPEC 10.1) |
| `Ctrl/Cmd+F` | Focus the search box (main view) |
| `Ctrl/Cmd+,` | Open Configure |
| `Up` / `Down` | Move the selection through selectable rows (headers are skipped). Focus stays in the search box |
| `Alt+←` | In **Category** mode: go back to the all-categories overview (same as the Back row). Ignored in Overview and Search mode |
| `Enter` | If a **category row** is selected: open it. If a **back row**: go back. If an **entry** is selected: if it is a URL entry with an empty command, open the link, otherwise copy the command |

### 2.3 Search
| ID | Requirement |
|---|---|
| S1 | Every word must match somewhere (AND). Case-insensitive |
| S2 | `"quoted phrase"` is one token. Quotes only open at the start of a token or right after a `tag:` prefix. Apostrophes inside words stay literal |
| S3 | `tag:name` requires a keyword that matches (with fuzzy tolerance). Can be combined with words. Several `tag:` filters are ANDed |
| S4 | `re:pattern` or `/pattern/flags` runs a regex. Flags: `i m s x` |
| S5 | A malformed regex, unknown flag, or something like `/home/file` silently falls back to a literal search. The UI never shows a regex error |
| S6 | Weighted ranking by field (SPEC 7.4) |
| S7 | Fuzzy typo tolerance for titles and keywords only (SPEC 7.3) |
| S8 | Stable tie-break: equal scores keep the original order |
| S9 | Empty or whitespace-only query matches everything unscored, in original order |

### 2.4 Configure
| ID | Requirement |
|---|---|
| C1 | Stacked pages: **Categories** then **Commands (in one category)** then **Editor (one entry)**, plus **Settings** |
| C2 | Add a category: trimmed, whitespace collapsed, non-empty, unique ignoring case |
| C3 | Delete a category (confirmation). Its entries move to `Uncategorized`. `Uncategorized` can never be deleted |
| C4 | Reorder categories with Up/Down |
| C5 | Add, edit, reorder (Up/Down within the category), and delete (confirmation) entries |
| C6 | Entry form: title, type (command or URL), description, command or URL, keywords (comma separated), notes. Category is shown read-only |
| C7 | **Save Changes** persists and returns to the main view. **Cancel** discards everything. Edits happen on a copy of the database |
| C8 | Blank title becomes `Untitled`; blank category becomes `Uncategorized` |
| C9 | Settings page: choose where `commands.json` is stored (SPEC 6.4) |

### 2.5 Data and platform
| ID | Requirement |
|---|---|
| D1 | File format `{"categories":[...],"commands":[...]}` (SPEC 3) |
| D2 | Tolerant loading with the exact coercions in SPEC 3.2 |
| D3 | Unknown keys on an entry are preserved and written back |
| D4 | A missing database file is created empty. An unreadable or invalid file shows an error screen and is **never overwritten** |
| D5 | Atomic saves that keep the existing file's permission bits |
| D6 | Single instance: a second launch exits quietly with code 0 |
| D7 | Category order is stored. Files without `categories` are backfilled from the entries |

---

## 3. Data model and file format

### 3.1 Types
```rust
pub enum Kind { Command, Url }

pub struct Command {            // one entry
    pub title: String,          // never empty after normalization; default "Untitled"
    pub category: String,       // never empty; default "Uncategorized"
    pub description: String,
    pub command: String,        // for Url entries this is the URL
    pub notes: String,
    pub kind: Kind,
    pub keywords: Vec<String>,
    pub extra: serde_json::Map<String, serde_json::Value>, // unknown keys, original order
}

pub struct CommandDatabase {
    pub categories: Vec<String>,   // ordered registry; always contains "Uncategorized"
    pub commands: Vec<Command>,    // order matters (display order inside a category)
}
```
Constants: `DEFAULT_CATEGORY = "Uncategorized"`, `DEFAULT_TITLE = "Untitled"`.

### 3.2 Loading one entry (`Command::from_value`)
Reference: `from_dict` in `spec_check.py`. Golden: `golden/model_cases.json`.

- `normalize_name(v)`: `None`/null becomes `""`, otherwise split on whitespace and rejoin with single spaces.
- `as_text(v, default)`: null becomes `default`; a string stays unchanged; a number becomes its JSON text (`42` becomes `"42"`, `3.5` becomes `"3.5"`); a bool becomes `"true"`/`"false"`; an array or object becomes compact JSON.
- `title` = `as_text(title,"Untitled").trim()`, or `"Untitled"` if empty.
- `category` = `normalize_name(category)`, or `"Uncategorized"` if empty.
- `description`, `command`, `notes` = `as_text(v)` with **no trimming**.
- `kind`: `as_text(kind,"command").trim().to_lowercase() == "url"` gives `Url`, anything else gives `Command`.
- `keywords` = merge of `keywords` then `tags` (legacy alias): each source may be a comma-separated string or an array. Other types are ignored. Each item goes through `as_text().trim()`. Empty items are dropped. Duplicates are dropped ignoring case, keeping the first spelling and order.
- `extra` = every key not in `{category,title,description,command,notes,kind,keywords,tags}`, in input order, values untouched.
- The value must be a JSON object, otherwise it is an error ("Entry N is not an object").

### 3.3 Writing one entry (`Command::to_value`)
Key **order is part of the contract** (byte-exact saves):
1. `category` = `normalize_name(category)` or default
2. `title` = title or default
3. `description`, 4. `command`, 5. `notes`
6. `kind: "url"`, **only** when kind is Url
7. `keywords: [...]`, **only** when non-empty
8. then each `extra` key in order, **skipping any key already written**

### 3.4 File shape
```json
{
  "categories": ["Video", "Git", "Uncategorized"],
  "commands": [ { "category": "Video", "title": "...", "description": "", "command": "", "notes": "" } ]
}
```
Serialization: 2-space indent, non-ASCII characters written as-is (no `\uXXXX` escapes), `": "` after keys, trailing newline, empty arrays as `[]`. In `serde_json` use `to_writer_pretty` with `preserve_order` enabled (feature `preserve_order`). The default pretty format matches. Verify with `golden/load_cases.json`.

---

## 4. Category rules (`categories.rs`)

Comparison key of a name = `normalize_name(name).to_lowercase()`. "Same category" means same key. Stored spelling is the registry's spelling.

| Function | Rule |
|---|---|
| `find_name(cats, name) -> Option<&str>` | first registry entry with the same key |
| `validate_new_name(name, cats, current: Option) -> Result<String>` | normalized empty gives Err `Category name cannot be empty.` If it exists: Ok(normalized) when `current` has the same key (case-only rename), otherwise Err `Category "<existing>" already exists.` |
| `add_category(cats, name)` | validate then push; return the normalized name |
| `merge_categories(stored, commands) -> Vec<String>` | 1) normalize each stored name, drop empties, drop same-key duplicates (first wins, order kept). 2) For each command in order: name = normalized category or default; if absent from the result, append it; **set `command.category` to the registry spelling**. 3) If `Uncategorized` (same key) is absent, append it at the end |
| `commands_in(cmds, cat)` / `count_commands` | entries whose category has the same key, in stored order |
| `delete_category(cats, cmds, name, fallback="Uncategorized")` | not found: Err `Category "<n>" does not exist.` Same key as fallback: Err `"Uncategorized" cannot be deleted.` Otherwise remove it from the registry, ensure the fallback exists (append if missing), re-point its entries to the fallback, return the fallback's stored name |
| `move_category(cats, name, delta) -> bool` | swap with neighbor at index+delta. False if not found or out of range |
| `rename_category(cats, cmds, old, new)` | (no UI, but implement and test) not found: Err; validate with `current = stored_old`; replace in place; re-point entries |

`group_by_category` / `ranked_groups` are in SPEC 7.8.

Example: stored `["B","A"]`, commands in `a` and `b` become registry `["B","A","Uncategorized"]` with entry categories rewritten to `A` and `B`.

---

## 5. Storage (`storage.rs`)

```rust
pub struct CommandStore { path: PathBuf }
impl CommandStore {
    pub fn load(&self) -> Result<CommandDatabase, StorageError>;
    pub fn load_or_create(&self) -> Result<CommandDatabase, StorageError>;
    pub fn save(&self, db: &CommandDatabase) -> Result<(), StorageError>;
}
```

**load** reads UTF-8 text and then:
1. Not valid JSON: `Parse` error.
2. Top level not an object: error.
3. `commands` missing or not an array: error.
4. `categories` present but not an array, or containing a non-string: error. Missing is fine (empty).
5. Any command item that is not an object: error naming its 1-based index.
6. Build entries (3.2), then `categories = merge_categories(stored, &mut commands)`.

Error messages MUST include the file path and be readable by a non-programmer. Test cases: `golden/load_cases.json`.

**load_or_create**: call `load`. If it fails and the path **does not exist**, create parent directories, save an empty database (`categories = ["Uncategorized"]`, no commands), and return it. If the file exists but is bad, return the error and touch nothing.

**save** (atomic):
1. `categories = merge_categories(db.categories, db.commands)` first. Do not mutate the caller's db. Work on a clone.
2. Create parent directories if missing.
3. `tempfile::NamedTempFile::new_in(parent)`, write the serialized text (3.4), flush, `sync_all()`.
4. If the target exists, copy its permission bits onto the temp file. If it does not, use the platform default (on Unix 0o644, not tempfile's default 0o600).
5. `persist(target)` (atomic rename; replaces the target also on Windows).
6. On any failure the temp file is removed, the original is untouched, and a `Write` error is returned.

---

## 6. Settings and file locations

### 6.1 Directories (crate `directories`, `ProjectDirs::from("", "", "quick-help")`)
| Item | Location |
|---|---|
| `settings.json` | `config_dir()` (Linux `~/.config/quick-help`, macOS `~/Library/Application Support/quick-help`, Windows `%APPDATA%\quick-help\config`) |
| Default `commands.json` | `data_dir()/commands.json` |
| Lock file | `std::env::temp_dir()/quick-help-center.lock` |

### 6.2 `settings.json`
```json
{
  "version": 1,
  "commands_path": "/home/me/Dropbox/commands.json",
  "remember_last_category": true,
  "last_category": "Git"
}
```
- `commands_path` is optional or null (use the default). If it starts with `~` expand the home dir. A relative value is resolved against the directory containing `settings.json`.
- `remember_last_category` is an optional boolean (default `false`). When true, the category named by `last_category` is selected on the overview at the next launch. Both keys are omitted while unset.
- Unknown keys are preserved on save. Unreadable or invalid settings file: treat as defaults, and show a non-blocking notice in the status bar. Do not delete it.
- Written atomically, same helper as 5.

### 6.3 Resolution order for the commands file (`resolve_data_file`)
1. env var `QUICK_HELP_DATA` (non-empty), mainly for tests and scripting
2. `settings.json` `commands_path`
3. default path from 6.1

Env var `QUICK_HELP_LOCK` overrides the lock-file path. Relative env values are resolved against the current directory.

### 6.4 Settings page behavior
- Shows the current path, the source of the value ("default", "settings", or "environment override", which is read-only), and whether the file exists.
- Buttons: **Choose location…** (native save-file picker, `rfd`), **Reveal in file manager** (`open` on the parent dir), **Reset to default**, **Reload from disk**.
- Changing the path, when the old file exists and the new path does not, asks: **Move** / **Copy** / **Use new location (start empty)** / **Cancel**.
  - Move or Copy: write the current in-memory database to the new path with `save`. Move then removes the old file only after the new file was written successfully.
  - If the new path **already exists**, ask: **Use that file** (load it) / **Overwrite it with the current data** / **Cancel**. Never overwrite without that explicit choice.
- After a successful change write `settings.json`, reload the database, and return to the main view.
- **Startup** section: checkbox **Remember the last viewed category between launches** (default off). Within a session the category is always kept selected when going back; this option also restores that selection on the next launch.
- Disabled with a hint when `QUICK_HELP_DATA` is set.

### 6.5 First-run adoption of a legacy install
If `settings.json` does not exist **and** the default `commands.json` does not exist **and** a `commands.json` exists next to the executable, show a one-time dialog: **Use the existing file at <path>** / **Start fresh**. "Use existing" writes `settings.json` with that path. "Start fresh" creates the default empty database.

---

## 7. Search engine

Reference implementation: `tools/spec_check.py` (functions `tokenize`, `parse_query`, `word_score`, `ratio`, `match_score`, `search`, `ranked_groups`, `spans`). Goldens: `search_cases.json`, `fuzzy_cases.json`, `span_cases.json`. Port exactly.

### 7.1 Query parsing
```rust
pub struct Query { pub raw: String, pub tokens: Vec<String>, pub tags: Vec<String>, pub pattern: Option<regex::Regex> }
impl Query { pub fn is_empty(&self) -> bool { tokens.is_empty() && tags.is_empty() && pattern.is_none() } }
pub fn parse_query(raw: &str) -> Query
```
Steps (see `tokenize`/`parse_query`):
1. **Tokenize** by whitespace, honoring quotes (`"` or `'`): a quote **opens** only if the current token is empty or ends with `:`. If `quote == ch` it closes (the quote char is dropped). Otherwise the character is literal.
2. For each token: if its first 4 chars lowercase equal `tag:` **and** its length > 4: the tag is `token[4..].trim().to_lowercase()`; push it if non-empty and do **not** add the token to words (an empty tag is discarded). Everything else goes to `words`.
3. No words: query with only tags.
4. `joined = words.join(" ")`.
   - If `joined` starts with `re:` (any case): `pattern_text = joined[3..].trim()`, flags empty.
   - Else slash syntax: `joined` starts with `/`, contains a **last** `/` at index > 0, and everything after the last `/` is only ASCII lowercase letters (possibly none). Then `pattern_text = joined[1..last]`, `flags_text = joined[last+1..]`.
5. If `pattern_text` or `flags_text` is non-empty, compile the regex. Flags (case-insensitive): `i` is case_insensitive, `m` is multi_line, `s` is dot_matches_new_line, `x` is ignore_whitespace. An unknown flag or a compile error **falls back to literal**: `tokens = tokenize(if slash_syntax { joined } else { pattern_text })`, keeping the tags. On success: `tokens = []`, `pattern = Some(re)`.
6. Else if `joined` starts with `re:` (bare `re:` with empty pattern): no word constraint (tags only).
7. Else literal: `tokens = words`.

Use `RegexBuilder` with `size_limit(1 << 20)` and `dfa_size_limit(1 << 22)`. Rust's `regex` has no lookaround or backreferences, so such patterns fall back to literal. This is accepted (SPEC 14).

Cache the last parsed query in the app state, so unchanged text isn't re-parsed per frame.

### 7.2 Fields
Per entry: `title`, `category`, `description`, `command`, `notes`, and `tags = keywords.join(" ")`.
`haystack = [title, category, description, command, notes, tags].join(" ")`.

### 7.3 `word_score(text, needle, weight, fuzzy) -> f64`
Lowercase both with `to_lowercase()`. If either is empty: 0.
1. `hay == word`: `weight`
2. `word` occurs in `hay` at a position `i` where `i == 0` or the char before is **not** a word char (`char::is_alphanumeric() || '_'`): `weight * 0.8`
3. `word` is a substring of `hay`: `weight * 0.45`
4. If `fuzzy` and `word.chars().count() >= 4`: for each maximal run of word chars in `hay` (`candidate`) with at least 3 chars: if `ratio(word, candidate) >= 0.82`: `weight * 0.22`
5. Else 0.

**`ratio(a, b)`** is Ratcliff/Obershelp (Python `difflib.SequenceMatcher(None, a, b).ratio()`): operate on `Vec<char>`. `ratio = 2*M/(len(a)+len(b))`, with `M` the sum of sizes of matching blocks found by recursively taking the longest common contiguous block (ties: smallest index in `a`, then smallest index in `b`, implemented by a strict `>` comparison while scanning `i` outer, `j` inner), then recursing on the left and right remainders. Both empty gives 1.0. See `ratio` in `spec_check.py`. Test: `golden/fuzzy_cases.json` (tolerance 1e-9). No autojunk heuristic is needed (words are short).

### 7.4 `match_score(command, query) -> f64` (0 = no match)
Weights: title 100, tags 70, category 45, description 30, command 20, notes 10.
`CROSS_FIELD_REGEX_BASELINE = 10 * 0.25 = 2.5`.

If the query is empty: 0.

**Regex query** (`pattern` is Some):
- `matched[field] = pattern.is_match(field_text)` for all six fields.
- No field matched **and** the pattern does not match the haystack: return 0.
- `field_total = sum(weight[f] * 0.6 for matched fields)`.
- If `field_total > 0`: `total += field_total`, and if the title matched `total += 100 * 0.2`. Else (haystack-only match) `total += 2.5`.

**Literal tokens**: for each token:
- `best = word_score(title, token, 100, fuzzy=true)`
- for each keyword `k`: `best = max(best, word_score(k, token, 70, fuzzy=true))`
- for `category`, `description`, `command`, `notes`: `best = max(best, word_score(field, token, weight, fuzzy=false))`
- `best <= 0`: return 0 (AND semantics). Else `total += best`.

**Phrase bonus**: only if there are 2 or more tokens: `phrase = tokens.join(" ").to_lowercase()`; if the lowercased title contains it: `total += 100*0.3`; else if any lowercased keyword contains it: `total += 70*0.3`.

**Tag filters**: for each tag filter, if no keyword has `word_score(keyword, tag, 1.0, fuzzy=true) > 0`: return 0; else `total += 10`.

Regex queries have no tokens, so only tag filters can follow the regex block.

### 7.5 `search_commands(commands, query) -> Vec<usize>`
Returns indices. Empty query returns all indices in order. Otherwise keep entries with score > 0 and **stable-sort by score descending** (ties by original index ascending).

### 7.6 Highlight spans (`spans(text, query) -> Vec<(start,end)>`)
- Empty text gives none.
- Regex query: every non-empty `find_iter` match.
- Literal: for each token, every non-overlapping case-insensitive literal occurrence (`RegexBuilder::new(&regex::escape(token)).case_insensitive(true)`), non-empty.
- Sort, then merge spans that overlap **or touch** (`start <= previous_end`).
- Fixtures give **character** indices. Rust `find_iter` yields byte offsets. Convert for tests; the UI may keep bytes and slice at those offsets (they are on char boundaries).

### 7.7 Performance rules (do not change results)
Precompute per entry once at load: lowercase versions of the six fields and a lowercase keyword list (`SearchIndex`). Rebuild after any edit. Avoid allocations in the scoring loop. Fuzzy runs last and only for needles of 4+ chars. See SPEC 13.

### 7.8 Grouping (`ranked_groups(commands, indices, registry) -> Vec<(String, Vec<usize>)>`)
1. Create an ordered map seeded with every registry category (empty lists), keyed by comparison key.
2. For each index in ranked order, push into its category's list (create a new group, using the entry's own spelling, if unseen).
3. `best_rank[category]` = position of the first (best) result in that category.
4. Drop empty groups. **Sort groups by `best_rank` ascending** (best-ranked group first). Entries inside a group keep ranked order.

Used for Search mode. Overview and Category modes use the registry order / stored order directly.

---

## 8. Application lifecycle

```
main():
  1. resolve settings + data path (6.3)
  2. acquire single-instance lock (8.1); if held by another process: exit(0) silently
  3. maybe show first-run adoption dialog (6.5)
  4. store.load_or_create():
        Ok(db)  -> open MainView with db
        Err(e)  -> open ErrorView (8.2)
  5. run the UI loop until the window closes
  6. release lock; exit(0)
```

### 8.1 Single instance
Exclusive, non-blocking advisory file lock on the lock file (crate `fs4`, or `fd-lock`; check the docs for the current API). Keep the handle alive for the whole process. If the lock is held: exit code 0 with no window. If the lock file cannot be created (permissions): continue **without** locking (do not crash).

### 8.2 ErrorView (database failed to load)
A full-window message: title `Could not load your commands`, the error text (with path), and buttons **Retry**, **Choose another file…** (writes `settings.json`), **Open folder**, **Quit**. Nothing here ever writes to the failing file.

### 8.3 Exit
Close button, `Esc` on the main view with an empty search box, and OS close all end the process. On Linux, if something was copied this session, see 11.2.

### 8.4 Benchmark hook
If env `QUICK_HELP_EXIT_AFTER_FIRST_FRAME=1`, the app exits right after the first frame is presented, and prints `first_frame_ms=<n>` (time since `main()` started) to stderr. Used for startup measurement (SPEC 13).

---

## 9. Main view UI

### 9.1 Window
`ViewportBuilder`: inner size 900x590, `with_resizable(false)`, always on top, centered, title `Quick Help Center`. Verify the exact builder methods in the installed eframe version. If centering needs a manual position, compute it from the monitor size.

### 9.2 Layout
```
+---------------------------------------------------------------+
| Quick Help Center                                [ Configure ] |
| [ Search titles, tags, commands…  re:regex  tag:name        ] |
| +-----------------------------+  +---------------------------+ |
| | results list (~45% width)   |  | detail pane (scrollable)  | |
| |                             |  |                           | |
| +-----------------------------+  +---------------------------+ |
| status text                     Enter Copy  ↑↓ Browse  Esc    |
+---------------------------------------------------------------+
```
Left pane about 410 px and right pane the rest. Both scroll vertically. Detail pane never scrolls horizontally (text wraps).

### 9.3 Search box
Placeholder `Search titles, tags, commands…  re:regex  tag:name`. Hover text: `All words must match. Use "quoted phrases", re:pattern (or /pattern/i) for regex, and tag:name to filter by tag.` Re-run the search on **every text change**. Grab focus on the first frame and on `Ctrl/Cmd+F`.

### 9.4 Results list modes
State: `search_text`, `active_category: Option<String>`, `rows: Vec<Row>`, `selected: Option<usize>`.
```rust
enum Row { CategoryHeader{name,count}, Category{name,count}, Back, Entry{index} , Empty }
```
Only `Category`, `Back` and `Entry` rows are selectable.

**Search mode** (query has non-whitespace): run `search_commands`, group with `ranked_groups` using the registry. Per group a header (`name` + count badge), then entry rows. Auto-select the first entry row. Zero matches: a single non-selectable empty row.

**Category mode** (empty query and `active_category` is set): a Back row, a header (`name`, count), then that category's entries in stored order. Auto-select the first entry (if any).

**Overview mode** (empty query, no active category): one `Category` row per registry category, in registry order, with `N item(s)` (singular `1 item`). No auto-selection, except after returning from a category (Back row or `Alt+←`): that category's row stays selected so `Enter` reopens it. Detail pane shows the welcome text.

Row visuals:
- **Entry row**: title (bold; highlighted spans underlined and tinted when searching), a `CLI` or `URL` badge at the right, a one-line monospace snippet (command trimmed, newlines replaced by `  ;  `, truncated with an ellipsis; highlighted when searching), then the description (dimmed, wrapped).
- **Category row**: folder glyph (optional), name, `N item(s)` badge, chevron `›`.
- **Back row**: `‹ All categories` (dimmed).
- Selected row uses the theme's selection color.

Interactions:
- Click a **Category** row: set `active_category`, clear the search text, rebuild. Click **Back**: clear `active_category`, rebuild, and select the category just left. Click an **Entry**: select it. `Alt+←` in Category mode does the same as clicking **Back**.
- Changing the search text always rebuilds the rows. Clearing the text returns to Category or Overview mode (per `active_category`).
- After Save in Configure: `active_category = None`, search cleared, overview shown.
- Do the navigation as a **deferred action applied once per frame** (collect `Action`s while drawing, apply after). Never mutate the row list while iterating it.

### 9.5 Detail pane
When an entry is selected:
1. Title (large, bold, wrapped)
2. Badges row: category badge, kind badge (`CLI Command` or `Web Link`), a chip per keyword shown as `#keyword`
3. Actions: **Copy Command** (primary; disabled if `command` is empty) and **Open in Browser** (only for URL entries)
4. `Description` heading, then the text (selectable, wrapped)
5. `Command / Snippet` heading, then a monospace read-only multi-line box (min height about 90 px, scrolls)
6. `Notes & Tips` card, **only if notes are non-blank**, with selectable wrapped text

When nothing is selected (overview): title `Quick Help Center` and welcome text:
```
Browse categories on the left or search above to quickly copy commands, scripts, and tool reference links.

Keyboard Shortcuts:
 • ↑ / ↓ : Navigate items in list
 • Enter : Copy selected command to clipboard
 • Alt + ← : Go back to the category list
 • Ctrl + F : Focus search bar
 • Esc : Clear search / Close window
 • Ctrl + , : Open Configure
```
(Use `Cmd` for `Ctrl` and `Option` for `Alt` on macOS.) With no matches: title `No matching commands`, text `Try another keyword, tool name, or category.`

**Copy**: put `command` on the clipboard (see 11.2), set the button label to `Copied!` with a success style for 1.5 s (request a repaint after 1.5 s), and set the status text `Copied to clipboard`. Selecting another entry resets the button immediately.
**Open**: see 11.3.

### 9.6 Status bar texts
| Situation | Text |
|---|---|
| Overview | `{C} categories · {N} entries` |
| Category mode | `{n} entries in {category}` |
| Search with results | `{m} matching of {N} total entries` |
| Search, no results | `0 matches for '{query trimmed}'` |
| After copy | `Copied to clipboard` |
| After save | `Saved changes` |
| Settings notice | any short message (e.g. settings file unreadable) |

Message statuses (`Copied…`, `Saved…`) stay until the next rebuild of the list.
Right-aligned hint: `Enter Copy   ↑↓ Browse   Alt+← Back   Ctrl+F Search   Esc Close` (`Cmd+F` on macOS; `Option+←` on macOS).

### 9.7 Empty-search row
Title `No commands found for '<query trimmed>'`, hint `Press Esc to clear search, or browse categories.`

---

## 10. Configure view

Configure **replaces the main view in the same window** (no second window). It works on `ConfigState { db: CommandDatabase /* clone */, page: Page, ... }`. Nothing touches the disk until Save.

```rust
enum Page { Categories, Commands{category: String}, Editor{category: String, index: usize /* index into db.commands */}, Settings }
```

### 10.1 Navigation
- Header on every page: back control (`‹ Categories`, `‹ Commands`, or `‹ Back`) and a breadcrumb. Bottom bar on **every** page: **Cancel** and **Save Changes** (primary).
- `Esc`: Editor to Commands to Categories; on Categories it asks nothing and acts like Cancel **only if nothing changed**, otherwise ignores (so edits aren't lost by accident).
- **Cancel** discards the clone and returns to the main view unchanged. If there are unsaved changes, confirm first (`Discard your changes?`).
- **Save Changes**: apply normalization (10.6), call `store.save(&db)`. On error show a modal error `Could not save <path>` plus the error detail and stay in Configure. On success, replace the main view's data, reset the main view (overview), and set the status `Saved changes`.

### 10.2 Categories page
- Title `Command Categories`, hint `Select a category to view and edit its commands, or add a new category.`
- Button `+ Add Category`: modal prompt `New category` / `Category name:` with OK/Cancel; validate with `validate_new_name`; on error show a modal `Could not create category` + message and stay. On success select the new category and open its Commands page.
- List: one row per category with a folder glyph, name, `N command(s)` badge, a `›`, and a **Delete** button (disabled for `Uncategorized`).
- **Single click selects, double click opens** the Commands page for that category.
- **Up / Down** buttons (enabled by selection and position) call `move_category`; keep the selection on the moved item.
- **Delete** asks for confirmation: title `Delete category "<name>"?`, detail `It has no commands.` or `Its N command(s) will move to Uncategorized.`; buttons **Cancel** (default) and **Delete**. On confirm call `delete_category`.
- A **Settings** button in the header opens the Settings page.

### 10.3 Commands page
- Breadcrumb `‹ Categories › Commands in <category>`, count badge `N command(s)`.
- List rows: title, kind badge (`CLI`/`URL`), one-line snippet (first non-empty line of the command), description.
- Empty category: card `No commands in this category yet` / `Click '+ Add' below to create your first command.`
- Buttons: **+ Add**, **Configure** (opens the Editor), **Up**, **Down**, **Delete**.
  - Enabled only with a selection; **Up** disabled at the top, **Down** at the bottom.
  - Single click selects, **double click** opens the Editor.
- **+ Add**: append `Command { category, title: "New command", .. }` to `db.commands`, open the Editor on it, focus and select-all in the title field.
- **Up/Down**: swap the entry with its neighbor **within the category**: take the visible list of this category's entries, find the two entries, and swap their positions in the global `db.commands` vector. Keep the moved entry selected.
- **Delete**: confirm (`Delete command "<title>"?` / `It will be removed from <category>.`). After removal select the entry now at the same visible index, or the previous one if it was last, or nothing if the category is empty.
- Footer tip: `Tip: Double-click any command to configure its details.`

### 10.4 Editor page
Header `‹ Commands › Configure · <title>`. Three cards:
1. **General Information**: `Category` (read-only, labeled `fixed`), `Type` (combo: `Shell Command` / `Web Link (URL)`), `Title` (single line, placeholder `e.g. Convert MP4 to GIF`), `Description` (multi-line, about 60 px min).
2. **Command / Action**: `Command / URL` (monospace multi-line, about 80 px min).
3. **Tags & Notes**: `Tags / Keywords` (single line, `comma separated`, placeholder `e.g. ffmpeg, video, gif, convert`), `Notes` (multi-line, about 70 px).

Text fields edit a **string buffer** in `EditorState`. Leaving the editor (Back, Save, switching entries) **commits** the buffers into the entry (10.6).

### 10.5 Settings page
As in SPEC 6.4.

### 10.6 Commit/normalization (used by editor leave and Save)
- `title`: trim, empty becomes `Untitled`
- `description`, `command`, `notes`: **trim** surrounding whitespace
- `keywords`: split the buffer on `,`, trim each, drop empties, and **dedupe ignoring case** (keep the first). This differs from the original on purpose (SPEC 14)
- `kind` from the combo
- `category`: `normalize_name`, empty becomes default (read-only in the UI, so unchanged)
- finally `merge_categories` (done by `save`)

---

## 11. Platform behavior

### 11.1 Fonts, theme
- Follow the OS light/dark preference (check the eframe option for system theme).
- egui's default fonts have partial emoji coverage and no CJK. Do not rely on emoji alone: every control has a text label. Load a system fallback font at startup if available (keep startup fast: load lazily, skip if the file is missing). The Linux candidates are `/usr/share/fonts/**/NotoSansCJK*`, Windows `C:\Windows\Fonts\msyh.ttc`/`YuGothM.ttc`, macOS `/System/Library/Fonts/PingFang.ttc`; verify existence before reading.
- Highlighted spans: underline plus a tinted background or accent color (egui has no bold by default).

### 11.2 Clipboard
Use `arboard` (or egui's `ctx.copy_text` if it proves sufficient on all three OSes). **Linux trap**: with X11/Wayland the clipboard contents are owned by the process; when it exits and no clipboard manager is running, the copied text is lost. Implement in `clipboard.rs`:
- On Windows and macOS: set the text and you're done.
- On Linux: remember the last copied text. When the window closes, if text was copied this session, **spawn a detached child** of the same executable with the hidden flag `--hold-clipboard`, pass the text on its stdin, and exit the parent. The child sets the clipboard with arboard's `SetExtLinux::wait()` (blocks until another app takes ownership), then exits. It shows no window, ignores the single-instance lock, and has a safety timeout of 10 minutes. Make sure the child detaches (new session/process group; null stdout and stderr).

### 11.3 Opening links (`links.rs`)
Use the `open` crate. **Hardening (intentional deviation)**: normalize the URL by trimming. If it has no scheme (`://` absent and not `mailto:`), prefix `https://`. Only open schemes `http`, `https`, `mailto`, `ftp`. Otherwise do nothing and set the status text `Unsupported link: <scheme>`. Never pass the string to a shell.

### 11.4 Window flags caveats
Always-on-top and centering are best-effort. Wayland compositors may ignore them. Do not fail if unsupported.

### 11.5 Windows
`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` so no console flashes. Because stderr is unavailable then, user-visible problems go through the UI (ErrorView, status bar).

---

## 12. Dependencies (add with `cargo add`; verify APIs)

| Purpose | Crate | Notes |
|---|---|---|
| GUI | `eframe` (egui) | default features minimal; pick the glow or wgpu backend after the T1 spike (prefer the one with the faster first frame) |
| JSON | `serde`, `serde_json` (feature `preserve_order`) | |
| Regex | `regex` | |
| Atomic write | `tempfile` | |
| Errors | `thiserror` | |
| Dirs | `directories` | |
| File picker | `rfd` | |
| Clipboard | `arboard` | |
| Open links | `open` | |
| File lock | `fs4` (or `fd-lock`) | |
| Dev: tests | `serde_json` (fixtures), `proptest` (optional), `tempfile` | |

Core crate dependencies: `serde_json`, `regex`, `tempfile`, `thiserror`, `directories`. **Nothing else.**

---

## 13. Performance targets

Informational targets, measured on a mid-range laptop, release build:

| Metric | Target |
|---|---|
| Time to first frame (`first_frame_ms`) | under 200 ms, ideally under 100 ms |
| Release binary size | under 20 MB with `strip = true` |
| Search keystroke latency, 5,000 entries, literal query | under 10 ms |
| Search keystroke latency, 5,000 entries, regex query | under 20 ms |

Release profile: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
Startup hygiene: load the database before creating the window if it is fast (it is); build the `SearchIndex` once; do not load fonts or the file picker until needed; avoid synchronous work in the first frame beyond drawing.
Provide timing as an informational example binary (`cargo run --release --example bench_search`), not as a pass/fail test. Do not fail CI on timing.

---

## 14. Intentional deviations from the original

| # | Original | New | Reason |
|---|---|---|---|
| 1 | Python `re` (lookaround, backrefs) | Rust `regex` (none of those) | Linear time, no timeout code; those patterns fall back to literal search |
| 2 | Regex timeout (50 ms/500 ms) and the "timed out" UI | Removed | Not needed |
| 3 | Search focus moves into the list on Down | Focus stays in the search box; Up/Down move the selection | Simpler and faster to use |
| 4 | `.env` + `QUICK_HELP_DATA` | `settings.json` + Settings page (env var kept as an override) | User friendliness |
| 5 | `/tmp` lock and `flock` | Cross-platform lock file | Windows/macOS |
| 6 | `xdg-open` with any string | `open` with an allowed-scheme list | Safety |
| 7 | F1 hint in the UI, XFCE binding | Removed; README explains binding per OS | No global hotkey |
| 8 | Keywords typed in the form were not deduped | Deduped ignoring case | Consistency with load |
| 9 | Save error said `commands.json` | Shows the real path | Clarity |
| 10 | Python `str()` on non-string values | JSON text (SPEC 3.2) | Portable. Golden cases avoid bools |
| 11 | Configure was a separate modal dialog (780x700) | Same-window view | Simple and portable (window is 590 high) |
| 12 | `casefold()` | `to_lowercase()` | No std equivalent; fixtures avoid affected characters (e.g. `ß`) |

---

## 15. Golden fixtures: format and use

All under `golden/`. Generated from the original app. **Read-only.**

| File | Content | Test |
|---|---|---|
| `sample_commands.json` | Raw input database (23 entries; registry `Video, Git, Web, System, Uncategorized`) with edge cases: legacy `tags`, duplicate/mixed-case keywords, case-variant categories, unknown keys, URL entries, Unicode, multi-line commands | `load` it |
| `sample_loaded.json` | The same database after load + `save` normalization (`categories`, `commands`) | Search tests run over **its `commands`**; indices in other fixtures refer to this list |
| `model_cases.json` | `{input, output}` for `from_value` then `to_value`; compare as JSON **including key order** | `golden_model.rs` |
| `load_cases.json` | Whole-file cases: `input` (or `input_text`), `error`, `categories`, `saved_text` | load then save must produce `saved_text` byte for byte; error cases must return `Err` and leave the file untouched |
| `search_cases.json` | 90 queries: `parsed` (tokens, tags, pattern), `results` (index, title, score, in ranked order), `groups` | order must match **exactly**; scores within 1e-3; parsed tokens/tags/pattern must match |
| `fuzzy_cases.json` | `{a, b, ratio}` | `ratio(a,b)` within 1e-9 |
| `span_cases.json` | `{text, query, spans}` (char indices) | exact |

Notes for `search_cases.json`:
- `parsed.regex_flags` is **informational**. Check it only for queries that use slash syntax (`/…/flags`). For `re:(?i)git` Python reports flag `i` from the inline flag, which Rust does not expose. Skip that field there.
- For an empty query, `results` lists every entry in order with score 0. Do not score it.
- `groups` is `[ [category, [indices...]], ... ]` as produced by `ranked_groups` over the registry in `sample_loaded.json`.
- `tools/spec_check.py golden` runs a complete, independent Python implementation against all of these. Use it to cross-check intermediate values while debugging.

Beyond the goldens, write Rust unit tests for: category operations (SPEC 4 table, each Err message), settings resolution (env over settings over default, `~`, relative paths), `Command` edge cases, and property tests that `search_commands` never panics for arbitrary Unicode queries and that every span lies on a char boundary.
