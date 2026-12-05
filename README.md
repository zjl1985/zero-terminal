# Zero Terminal

Zero Terminal is a native desktop SSH client built with Rust and CPUI. The left pane lists your SSH sessions, the center shows the active terminal, and the **Folder** button shows or hides the right pane.

The first version supports multiple live SSH sessions, terminal input and output, and scrollback. The Folder pane is ready for remote directory browsing over SFTP, which is the next milestone in [the plan](PLAN.md).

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

Enter a hostname, `user@hostname`, or an alias from your OpenSSH configuration. Leave **Port** empty to use your existing configuration or supply a port to override it. Select **Connect** and answer any OpenSSH prompts in the terminal. Use **New** to start another session. Select a session on the left to switch back to it.

Zero Terminal launches your system `ssh` inside a pseudoterminal. OpenSSH uses your usual configuration, keys, agent, and known hosts.

## Project layout

| Path | Responsibility |
| --- | --- |
| `src/app.rs` | CPUI workspace, connection form, and pane layout |
| `src/session.rs` | Per-session destination and terminal state |
| `src/ssh.rs` | Destination parsing and OpenSSH arguments |
| `src/terminal/mod.rs` | Terminal screen and scrollback |
| `src/terminal/pty.rs` | ConPTY on Windows and Unix PTY on macOS |
| `src/terminal/view.rs` | Terminal drawing and keyboard input |

Run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` before submitting changes.

The desktop interface uses [CPUI](https://github.com/DEEIX-AI/cpui) by DEEIX AI.
