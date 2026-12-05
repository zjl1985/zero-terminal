use std::fmt;

use anyhow::{Context, Result, ensure};
use portable_pty::CommandBuilder;

pub(crate) struct Destination {
    host: String,
    port: Option<u16>,
}

impl Destination {
    pub(crate) fn parse(host: &str, port: &str) -> Result<Self> {
        let host = host.trim();
        let (user, hostname) = host
            .split_once('@')
            .map_or((None, host), |(user, hostname)| (Some(user), hostname));
        ensure!(
            !hostname.is_empty()
                && !hostname.starts_with('-')
                && hostname
                    .bytes()
                    .all(|byte| { byte.is_ascii_alphanumeric() || b".-_:[]%".contains(&byte) })
                && user.is_none_or(|user| {
                    !user.is_empty()
                        && user
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
                }),
            "Enter a hostname, SSH config alias, or user@host."
        );

        let port = match port.trim() {
            "" => None,
            value => Some(
                value
                    .parse::<u16>()
                    .ok()
                    .filter(|&port| port != 0)
                    .context("Enter a port between 1 and 65535.")?,
            ),
        };
        Ok(Self {
            host: host.to_owned(),
            port,
        })
    }

    pub(crate) fn command(&self) -> CommandBuilder {
        let mut command = CommandBuilder::new("ssh");
        command.arg("-tt");
        if let Some(port) = self.port {
            command.args(["-p", &port.to_string()]);
        }
        command.args(["--", &self.host]);
        command.env("TERM", "xterm-256color");
        command
    }
}

impl fmt::Display for Destination {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.host)?;
        if let Some(port) = self.port {
            write!(formatter, " · {port}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Destination;

    #[test]
    fn builds_ssh_arguments_and_keeps_port_optional() {
        let with_port = Destination::parse("ops@example.com", "2222").unwrap();
        let alias = Destination::parse("dev-box", "").unwrap();

        assert_eq!(
            with_port.command().get_argv(),
            &["ssh", "-tt", "-p", "2222", "--", "ops@example.com"],
        );
        assert_eq!(alias.command().get_argv(), &["ssh", "-tt", "--", "dev-box"]);
        assert!(Destination::parse("ops@2001:db8::1", "").is_ok());
    }

    #[test]
    fn rejects_options_invalid_ports_and_missing_hosts() {
        for host in ["", "-V", "user@", "user@-V", "two hosts", "host;echo"] {
            assert!(Destination::parse(host, "").is_err(), "{host}");
        }
        for port in ["0", "65536", "ssh"] {
            assert!(Destination::parse("dev-box", port).is_err(), "{port}");
        }
    }
}
