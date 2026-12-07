use std::fmt;

use anyhow::Result;
use portable_pty::CommandBuilder;

use crate::{files::RemoteFiles, local_shell::LocalShell, ssh::Destination, terminal::Terminal};

pub(crate) enum SessionKind {
    Ssh(Box<RemoteSession>),
    Local(&'static str),
}

impl fmt::Display for SessionKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ssh(remote) => remote.destination.fmt(formatter),
            Self::Local(label) => formatter.write_str(label),
        }
    }
}

pub(crate) struct RemoteSession {
    pub(crate) destination: Destination,
    pub(crate) files: RemoteFiles,
}

pub(crate) struct Session {
    pub(crate) id: usize,
    pub(crate) kind: SessionKind,
    pub(crate) terminal: Terminal,
}

impl Session {
    pub(crate) fn connect(
        id: usize,
        destination: Destination,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let command = destination.command();
        let remote = RemoteSession {
            destination,
            files: RemoteFiles::default(),
        };
        Self::start(id, SessionKind::Ssh(Box::new(remote)), command, wake)
    }

    pub(crate) fn local(
        id: usize,
        shell: &LocalShell,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        Self::start(id, SessionKind::Local(shell.label), shell.command(), wake)
    }

    fn start(
        id: usize,
        kind: SessionKind,
        command: CommandBuilder,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let terminal = Terminal::spawn(command, wake)?;
        Ok(Self { id, kind, terminal })
    }
}
