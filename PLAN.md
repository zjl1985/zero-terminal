# Zero Terminal plan

## 1. Desktop foundation

- Use Rust and CPUI for a native desktop window. Verify local behavior on macOS and build and test the Windows x64 executable in GitHub Actions.
- Put SSH sessions on the left and the active terminal in the center. Use a toolbar button to show or hide the remote Folder pane on the right.
- List aliases from the user's OpenSSH configuration below the session list.
- Run the user's installed shells in local terminal sessions.
- Run OpenSSH inside a pseudoterminal (PTY). Use ConPTY on Windows so authentication prompts, keystrokes, output, and resize events work through the same interface as macOS. Give each session its own process and screen.
- Verify session switching, terminal input and output, and the Folder toggle. Create the public GitHub repository and push the first build with an English README.

## 2. Remote file browsing

- Open an SFTP connection for the selected SSH destination using the same OpenSSH configuration.
- Show the current path and directory entries. Support navigation, including the parent directory, and display loading, empty, and error states.
- Keep each session's remote path when the user switches sessions or hides the Folder pane.
- Download individual files with a local save dialog, transfer status, and cancellation.

## 3. Saved connections and transfers

- Save connection names, hosts, and ports locally. Keep authentication with OpenSSH and the system SSH agent.
- Add upload actions with progress and cancellation.
- Verify remote file browsing and transfers on Windows and macOS. Evaluate Linux support separately.
