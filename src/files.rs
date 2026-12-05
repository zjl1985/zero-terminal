use std::process::Stdio;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use russh_sftp::{client::SftpSession, protocol::SftpString};
use tokio::io::{self, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::ssh::Destination;

#[derive(Default)]
pub(crate) struct RemoteFiles {
    pub(crate) directory: Option<Directory>,
    pub(crate) error: Option<String>,
    request: Option<Request>,
}

struct Request {
    result: Receiver<Result<Directory>>,
    // Dropping the session cancels any directory request still in flight.
    _cancel: oneshot::Sender<()>,
}

pub(crate) struct Directory {
    pub(crate) path: SftpString,
    pub(crate) entries: Vec<Entry>,
}

impl Directory {
    pub(crate) fn parent(&self) -> Option<SftpString> {
        let path = self.path.as_bytes();
        let path = path.strip_suffix(b"/").unwrap_or(path);
        let separator = path.iter().rposition(|&byte| byte == b'/')?;
        Some(SftpString::from(&path[..separator.max(1)]))
    }
}

pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) path: SftpString,
    pub(crate) is_dir: bool,
}

impl RemoteFiles {
    pub(crate) fn loading(&self) -> bool {
        self.request.is_some()
    }

    pub(crate) fn open(
        &mut self,
        destination: &Destination,
        path: SftpString,
        wake: impl FnOnce() + Send + 'static,
    ) {
        if self.loading() {
            return;
        }
        self.error = None;
        let command = destination.sftp_command();
        let (reply, result) = channel();
        let (cancel, cancelled) = oneshot::channel();

        let worker = thread::Builder::new().name("sftp".into()).spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("Start file browser")
                .and_then(|runtime| {
                    runtime.block_on(async {
                        tokio::select! {
                            _ = cancelled => anyhow::bail!("Folder request canceled"),
                            result = timeout(Duration::from_secs(15), read_directory(command, path)) => {
                                result.context("Timed out opening remote folder")?
                            }
                        }
                    })
                });
            if reply.send(result).is_ok() {
                wake();
            }
        });
        match worker {
            Ok(_) => {
                self.request = Some(Request {
                    result,
                    _cancel: cancel,
                })
            }
            Err(error) => self.error = Some(format!("Could not start file browser: {error}")),
        }
    }

    pub(crate) fn update(&mut self) {
        let Some(request) = &self.request else { return };
        match request.result.try_recv() {
            Ok(Ok(directory)) => self.directory = Some(directory),
            Ok(Err(error)) => self.error = Some(format!("{error:#}")),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => self.error = Some("File browser stopped.".into()),
        }
        self.request = None;
    }
}

async fn read_directory(mut command: Command, path: SftpString) -> Result<Directory> {
    let mut process = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("Start OpenSSH for SFTP")?;
    let stdin = process.stdin.take().context("Open SFTP input")?;
    let stdout = process.stdout.take().context("Open SFTP output")?;
    let mut stderr = process.stderr.take().context("Open SFTP diagnostics")?;
    let diagnostics = tokio::spawn(async move {
        let mut bytes = Vec::new();
        let _ = (&mut stderr).take(1024).read_to_end(&mut bytes).await;
        let _ = io::copy(&mut stderr, &mut io::sink()).await;
        String::from_utf8_lossy(&bytes).trim().to_owned()
    });

    let result = async {
        let sftp = SftpSession::new(io::join(stdout, stdin))
            .await
            .context("Open SFTP")?;
        let path = sftp
            .canonicalize(path)
            .await
            .context("Find remote directory")?;
        let mut entries: Vec<_> = sftp
            .read_dir(path.clone())
            .await
            .context("List remote directory")?
            .filter_map(|entry| {
                let name = entry.file_name();
                (!name.is_empty() && !name.contains(&b'/')).then(|| Entry {
                    name: name
                        .to_string_lossy()
                        .chars()
                        .map(|character| {
                            if character.is_control() {
                                '\u{fffd}'
                            } else {
                                character
                            }
                        })
                        .collect(),
                    path: entry.path(),
                    is_dir: entry.file_type().is_dir(),
                })
            })
            .collect();
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
        Ok(Directory { path, entries })
    }
    .await;

    if result.is_err()
        && let Ok(Ok(details)) = timeout(Duration::from_millis(250), diagnostics).await
        && !details.is_empty()
    {
        return result.context(details);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_parent_paths_keep_the_root_and_original_bytes() {
        let mut directory = Directory {
            path: "/".into(),
            entries: Vec::new(),
        };
        assert!(directory.parent().is_none());
        directory.path = "/home/".into();
        assert_eq!(directory.parent().unwrap(), "/");
        directory.path = SftpString::from(b"/home/\xff/child".as_slice());
        assert_eq!(directory.parent().unwrap().as_bytes(), b"/home/\xff");
    }
}
