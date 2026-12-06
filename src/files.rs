use std::fs;
use std::future::Future;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use russh_sftp::{client::SftpSession, protocol::SftpString};
use tokio::io::{self, AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::ssh::Destination;

#[derive(Default)]
pub(crate) struct RemoteFiles {
    pub(crate) directory: Option<Directory>,
    pub(crate) error: Option<String>,
    pub(crate) download_notice: Option<DownloadNotice>,
    request: Option<Request<Directory>>,
    download: Option<Download>,
}

pub(crate) enum DownloadNotice {
    Saved(PathBuf),
    Failed(String),
    Canceled,
}

struct Download {
    name: String,
    request: Request<PathBuf>,
}

struct Request<T> {
    result: Receiver<Result<Option<T>>>,
    // Dropping the sender also cancels the request when the session closes.
    cancel: Option<oneshot::Sender<()>>,
}

impl<T: Send + 'static> Request<T> {
    fn spawn(
        work: impl Future<Output = Result<T>> + Send + 'static,
        wake: impl FnOnce() + Send + 'static,
    ) -> Result<Self> {
        let (reply, result) = channel();
        let (cancel, cancelled) = oneshot::channel();

        thread::Builder::new()
            .name("sftp".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .context("Start SFTP runtime")
                    .and_then(|runtime| {
                        runtime.block_on(async {
                            tokio::select! {
                                biased;
                                _ = cancelled => Ok(None),
                                result = work => result.map(Some),
                            }
                        })
                    });
                if reply.send(result).is_ok() {
                    wake();
                }
            })
            .context("Start SFTP worker")?;

        Ok(Self {
            result,
            cancel: Some(cancel),
        })
    }

    fn poll(&self) -> Option<Result<Option<T>>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("SFTP worker stopped"))),
        }
    }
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
        let work = async move {
            timeout(Duration::from_secs(15), read_directory(command, path))
                .await
                .context("Timed out opening remote folder")?
        };
        match Request::spawn(work, wake) {
            Ok(request) => self.request = Some(request),
            Err(error) => self.error = Some(format!("{error:#}")),
        }
    }

    pub(crate) fn download(
        &mut self,
        destination: &Destination,
        name: String,
        remote: SftpString,
        local: PathBuf,
        wake: impl FnOnce() + Send + 'static,
    ) {
        if self.download.is_some() {
            return;
        }
        self.download_notice = None;
        let command = destination.sftp_command();
        match Request::spawn(download_file(command, remote, local), wake) {
            Ok(request) => self.download = Some(Download { name, request }),
            Err(error) => self.download_notice = Some(DownloadNotice::Failed(format!("{error:#}"))),
        }
    }

    pub(crate) fn downloading(&self) -> Option<(&str, bool)> {
        self.download
            .as_ref()
            .map(|download| (download.name.as_str(), download.request.cancel.is_some()))
    }

    pub(crate) fn cancel_download(&mut self) {
        if let Some(download) = &mut self.download {
            drop(download.request.cancel.take());
        }
    }

    pub(crate) fn update(&mut self) {
        if let Some(result) = self.request.as_ref().and_then(Request::poll) {
            self.request = None;
            match result {
                Ok(Some(directory)) => self.directory = Some(directory),
                Ok(None) => {}
                Err(error) => self.error = Some(format!("{error:#}")),
            }
        }
        if let Some(result) = self
            .download
            .as_ref()
            .and_then(|download| download.request.poll())
        {
            self.download = None;
            self.download_notice = Some(match result {
                Ok(Some(path)) => DownloadNotice::Saved(path),
                Ok(None) => DownloadNotice::Canceled,
                Err(error) => DownloadNotice::Failed(format!("{error:#}")),
            });
        }
    }
}

