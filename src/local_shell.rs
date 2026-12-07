use portable_pty::CommandBuilder;

pub(crate) struct LocalShell {
    pub(crate) label: &'static str,
    #[cfg(windows)]
    program: std::path::PathBuf,
    #[cfg(windows)]
    args: &'static [&'static str],
}

impl LocalShell {
    pub(crate) fn command(&self) -> CommandBuilder {
        #[cfg(windows)]
        let mut command = CommandBuilder::new(&self.program);
        #[cfg(windows)]
        command.args(self.args);
        #[cfg(not(windows))]
        let mut command = CommandBuilder::new_default_prog();
        command.env("TERM", "xterm-256color");
        command
    }
}

#[cfg(not(windows))]
pub(crate) fn available() -> Vec<LocalShell> {
    vec![LocalShell {
        label: "Local shell",
    }]
}

#[cfg(windows)]
pub(crate) use windows::available;

#[cfg(windows)]
mod windows {
    use std::env;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use winreg::RegKey;
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };

    use super::LocalShell;

    pub(crate) fn available() -> Vec<LocalShell> {
        let mut shells = Vec::new();
        if let Some(program) = powershell() {
            shells.push(LocalShell {
                label: "PowerShell",
                program,
                args: &["-NoLogo"],
            });
        }
        if let Some(program) = git_bash() {
            shells.push(LocalShell {
                label: "Git Bash",
                program,
                args: &["--login", "-i"],
            });
        }
        shells
    }

    fn powershell() -> Option<PathBuf> {
        find_on_path("pwsh.exe")
            .or_else(|| existing_file("ProgramFiles", r"PowerShell\7\pwsh.exe"))
            .or_else(|| {
                existing_file(
                    "SystemRoot",
                    r"System32\WindowsPowerShell\v1.0\powershell.exe",
                )
            })
            .or_else(|| find_on_path("powershell.exe"))
    }

    fn existing_file(base: &str, path: &str) -> Option<PathBuf> {
        let path = PathBuf::from(env::var_os(base)?).join(path);
        (path.is_absolute() && path.is_file()).then_some(path)
    }

    fn find_on_path(name: &str) -> Option<PathBuf> {
        let paths = env::var_os("PATH")?;
        env::split_paths(&paths)
            .filter(|path| path.is_absolute())
            .map(|path| path.join(name))
            .find(|path| path.is_file())
    }

    fn git_bash() -> Option<PathBuf> {
        let registered = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
            .into_iter()
            .flat_map(|hive| {
                [KEY_WOW64_64KEY, KEY_WOW64_32KEY]
                    .into_iter()
                    .filter_map(move |view| {
                        let key = RegKey::predef(hive)
                            .open_subkey_with_flags(r"SOFTWARE\GitForWindows", KEY_READ | view)
                            .ok()?;
                        key.get_value::<OsString, _>("InstallPath")
                            .ok()
                            .map(PathBuf::from)
                    })
            });
        let standard = [
            ("ProgramFiles", "Git"),
            ("ProgramFiles(x86)", "Git"),
            ("LOCALAPPDATA", r"Programs\Git"),
        ]
        .into_iter()
        .filter_map(|(base, path)| Some(PathBuf::from(env::var_os(base)?).join(path)));

        registered
            .chain(standard)
            .find_map(|path| bash_in(&path))
            .or_else(|| {
                let paths = env::var_os("PATH")?;
                env::split_paths(&paths)
                    .filter(|path| path.is_absolute() && path.join("git.exe").is_file())
                    .find_map(|path| {
                        path.ancestors()
                            .take(3)
                            .filter(|root| root.join("git-bash.exe").is_file())
                            .find_map(bash_in)
                    })
            })
    }

    fn bash_in(root: &Path) -> Option<PathBuf> {
        // Launch the console shell inside ConPTY rather than the Git Bash window launcher.
        let path = root.join(r"bin\bash.exe");
        (path.is_absolute() && path.is_file()).then_some(path)
    }
}
