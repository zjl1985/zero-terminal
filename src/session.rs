use anyhow::Result;

use crate::{files::RemoteFiles, ssh::Destination, terminal::Terminal};

pub(crate) struct Session {
    pub(crate) id: usize,
    pub(crate) destination: Destination,
    pub(crate) terminal: Terminal,
    pub(crate) files: RemoteFiles,
}

impl Session {
    pub(crate) fn connect(
        id: usize,
        destination: Destination,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let terminal = Terminal::spawn(destination.command(), wake)?;
        Ok(Self {
            id,
            destination,
            terminal,
            files: RemoteFiles::default(),
        })
    }
}
