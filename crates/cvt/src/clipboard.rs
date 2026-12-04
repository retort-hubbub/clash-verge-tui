//! Explicit user-initiated copies, using desktop tools or terminal OSC 52.

use std::io::{IsTerminal as _, Write as _};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Result, bail};
use base64::Engine as _;
use tokio::io::AsyncWriteExt as _;

/// Encode `text` as a terminal OSC 52 clipboard sequence, wrapped for tmux or
/// GNU screen when running inside a multiplexer.
#[must_use]
pub fn format_osc52(text: &str, in_tmux: bool, in_screen: bool) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
    let osc = format!("\x1b]52;c;{encoded}\x07");
    if in_tmux {
        // tmux DCS passthrough requires escaping the leading ESC inside the wrapped sequence.
        format!("\x1bPtmux;\x1b{osc}\x1b\\")
    } else if in_screen {
        format!("\x1bP{osc}\x1b\\")
    } else {
        osc
    }
}

async fn run_clipboard_tool(program: &str, args: &[&str], text: &str) -> bool {
    let operation = async {
        let mut cmd = tokio::process::Command::new(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn()?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| std::io::Error::other("clipboard stdin unavailable"))?;
        stdin.write_all(text.as_bytes()).await?;
        drop(stdin);
        child.wait().await
    };
    matches!(
        tokio::time::timeout(Duration::from_secs(3), operation).await,
        Ok(Ok(status)) if status.success()
    )
}

/// True means a terminal request was sent; terminals may refuse OSC 52.
pub async fn copy(text: &str) -> Result<bool> {
    if text.len() > 1024 * 1024 {
        bail!("copy exceeds the 1 MiB clipboard limit");
    }
    // On SSH, use the user's terminal clipboard, never the remote desktop.
    let remote =
        std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some();
    if !remote {
        #[cfg(target_os = "windows")]
        {
            let candidates: &[(&str, &[&str])] = &[
                (
                    "powershell",
                    &[
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; Set-Clipboard -Value ([Console]::In.ReadToEnd())",
                    ],
                ),
                ("clip.exe", &[]),
            ];
            for (program, args) in candidates {
                if run_clipboard_tool(program, args, text).await {
                    return Ok(false);
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let candidates: &[(&str, &[&str])] = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                &[
                    ("wl-copy", &["--type", "text/plain;charset=utf-8"]),
                    ("xclip", &["-selection", "clipboard"]),
                    ("xsel", &["--clipboard", "--input"]),
                ]
            } else if cfg!(target_os = "macos") {
                &[("pbcopy", &[])]
            } else if std::env::var_os("DISPLAY").is_some() {
                &[
                    ("xclip", &["-selection", "clipboard"]),
                    ("xsel", &["--clipboard", "--input"]),
                ]
            } else {
                &[]
            };
            for (program, args) in candidates {
                if run_clipboard_tool(program, args, text).await {
                    return Ok(false);
                }
            }
        }
    }
    let in_tmux = std::env::var_os("TMUX").is_some();
    let in_screen = std::env::var_os("STY").is_some();
    if in_tmux {
        let _ = run_clipboard_tool("tmux", &["load-buffer", "-"], text).await;
    }
    if !std::io::stdout().is_terminal() {
        bail!("clipboard requires a desktop clipboard tool or an OSC 52 terminal");
    }
    // Base64 prevents copied logs/configuration from injecting terminal escapes.
    let sequence = format_osc52(text, in_tmux, in_screen);
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(sequence.as_bytes())?;
    stdout.flush()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::format_osc52;

    #[test]
    fn osc52_formats_plain_tmux_and_screen_passthrough() {
        let plain = format_osc52("hello", false, false);
        assert_eq!(plain, "\x1b]52;c;aGVsbG8=\x07");

        let tmux = format_osc52("hello", true, false);
        assert_eq!(tmux, "\x1bPtmux;\x1b\x1b]52;c;aGVsbG8=\x07\x1b\\");

        let screen = format_osc52("hello", false, true);
        assert_eq!(screen, "\x1bP\x1b]52;c;aGVsbG8=\x07\x1b\\");
    }
}
