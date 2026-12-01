//! Clipboard integration and Linux hold-clipboard helper (SPEC 11.2).

use std::io::Read;

/// Hidden flag used by the detached Linux clipboard holder child.
pub const HOLD_CLIPBOARD_FLAG: &str = "--hold-clipboard";

/// Sets clipboard text on the current platform.
///
/// On Linux, callers should also remember the text and spawn the hold child on exit.
pub fn set_text(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| e.to_string())
}

/// Spawns a detached child process that keeps the Linux clipboard alive after exit.
///
/// The text is passed on stdin. Errors are best-effort and intentionally ignored by caller.
///
/// Linux-only: X11/Wayland clipboards are owned by the process that set them, so they
/// vanish on exit. Windows and macOS keep clipboard contents in the OS.
#[cfg(target_os = "linux")]
pub fn spawn_hold_child(text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let exe = std::env::current_exe()?;
    let mut child = Command::new(exe);
    child
        .arg(HOLD_CLIPBOARD_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Detach into a new session/process group so parent exit does not kill it.
    unsafe {
        child.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    let mut child = child.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    Ok(())
}

/// Runs the hidden hold-clipboard child mode. Returns process exit code.
pub fn run_hold_child() -> i32 {
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        return 1;
    }
    if text.is_empty() {
        return 0;
    }

    let result = std::thread::spawn(move || -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            use arboard::{LinuxClipboardKind, SetExtLinux};
            let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
            clipboard
                .set()
                .clipboard(LinuxClipboardKind::Clipboard)
                .wait()
                .text(text)
                .map_err(|e| e.to_string())?;
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
            clipboard.set_text(text).map_err(|e| e.to_string())?;
            // Non-Linux shouldn't use this mode, but don't exit immediately.
            std::thread::sleep(std::time::Duration::from_secs(10 * 60));
            Ok(())
        }
    });

    match result.join() {
        Ok(Ok(())) => 0,
        _ => 1,
    }
}

/// Whether the current process should hold the clipboard instead of showing UI.
pub fn is_hold_child_mode(args: &[String]) -> bool {
    args.iter().any(|a| a == HOLD_CLIPBOARD_FLAG)
}