async fn with_sftp<T>(
    mut command: Command,
    work: impl AsyncFnOnce(&SftpSession) -> Result<T>,
) -> Result<T> {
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
        let sftp = timeout(
            Duration::from_secs(15),
            SftpSession::new(io::join(stdout, stdin)),
        )
        .await
        .context("Timed out opening SFTP")?
        .context("Open SFTP")?;
        work(&sftp).await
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

async fn read_directory(command: Command, path: SftpString) -> Result<Directory> {
    with_sftp(command, async |sftp| {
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
    })
    .await
}

async fn download_file(command: Command, remote: SftpString, local: PathBuf) -> Result<PathBuf> {
    // A path created while the transfer runs was not part of the save dialog's overwrite check.
    let replace = match fs::symlink_metadata(&local) {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(error).context("Check download destination"),
    };
    with_sftp(command, async |sftp| {
        let mut source = sftp.open(remote).await.context("Open remote file")?;
        save_download(&mut source, &local, replace).await?;
        Ok(local)
    })
    .await
}

async fn save_download(
    source: &mut (impl AsyncRead + Unpin),
    local: &Path,
    replace: bool,
) -> Result<()> {
    let parent = local.parent().context("Choose a folder for the download")?;
    let mut staged = tempfile::Builder::new()
        .prefix(".zero-terminal-")
        .tempfile_in(parent)
        .context("Create temporary download")?;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let count = source.read(&mut buffer).await.context("Read remote file")?;
        if count == 0 {
            break;
        }
        staged
            .write_all(&buffer[..count])
            .context("Write download")?;
    }
    staged.as_file().sync_all().context("Sync download")?;
    if replace {
        staged.persist(local)
    } else {
        staged.persist_noclobber(local)
    }
    .context("Save download")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::sync::mpsc::Sender;
    use std::task::{Context as TaskContext, Poll};

    struct InterruptedRead;

    impl AsyncRead for InterruptedRead {
        fn poll_read(
            self: Pin<&mut Self>,
            _cx: &mut TaskContext<'_>,
            _buf: &mut io::ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Poll::Ready(Err(io::Error::new(
                ErrorKind::ConnectionReset,
                "lost connection",
            )))
        }
    }

    struct PausedRead(Option<Sender<()>>);

    impl AsyncRead for PausedRead {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _cx: &mut TaskContext<'_>,
            _buf: &mut io::ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            if let Some(waiting) = self.0.take() {
                let _ = waiting.send(());
            }
            Poll::Pending
        }
    }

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

    #[tokio::test]
    async fn saves_downloaded_bytes_and_cleans_up_the_staging_file() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("download.bin");
        let mut source = b"\0\x01\xff\r\ncontent".as_slice();

        save_download(&mut source, &output, false).await.unwrap();

        assert_eq!(fs::read(output).unwrap(), b"\0\x01\xff\r\ncontent");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn interrupted_download_preserves_a_file_chosen_for_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("download.bin");
        fs::write(&output, b"existing").unwrap();
        let mut source = b"partial".as_slice().chain(InterruptedRead);

        assert!(save_download(&mut source, &output, true).await.is_err());

        assert_eq!(fs::read(output).unwrap(), b"existing");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn download_preserves_a_file_created_after_the_destination_was_checked() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("download.bin");
        fs::write(&output, b"new local file").unwrap();
        let mut source = b"remote bytes".as_slice();

        assert!(save_download(&mut source, &output, false).await.is_err());

        assert_eq!(fs::read(output).unwrap(), b"new local file");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn canceling_a_download_cleans_up_partially_written_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("download.bin");
        let (waiting, started) = channel();
        let (wakeup, finished) = channel();
        let target = output.clone();
        let work = async move {
            let mut source = b"partial".as_slice().chain(PausedRead(Some(waiting)));
            save_download(&mut source, &target, false).await
        };
        let mut request = Request::spawn(work, move || {
            let _ = wakeup.send(());
        })
        .unwrap();
        started.recv_timeout(Duration::from_secs(5)).unwrap();

        drop(request.cancel.take());
        finished.recv_timeout(Duration::from_secs(5)).unwrap();

        assert!(matches!(request.poll(), Some(Ok(None))));
        assert!(!output.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
