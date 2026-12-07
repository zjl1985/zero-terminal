<p align="center">
  <img src="docs/images/zero-terminal.svg" width="96" height="96" alt="Zero Terminal icon">
</p>

<h1 align="center">Zero Terminal</h1>

<p align="center">A native terminal and SSH client for macOS and Windows · <strong>0.0.1</strong></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/workspace.png">
  <img src="docs/images/workspace-light.png" alt="Zero Terminal with SSH sessions on the left, an active terminal in the center, and remote files on the right">
</picture>

*Example workspace showing a staging session and its remote directory.*

Zero Terminal uses Rust and CPUI to run local shells and connect to saved SSH hosts. Keep multiple sessions open, browse remote directories, and download files over SFTP. Use **Sessions** and **Files** in the terminal toolbar to collapse either sidebar. The workspace follows your system's light or dark appearance, with matching terminal foreground, cursor, and ANSI colors.

## Windows x64

Use Windows 11 or Windows 10 version 1809 or later. For SSH connections, check that `ssh -V` runs in PowerShell. [OpenSSH Client documentation](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh-overview)

Download `zero-terminal-windows-x64` from the latest successful [Windows x64 workflow](https://github.com/zjl1985/zero-terminal/actions/workflows/windows.yml), unzip it, and open `zero-terminal.exe`.

To build from source, install stable Rust with the MSVC toolchain and Visual Studio Build Tools with **Desktop development with C++**.

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc
```

The executable is at `target\x86_64-pc-windows-msvc\release\zero-terminal.exe`. Unzip the workflow artifact into `dist` to keep it alongside the macOS app.

## macOS

Use macOS 13 or later with stable Rust and Xcode Command Line Tools. Run `cargo run --locked` from the repository root.

Run `./scripts/package-macos.sh` to build `dist/Zero Terminal.app` with the application icon.

## Open a local shell

Select **+** beside **Sessions** to see the available local shells. On Windows, choose **PowerShell** or **Git Bash** when installed. PowerShell 7 is preferred when available. On macOS, **Local shell** opens your login shell. Zero Terminal uses the shell already installed on your computer.

## Connect

**SSH Hosts** lists aliases from your OpenSSH configuration when the app starts. Select an alias to fill **Host**, or use the **+** button beside **Sessions** to enter a hostname or `user@hostname`. Leave **Port** empty to use your existing configuration or supply a port to override it. Select **Connect** and answer any OpenSSH prompts in the terminal. Select a session on the left to switch back to it.

Zero Terminal launches your system `ssh` inside a pseudoterminal. OpenSSH uses your usual configuration, keys, agent, and known hosts.

## Browse remote files

With an SSH session open, show **Files** and select **Browse files** to open the remote home directory. Select a folder to go into it, use the up arrow to return to its parent, or select the download arrow beside a file and choose where to save it. Each session keeps its own current folder when you switch sessions or hide the pane.

The file pane uses OpenSSH with the selected host's configuration and key or agent authentication. Authenticate the host in the terminal first if OpenSSH asks you to verify its key.

## Project layout

| Path | Responsibility |
| --- | --- |
| `src/app.rs` | CPUI workspace, connection form, and pane layout |
| `src/files.rs` | SFTP directory browsing and downloads |
| `src/local_shell.rs` | Discovery and launch settings for installed local shells |
| `src/session.rs` | Local and SSH session state |
| `src/ssh.rs` | SSH config aliases, destination parsing, and OpenSSH arguments |
| `src/terminal/mod.rs` | Terminal screen and scrollback |
| `src/terminal/pty.rs` | ConPTY on Windows and Unix PTY on macOS |
| `src/terminal/view.rs` | Terminal drawing and keyboard input |

Run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` before submitting changes.

The desktop interface uses [CPUI](https://github.com/DEEIX-AI/cpui) by DEEIX AI.
