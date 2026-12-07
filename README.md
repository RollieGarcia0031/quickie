# Quick Help Center

Quick Help Center is a small, cross-platform desktop popup for searching a personal database of shell commands, notes, and links. Bind the executable to a keyboard shortcut in your operating system; each activation starts a fresh process, and closing the window exits it.

## Install

### Ubuntu / Debian (via Launchpad PPA)

```bash
sudo add-apt-repository ppa:rollie-garcia0031/quickie
sudo apt update
sudo apt install quickhelp
```

### Linux (manual)

Download the executable for your operating system from the [GitHub Releases](https://github.com/RollieGarcia0031/quickie/releases) page and keep it somewhere permanent. The release provides Linux x86_64, Windows x86_64, and universal macOS (Apple silicon and Intel) builds. There is no installer; the first launch creates an empty database when one is not already present.

Make the downloaded executable available at a stable path, for example:

```sh
mkdir -p ~/.local/bin
cp quickhelp-linux-x86_64 ~/.local/bin/quickhelp
chmod +x ~/.local/bin/quickhelp
```

Run `~/.local/bin/quickhelp` once to confirm it opens. The application uses the system light or dark preference. On Wayland, the compositor may ignore the request to center the window or keep it on top.

### Windows

Save `quickhelp-windows-x86_64.exe` in a permanent folder and run it. To use the shortcut-key field built into Windows, create a shortcut to the executable, open **Properties**, and set **Shortcut key**. Windows assigns `Ctrl+Alt` to that shortcut. For more flexible hotkeys, use [PowerToys Keyboard Manager](https://learn.microsoft.com/windows/powertoys/keyboard-manager) or AutoHotkey.

### macOS

Move `quickhelp-macos-universal` to a permanent folder such as `/Applications`. The release is not signed or notarized. If Gatekeeper blocks this downloaded binary, remove its quarantine attribute after checking that you trust the download:

```sh
xattr -d com.apple.quarantine /Applications/quickhelp-macos-universal
```

Signing and notarization are future options. You can launch the executable directly or bind a shortcut through Shortcuts (assign a keyboard shortcut in the shortcut details) or an Automator Quick Action under **System Settings → Keyboard → Keyboard Shortcuts → Services**.

## Bind a keyboard shortcut

The app does not register a global hotkey itself. Configure your desktop environment to run the executable path when the chosen key is pressed:

- **XFCE:** **Settings Manager → Keyboard → Application Shortcuts → Add**, then enter the executable path and press the desired key.
- **GNOME:** **Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts → Add Shortcut**, then set the command to the executable path and choose a key.
- **KDE Plasma:** **System Settings → Shortcuts → Add New → Command or URL**, choose a name and executable path, then assign a key sequence.
- **Windows:** assign a shortcut key in the shortcut's **Properties**, or use PowerToys / AutoHotkey as described above.
- **macOS:** use a keyboard shortcut assigned to a Shortcuts action or an Automator Quick Action.

The popup is intended to appear on demand and close after use. Within the app, use Up/Down to browse, Enter to copy the selected command, `Alt+←` (Option+← on macOS) to go back from a category to the category list, `Ctrl+F` (or `Cmd+F` on macOS) to focus search, `Ctrl+,` / `Cmd+,` to open Configure, and Esc to close or go back.

## Data and settings

The database is a human-readable UTF-8 JSON file named `commands.json`. Settings are stored separately in `settings.json`.

| OS | `settings.json` | Default `commands.json` |
| --- | --- | --- |
| Linux | `$XDG_CONFIG_HOME/quick-help/settings.json` (normally `~/.config/quick-help/settings.json`) | `$XDG_DATA_HOME/quick-help/commands.json` (normally `~/.local/share/quick-help/commands.json`) |
| macOS | `~/Library/Application Support/quick-help/settings.json` | `~/Library/Application Support/quick-help/commands.json` |
| Windows | `%APPDATA%\quick-help\config\settings.json` | `%APPDATA%\quick-help\data\commands.json` |

The default database contains a category registry and a list of command objects. An entry can include `category`, `title`, `description`, `command`, `notes`, and `keywords`; links can use `"kind": "url"`. Unknown fields are preserved when entries are edited and saved. `golden/sample_commands.json` is a complete sample database.

### Process (multi-step) entries

An entry with `"kind": "process"` contains a `steps` array. Each step has a `kind` (`"command"` or `"text"`) and `text`:

```json
{
  "category": "Git",
  "title": "Release a patch",
  "description": "Tag and push a new patch version",
  "command": "",
  "notes": "",
  "kind": "process",
  "steps": [
    { "kind": "command", "text": "git fetch --all" },
    { "kind": "text",    "text": "Check the log looks clean before tagging." },
    { "kind": "command", "text": "git tag -a v1.2.3 -m \"v1.2.3\"" },
    { "kind": "command", "text": "git push origin v1.2.3" }
  ],
  "keywords": ["git", "release", "tag", "patch"]
}
```

- **Enter / Copy** on a process entry copies all *command* steps joined by newlines (text steps are skipped).
- The detail pane shows a numbered list with per-step copy buttons for commands and a `Copy All Commands` button.
- In Configure, choose **Process (multi-step)** as the type to add or reorder steps.

Use **Configure → Settings → Choose location…** to select a different database file, **Reveal in file manager** to open its containing folder, or **Reset to default** to return to the platform path. When changing locations, the app asks whether to move or copy the current data, start empty, use an existing file, or explicitly overwrite an existing file.

Going back from a category always keeps that category selected on the overview. The Settings page also has a **Remember the last viewed category between launches** checkbox (off by default); when enabled, the category you last opened is selected again the next time Quick Help starts. The choice and the category name are stored as `remember_last_category` and `last_category` in `settings.json`.

For scripts and testing, `QUICK_HELP_DATA` overrides the database location and `QUICK_HELP_LOCK` overrides the single-instance lock path. For example:

```sh
QUICK_HELP_DATA=/tmp/qh-test.json QUICK_HELP_LOCK=/tmp/qh-test.lock ./quickhelp
```

The environment database override is read-only in the Settings page. Normal saves are atomic. A malformed existing database is never silently replaced.

## Search

- Plain text searches titles, descriptions, commands, notes, and keywords. All query words must match.
- Use quotes for a phrase, such as `"git status"`.
- Use `tag:name` to filter by a keyword.
- Use `re:pattern` or `/pattern/flags` for a regular expression. Supported slash flags are `i` (case-insensitive), `m` (multiline), `s` (dot matches newlines), and `x` (ignore whitespace). For example, `/ffmpeg.*gif/i`.
- Invalid regular expressions and unknown flags fall back to literal search.

The regex engine is Rust's `regex` crate. It does not support lookaround or backreferences; those patterns fall back to a literal search. This differs from Python's `re` used by the earlier app.

## Migration from the Python app

The Rust app reads the JSON command database and does not need the Python application. If there is no settings file or default database and a valid `commands.json` is beside the executable, the first launch offers to adopt it. Otherwise, use **Configure → Settings → Choose location…** to select the old JSON file. Python `.env` configuration is not imported; choose a database path in Settings or set `QUICK_HELP_DATA` for a temporary override.

## Build from source

Install the stable Rust toolchain. On Linux, install the GUI build libraries listed in [CI](.github/workflows/ci.yml) (X11, OpenGL, XKB, and udev development packages). Then run:

```sh
cargo build --release -p quickhelp
```

Run the checks used in CI and the project acceptance checks with:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 tools/spec_check.py golden
cargo build --release -p quickhelp
```

### Building a Debian package

To build a Debian source package locally (requires debhelper, cargo, rustc, and build dependencies):

```sh
sudo apt install debhelper devscripts cargo rustc \
  libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev libx11-dev libxkbcommon-dev \
  libglib2.0-dev pkg-config libudev-dev

dpkg-buildpackage -S -sa
```

## Releases

Pushing a version tag such as `v1.0.0` builds platform binaries and publishes them with SHA-256 checksums to a GitHub Release. The **Release** workflow can also be run manually with `workflow_dispatch`; it builds the same three platform artifacts and exposes them as workflow artifacts without publishing a release.

The same tag push also triggers the **Build and Upload to Launchpad PPA** workflow, which builds source packages for Ubuntu and uploads them to the PPA at `ppa:rollie-garcia0031/quickie`.
