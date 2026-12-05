# Zero Terminal

Zero Terminal is a native desktop SSH client built with Rust and CPUI. The terminal toolbar has a **Sessions** icon on the left and a **Files** button on the right. Each sidebar slides open and closed independently. Hide both to give the terminal the full workspace. The workspace follows your system's light or dark appearance.

Zero Terminal supports multiple live SSH sessions, terminal input and output, scrollback, and remote folder browsing over SFTP.

## Windows x64

Use Windows 11 or Windows 10 version 1809 or later with the [OpenSSH Client](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh-overview) available on your `PATH`. Check with `ssh -V` in PowerShell.

Download `zero-terminal-windows-x64` from the latest successful [Windows x64 workflow](https://github.com/zjl1985/zero-terminal/actions/workflows/windows.yml), unzip it, and open `zero-terminal.exe`.

To build from source, install stable Rust with the MSVC toolchain and Visual Studio Build Tools with **Desktop development with C++**.

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc
```

The executable is at `target\x86_64-pc-windows-msvc\release\zero-terminal.exe`.

## macOS

Use macOS 13 or later with stable Rust and Xcode Command Line Tools. Run `cargo run --locked` from the repository root.

## Connect

**SSH Hosts** lists aliases from your OpenSSH configuration when the app starts. Select an alias to fill **Host**, or use the **+** button beside **Sessions** to enter a hostname or `user@hostname`. Leave **Port** empty to use your existing configuration or supply a port to override it. Select **Connect** and answer any OpenSSH prompts in the terminal. Select a session on the left to switch back to it.

Zero Terminal launches your system `ssh` inside a pseudoterminal. OpenSSH uses your usual configuration, keys, agent, and known hosts.

## Browse remote files

With an SSH session open, show **Files** and select **Browse files** to open the remote home directory. Select a folder to go into it, or use the up arrow to return to its parent. Each session keeps its own current folder when you switch sessions or hide the pane.

The file pane uses OpenSSH with the selected host's configuration and key or agent authentication. Authenticate the host in the terminal first if OpenSSH asks you to verify its key.

## Project layout

| Path | Responsibility |
| --- | --- |
| `src/app.rs` | CPUI workspace, connection form, and pane layout |
| `src/files.rs` | Read-only SFTP directory requests and results |
| `src/session.rs` | Per-session destination and terminal state |
| `src/ssh.rs` | SSH config aliases, destination parsing, and OpenSSH arguments |
| `src/terminal/mod.rs` | Terminal screen and scrollback |
| `src/terminal/pty.rs` | ConPTY on Windows and Unix PTY on macOS |
| `src/terminal/view.rs` | Terminal drawing and keyboard input |

Run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` before submitting changes.

The desktop interface uses [CPUI](https://github.com/DEEIX-AI/cpui) by DEEIX AI.
