use std::collections::HashSet;
use std::fmt;

use anyhow::{Context, Result, ensure};
use portable_pty::CommandBuilder;
use ssh2_config::{ParseRule, SshConfig};

const ALIAS_PARSE_RULES: ParseRule =
    ParseRule::ALLOW_UNKNOWN_FIELDS.union(ParseRule::ALLOW_UNSUPPORTED_FIELDS);

pub(crate) fn config_aliases() -> Vec<String> {
    SshConfig::parse_default_file(ALIAS_PARSE_RULES)
        .map(|config| aliases(&config))
        .unwrap_or_default()
}

fn aliases(config: &SshConfig) -> Vec<String> {
    let mut seen = HashSet::new();
    config
        .get_hosts()
        .iter()
        .flat_map(|host| {
            host.pattern.iter().filter_map(|entry| {
                let alias = entry.pattern.as_str();
                (!entry.negated && valid_hostname(alias) && host.intersects(alias)).then_some(alias)
            })
        })
        .filter(|alias| seen.insert(alias.to_ascii_lowercase()))
        .map(str::to_owned)
        .collect()
}

fn valid_hostname(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('-')
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_:[]%".contains(&byte))
}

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
            valid_hostname(hostname)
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

    pub(crate) fn sftp_command(&self) -> tokio::process::Command {
        let mut command = tokio::process::Command::new("ssh");
        command.args([
            "-T",
            "-s",
            "-oBatchMode=yes",
            "-oConnectTimeout=10",
            "-oClearAllForwardings=yes",
            "-oPermitLocalCommand=no",
            "-oRemoteCommand=none",
        ]);
        if let Some(port) = self.port {
            command.args(["-p", &port.to_string()]);
        }
        command.args(["--", &self.host, "sftp"]);
        #[cfg(windows)]
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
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
    use super::{ALIAS_PARSE_RULES, Destination, SshConfig, aliases};

    #[test]
    fn lists_config_aliases_without_defaults_or_negated_patterns() {
        let mut config = b"Host *\n  User ops\nHost dev demo\n  Port 2222\nHost=dev staging !blocked *.internal\nHost ignored !ignored\nHost demo\n".as_slice();
        let config = SshConfig::default()
            .parse(&mut config, ALIAS_PARSE_RULES)
            .unwrap();

        assert_eq!(aliases(&config), ["dev", "demo", "staging"]);
    }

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
    fn opens_sftp_subsystem_with_the_selected_destination_and_port() {
        let target = Destination::parse("test-host", "2222").unwrap();
        let command = target.sftp_command();
        let args: Vec<_> = command.as_std().get_args().collect();

        assert!(args.contains(&std::ffi::OsStr::new("-s")));
        assert_eq!(
            &args[args.len() - 5..],
            &["-p", "2222", "--", "test-host", "sftp"]
        );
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
