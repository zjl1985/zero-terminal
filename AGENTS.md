# Zero Terminal contributor instructions

- Talk to the user in simple terms by default. Go deeper when asked.
- Keep `README.md` in English and update it when setup or behavior changes.
- Use Rust and CPUI for the desktop application. Keep CPUI widgets in the UI and keep session and process code independent of widgets.
- Keep Windows x64 builds working alongside macOS. Use `portable-pty` for ConPTY and Unix PTYs. Keep any OS-specific setup inside its platform boundary.
- Keep the session list on the left, the active terminal in the center, and the collapsible remote Folder pane on the right.
- Each SSH session owns its process and terminal screen. Keep process I/O off the UI thread so switching sessions and closing the window stay responsive.
- Pass SSH destinations as arguments to OpenSSH. Preserve the user's SSH configuration and host verification, and keep credentials out of the repository.
- Run `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` before committing changes.
