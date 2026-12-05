use std::io::{ErrorKind, Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

pub(super) struct Pty {
    pub(super) resize: Sender<PtySize>,
    pub(super) input: SyncSender<Vec<u8>>,
    pub(super) output: Receiver<Vec<u8>>,
}

impl Pty {
    pub(super) fn spawn(
        command: CommandBuilder,
        size: PtySize,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let pair = native_pty_system().openpty(size).context("Open terminal")?;
        let mut reader = pair.master.try_clone_reader().context("Read terminal")?;
        let mut writer = pair.master.take_writer().context("Write terminal")?;
        let mut child = pair.slave.spawn_command(command).context("Start process")?;
        drop(pair.slave);
        let master = pair.master;

        let (output_tx, output) = sync_channel(32);
        thread::spawn(move || {
            let mut buffer = [0; 8192];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(count) => {
                        if output_tx.send(buffer[..count].to_vec()).is_err() {
                            break;
                        }
                        wake();
                    }
                    Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            drop(output_tx);
            wake();
        });

        let (input, input_rx) = sync_channel::<Vec<u8>>(32);
        thread::spawn(move || {
            for bytes in input_rx {
                if writer
                    .write_all(&bytes)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        });

        let (resize, resize_rx) = channel();
        // Keep the writer alive until the child exits. Dropping it early can send EOF to the child.
        let keep_input_open = input.clone();
        thread::spawn(move || {
            loop {
                if let Ok(Some(_)) = child.try_wait() {
                    break;
                }
                match resize_rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(size) => {
                        let latest = resize_rx.try_iter().last().unwrap_or(size);
                        let _ = master.resize(latest);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
            drop(master);
            drop(keep_input_open);
        });

        Ok(Self {
            resize,
            input,
            output,
        })
    }
}
