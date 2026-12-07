mod pty;
pub(crate) mod view;

use std::io::Write;
use std::num::NonZeroU16;
use std::sync::mpsc::{TryRecvError, TrySendError};

use anyhow::Result;
use portable_pty::{CommandBuilder, PtySize};
use vt100::{Callbacks, Parser, Screen};

use self::pty::Pty;

pub(crate) struct Terminal {
    parser: Parser<DeviceReplies>,
    pty: Option<Pty>,
    input_error: Option<&'static str>,
}

impl Terminal {
    pub(crate) fn spawn(command: CommandBuilder, wake: impl Fn() + Send + 'static) -> Result<Self> {
        let pty = Pty::spawn(command, PtySize::default(), wake)?;
        Ok(Self {
            parser: Parser::new_with_callbacks(
                Parser::DEFAULT_ROWS,
                Parser::DEFAULT_COLS,
                2000,
                DeviceReplies::default(),
            ),
            pty: Some(pty),
            input_error: None,
        })
    }

    pub(crate) fn update(&mut self) -> bool {
        let Some(pty) = &self.pty else {
            return false;
        };
        for _ in 0..32 {
            let reply = &mut self.parser.callbacks_mut().bytes;
            if !reply.is_empty()
                && let Err(TrySendError::Full(bytes)) = pty.input.try_send(std::mem::take(reply))
            {
                *reply = bytes;
                return true;
            }
            match pty.output.try_recv() {
                Ok(bytes) => self.parser.process(&bytes),
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.pty = None;
                    self.input_error = None;
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn is_running(&self) -> bool {
        self.pty.is_some()
    }

    pub(crate) fn input_error(&self) -> Option<&'static str> {
        self.input_error
    }

    fn screen(&self) -> &Screen {
        self.parser.screen()
    }

    fn resize(&mut self, rows: NonZeroU16, cols: NonZeroU16) {
        if self.screen().size() == (rows, cols) {
            return;
        }
        self.parser.set_size(rows, cols);
        if let Some(pty) = &self.pty {
            let _ = pty.resize.send(PtySize {
                rows: rows.get(),
                cols: cols.get(),
                pixel_width: 0,
                pixel_height: 0,
            });
        }
    }

    fn scroll(&mut self, rows: isize) {
        let offset = self.screen().scrollback().saturating_add_signed(rows);
        self.parser.screen_mut().set_scrollback(offset);
    }

    fn write(&mut self, bytes: Vec<u8>) {
        if let Some(pty) = &self.pty {
            self.input_error = match pty.input.try_send(bytes) {
                Ok(()) => None,
                Err(TrySendError::Full(_)) => Some("Terminal busy. Try typing again."),
                Err(TrySendError::Disconnected(_)) => Some("Terminal input closed."),
            };
            self.parser.screen_mut().set_scrollback(0);
        }
    }
}

#[derive(Default)]
struct DeviceReplies {
    bytes: Vec<u8>,
}

impl Callbacks for DeviceReplies {
    fn unhandled_csi(
        &mut self,
        screen: &mut Screen,
        first: Option<u8>,
        second: Option<u8>,
        params: &[&[u16]],
        command: char,
    ) {
        // ConPTY waits for this cursor report before it starts processing input.
        if (first, second, command) == (None, None, 'n') && params == [&[6][..]] {
            let (row, col) = screen.cursor_position();
            let (_, cols) = screen.size();
            let _ = write!(
                self.bytes,
                "\x1b[{};{}R",
                row + 1,
                (col + 1).min(cols.get())
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn replies_to_cursor_query_split_across_reads() {
        let mut parser = Parser::new_with_callbacks(
            Parser::DEFAULT_ROWS,
            Parser::DEFAULT_COLS,
            0,
            DeviceReplies::default(),
        );
        parser.process(b"\x1b[2;12H\x1b[6");
        parser.process(b"n");
        assert_eq!(parser.callbacks().bytes, b"\x1b[2;12R");
    }

    #[test]
    fn terminal_runs_interactive_child_until_exit() {
        #[cfg(windows)]
        let command = {
            let shell = crate::local_shell::available()
                .into_iter()
                .find(|shell| shell.label == "PowerShell")
                .expect("PowerShell installed on the test machine");
            let mut command = shell.command();
            command.args([
                "-NoProfile", "-NonInteractive", "-Command",
                "[Console]::WriteLine('PTY ready'); $line = [Console]::ReadLine(); [Console]::WriteLine('received:' + $line)",
            ]);
            command
        };
        #[cfg(not(windows))]
        let command = echo_shell(CommandBuilder::new("/bin/sh"));
        check_terminal_echo(command);
    }

    #[cfg(windows)]
    #[test]
    fn terminal_runs_installed_git_bash() {
        if let Some(shell) = crate::local_shell::available()
            .into_iter()
            .find(|shell| shell.label == "Git Bash")
        {
            check_terminal_echo(echo_shell(shell.command()));
        }
    }

    fn echo_shell(mut command: CommandBuilder) -> CommandBuilder {
        command.args([
            "-c",
            "printf 'PTY ready\\n'; read -r line; printf 'received:%s\\n' \"$line\"",
        ]);
        command
    }

    fn check_terminal_echo(command: CommandBuilder) {
        let (wake_tx, wake_rx) = channel();
        let mut terminal = Terminal::spawn(command, move || {
            let _ = wake_tx.send(());
        })
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut sent = false;
        loop {
            terminal.update();
            if !sent && terminal.screen().contents().contains("PTY ready") {
                terminal.write(b"hello\r".to_vec());
                sent = true;
            }
            if !terminal.is_running() {
                assert!(sent);
                assert!(terminal.screen().contents().contains("received:hello"));
                break;
            }
            wake_rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|error| {
                    panic!(
                        "Waiting for PTY output failed ({error}). Sent input: {sent}. Screen: {:?}",
                        terminal.screen().contents()
                    );
                });
        }
    }
}
