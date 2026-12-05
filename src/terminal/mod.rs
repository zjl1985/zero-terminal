mod pty;
pub(crate) mod view;

use std::num::NonZeroU16;
use std::sync::mpsc::{TryRecvError, TrySendError};

use anyhow::Result;
use portable_pty::{CommandBuilder, PtySize};
use vt100::{Parser, Screen};

use self::pty::Pty;

pub(crate) struct Terminal {
    parser: Parser,
    pty: Option<Pty>,
    input_error: Option<&'static str>,
}

impl Terminal {
    pub(crate) fn spawn(command: CommandBuilder, wake: impl Fn() + Send + 'static) -> Result<Self> {
        let pty = Pty::spawn(command, PtySize::default(), wake)?;
        Ok(Self {
            parser: Parser::new(Parser::DEFAULT_ROWS, Parser::DEFAULT_COLS, 2000),
            pty: Some(pty),
            input_error: None,
        })
    }

    pub(crate) fn update(&mut self) -> bool {
        let Some(pty) = &self.pty else {
            return false;
        };
        for _ in 0..32 {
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

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use super::*;

    fn echo_command() -> CommandBuilder {
        if cfg!(windows) {
            let mut command = CommandBuilder::new("powershell.exe");
            command.args([
                "-NoProfile", "-NonInteractive", "-Command",
                "[Console]::WriteLine('PTY ready'); $line = [Console]::ReadLine(); [Console]::WriteLine('received:' + $line)",
            ]);
            command
        } else {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args([
                "-c",
                "printf 'PTY ready\\n'; read -r line; printf 'received:%s\\n' \"$line\"",
            ]);
            command
        }
    }

    #[test]
    fn terminal_runs_interactive_child_until_exit() {
        let (wake_tx, wake_rx) = channel();
        let mut terminal = Terminal::spawn(echo_command(), move || {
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
                .unwrap();
        }
    }
}
