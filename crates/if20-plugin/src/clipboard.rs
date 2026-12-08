//! Text to and from the system clipboard, for COPY SOUND and PASTE SOUND and the agents' COPY
//! SETUP. baseview has no clipboard on Windows or Linux, so, as the CA-72 does
//! (`clipboard.rs` there), the system's own tools are run: `pbcopy` / `pbpaste` on macOS,
//! `clip` / PowerShell's `Get-Clipboard` on Windows, and on Linux `wl-copy` / `wl-paste` under
//! Wayland, then `xclip`, then `xsel`. Each is tried in turn until one works.
//!
//! Only on the editor's thread, never the audio thread: each call starts a process and waits
//! for it (a paste waits at most [`PASTE_PATIENCE`]).

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The longest a paste waits for its tool.
pub const PASTE_PATIENCE: Duration = Duration::from_secs(2);

/// The most text a paste reads.
pub const PASTE_MOST: usize = 512 << 10;

/// The tools that copy text, in the order tried.
fn copiers() -> Vec<(&'static str, Vec<&'static str>)> {
    if cfg!(target_os = "macos") {
        vec![("/usr/bin/pbcopy", vec![])]
    } else if cfg!(windows) {
        vec![("clip", vec![])]
    } else {
        let mut v = Vec::new();
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            v.push(("wl-copy", vec![]));
        }
        v.push(("xclip", vec!["-selection", "clipboard"]));
        v.push(("xsel", vec!["--clipboard", "--input"]));
        v
    }
}

/// The tools that paste text, in the order tried.
fn pasters() -> Vec<(&'static str, Vec<&'static str>)> {
    if cfg!(target_os = "macos") {
        vec![("/usr/bin/pbpaste", vec![])]
    } else if cfg!(windows) {
        vec![(
            "powershell",
            vec![
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-Clipboard -Raw",
            ],
        )]
    } else {
        let mut v = Vec::new();
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            v.push(("wl-paste", vec!["--no-newline"]));
        }
        v.push(("xclip", vec!["-selection", "clipboard", "-o"]));
        v.push(("xsel", vec!["--clipboard", "--output"]));
        v
    }
}

fn command(program: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up.
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Windows' `clip` reads UTF-16 with its byte-order mark (else it takes the console's code
/// page); everything else takes UTF-8.
fn encoded(text: &str) -> Vec<u8> {
    if cfg!(windows) {
        let mut v = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        v
    } else {
        text.as_bytes().to_vec()
    }
}

/// Puts `text` on the clipboard. `Err` names why when no tool could.
pub fn copy(text: &str) -> Result<(), String> {
    let bytes = encoded(text);
    let mut last = String::from("no clipboard tool");
    for (program, args) in copiers() {
        let child = command(program, &args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                last = format!("{program}: {e}");
                continue;
            }
        };
        let wrote = child
            .stdin
            .take()
            .map(|mut s| s.write_all(&bytes))
            .unwrap_or_else(|| Err(std::io::Error::other("no input")));
        match (wrote, child.wait()) {
            (Ok(()), Ok(status)) if status.success() => return Ok(()),
            (Err(e), _) => last = format!("{program}: {e}"),
            (_, Ok(status)) => last = format!("{program}: {status}"),
            (_, Err(e)) => last = format!("{program}: {e}"),
        }
    }
    Err(last)
}

/// The clipboard's text. `Err` names why when no tool could read it.
pub fn paste() -> Result<String, String> {
    let mut last = String::from("no clipboard tool");
    for (program, args) in pasters() {
        match run_for_text(program, &args) {
            Ok(text) => return Ok(text),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Runs a paste tool and reads what it prints (at most [`PASTE_MOST`] bytes, within
/// [`PASTE_PATIENCE`]).
fn run_for_text(program: &str, args: &[&str]) -> Result<String, String> {
    let mut child: Child = command(program, args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let mut out = child
        .stdout
        .take()
        .ok_or_else(|| format!("{program}: no output"))?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut out).take(PASTE_MOST as u64 + 1).read_to_end(&mut buf);
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < PASTE_PATIENCE => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program}: took too long"));
            }
            Err(e) => return Err(format!("{program}: {e}")),
        }
    };
    let buf = reader
        .join()
        .map_err(|_| format!("{program}: could not read"))?;
    if !status.success() {
        return Err(format!("{program}: {status}"));
    }
    if buf.len() > PASTE_MOST {
        return Err("the clipboard holds too much".into());
    }
    String::from_utf8(buf).map_err(|_| "the clipboard holds no text".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_text_is_utf16_with_its_mark_elsewhere_utf8() {
        let e = encoded("Aé");
        if cfg!(windows) {
            assert_eq!(e, vec![0xFF, 0xFE, 0x41, 0x00, 0xE9, 0x00]);
        } else {
            assert_eq!(e, "Aé".as_bytes());
        }
    }

    #[test]
    fn a_missing_tool_is_an_error_not_a_panic() {
        assert!(run_for_text("if20-no-such-clipboard-tool", &[]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_paste_tool_s_output_is_read_and_a_slow_one_given_up_on() {
        assert_eq!(
            run_for_text("/bin/sh", &["-c", "printf 'if20_sound = 1'"]).unwrap(),
            "if20_sound = 1"
        );
        assert!(run_for_text("/bin/sh", &["-c", "exit 3"]).is_err());
        let t = Instant::now();
        assert!(run_for_text("/bin/sh", &["-c", "sleep 10"]).is_err());
        assert!(t.elapsed() < PASTE_PATIENCE + Duration::from_secs(2));
    }
}
