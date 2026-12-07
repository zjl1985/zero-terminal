use std::fmt::Display;

use cpui::{App, Button, Element, FileDialog, IconName, Motion, Ui};
use russh_sftp::protocol::SftpString;

use crate::{
    files::{DownloadNotice, RemoteFiles},
    local_shell::{self, LocalShell},
    session::{RemoteSession, Session, SessionKind},
    ssh, terminal, theme,
};

const PANE_GAP: f32 = 5.0;
const PANE_RADIUS: f32 = 9.0;
const SESSIONS_WIDTH: f32 = 216.0;
const FILES_WIDTH: f32 = 232.0;
const DOWNLOAD_DIALOG: &str = "save-download";

struct PendingDownload {
    session_id: usize,
    name: String,
    remote: SftpString,
}

pub(crate) struct Workspace {
    sessions: Vec<Session>,
    active: Option<usize>,
    next_id: usize,
    hosts: Vec<String>,
    local_shells: Vec<LocalShell>,
    host: String,
    port: String,
    session_error: Option<String>,
    sessions_open: bool,
    folder_open: bool,
    panes_settled: bool,
    focus_requested: bool,
    pending_download: Option<PendingDownload>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            sessions: Vec::new(),
            active: None,
            next_id: 1,
            hosts: ssh::config_aliases(),
            local_shells: local_shell::available(),
            host: String::new(),
            port: String::new(),
            session_error: None,
            sessions_open: true,
            folder_open: true,
            panes_settled: true,
            focus_requested: true,
            pending_download: None,
        }
    }
}

impl App for Workspace {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.handle_download_destination(ui);
        for session in &mut self.sessions {
            if session.terminal.update() {
                ui.request_repaint();
            }
            if let SessionKind::Ssh(remote) = &mut session.kind {
                remote.files.update();
            }
        }

        let insets = ui.title_bar_insets();
        let header_height = insets.height.max(32.0);
        let top_gap = if insets.height > 0.0 { 3.0 } else { PANE_GAP };
        let sidebar_inset = (insets.left + 6.0 - PANE_GAP).max(12.0);
        let motion = Motion::new(0.22).cubic_bezier(0.22, 0.0, 0.16, 1.0);
        let sessions_target = if self.sessions_open { 1.0 } else { 0.0 };
        let files_target = if self.folder_open { 1.0 } else { 0.0 };
        let sessions = ui.animate_with("sessions-pane", sessions_target, motion);
        let files = ui.animate_with("files-pane", files_target, motion);
        let settled = sessions == sessions_target && files == files_target;
        // The canvas sees the previous layout. Wait for the final pane widths before resizing it.
        let resize_terminal = settled && self.panes_settled;
        if settled && !self.panes_settled {
            ui.request_repaint();
        }
        self.panes_settled = settled;

        let sessions_width = SESSIONS_WIDTH * sessions;
        let sessions_gap = PANE_GAP * sessions;
        let terminal_inset = (sidebar_inset - sessions_width - sessions_gap).max(8.0);
        let colors = ui.theme();
        let download = ui
            .row()
            .fill()
            .p(PANE_GAP)
            .pt(top_gap)
            .bg(colors.background)
            .children(|ui| {
                if sessions_width > 0.0 {
                    ui.row()
                        .w(sessions_width)
                        .h_fill()
                        .overflow_hidden()
                        .children(|ui| self.session_list(ui, header_height, sidebar_inset));
                    ui.column().w(sessions_gap).children(|_| {});
                }
                ui.key("terminal-pane", |ui| {
                    ui.column()
                        .fill()
                        .bg(theme::terminal_background(colors))
                        .rounded(PANE_RADIUS)
                        .border(1, colors.border.alpha(0.65))
                        .overflow_hidden()
                        .children(|ui| {
                            self.main_pane(ui, header_height, terminal_inset, resize_terminal)
                        });
                });
                if files > 0.0 {
                    ui.column().w(PANE_GAP * files).children(|_| {});
                    let choosing_destination = self.pending_download.is_some();
                    let remote = self.sessions.iter_mut().find_map(|session| {
                        if Some(session.id) == self.active
                            && session.terminal.is_running()
                            && let SessionKind::Ssh(remote) = &mut session.kind
                        {
                            Some((session.id, remote.as_mut()))
                        } else {
                            None
                        }
                    });
                    ui.row()
                        .w(FILES_WIDTH * files)
                        .h_fill()
                        .overflow_hidden()
                        .children(|ui| folder_pane(ui, remote, header_height, choosing_destination))
                } else {
                    None
                }
            });

        if let Some(download) = download {
            let filename = suggested_download_name(&download.name);
            self.pending_download = Some(download);
            ui.show_file_dialog(
                DOWNLOAD_DIALOG,
                FileDialog::save_file()
                    .title("Download file")
                    .file_name(filename),
            );
        }
    }
}

impl Workspace {
    fn handle_download_destination(&mut self, ui: &Ui<'_>) {
        if let Some(paths) = ui.file_dialog_result(DOWNLOAD_DIALOG)
            && let Some(download) = self.pending_download.take()
            && let [local] = paths
            && let Some(session) = self
                .sessions
                .iter_mut()
                .find(|session| session.id == download.session_id)
            && let SessionKind::Ssh(remote) = &mut session.kind
        {
            let waker = ui.waker();
            remote.files.download(
                &remote.destination,
                download.name,
                download.remote,
                local.clone(),
                move || waker.wake(),
            );
        }
    }

    fn session_list(&mut self, ui: &mut Ui<'_>, header_height: f32, left_inset: f32) {
        let border = ui.theme().border.alpha(0.65);
        let previous = self.active;
        let mut picked_host = None;
        ui.column()
            .w(SESSIONS_WIDTH)
            .min_w(SESSIONS_WIDTH)
            .h_fill()
            .bg_surface()
            .rounded(PANE_RADIUS)
            .border(1, border)
            .overflow_hidden()
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .h(header_height)
                    .pl(left_inset)
                    .pr(7)
                    .items_center()
                    .gap(6)
                    .drag_window()
                    .children(|ui| {
                        ui.text("Sessions").font_semibold().truncate();
                        ui.spacer();
                        if icon_button(ui, "New session", IconName::Plus).clicked() {
                            self.active = None;
                            self.host.clear();
                            self.port.clear();
                            self.session_error = None;
                            self.local_shells = local_shell::available();
                            self.focus_requested = true;
                        }
                    });
                ui.separator();
                ui.scroll().fill().px(7).py(5).gap(2).children(|ui| {
                    if self.sessions.is_empty() {
                        ui.column().px(8).py(6).children(|ui| {
                            ui.text("No open sessions").muted().text_sm();
                        });
                    }
                    for session in &self.sessions {
                        ui.key(session.id, |ui| {
                            ui.sidebar_item(&mut self.active, Some(session.id), &session.kind)
                                .icon(IconName::Terminal)
                                .when(!session.terminal.is_running(), |item| item.badge("Ended"));
                        });
                    }
                    if !self.hosts.is_empty() {
                        ui.sidebar_label("SSH Hosts");
                        let mut selected_host = self.active.is_none().then_some(self.host.as_str());
                        for alias in &self.hosts {
                            let selected = ui.key(("ssh-host", alias), |ui| {
                                ui.sidebar_item(&mut selected_host, Some(alias.as_str()), alias)
                                    .icon(IconName::Server)
                                    .changed()
                            });
                            if selected {
                                picked_host = Some(alias);
                            }
                        }
                    }
                });
            });
        if let Some(alias) = picked_host {
            self.active = None;
            self.host.clone_from(alias);
            self.port.clear();
            self.session_error = None;
            self.focus_requested = true;
        }
        self.focus_requested |= self.active != previous;
    }

    fn main_pane(
        &mut self,
        ui: &mut Ui<'_>,
        header_height: f32,
        left_inset: f32,
        resize_terminal: bool,
    ) {
        let index = self
            .sessions
            .iter()
            .position(|session| Some(session.id) == self.active);
        let session = index.map(|index| &self.sessions[index]);
        let colors = ui.theme();
        let close = ui
            .row()
            .w_fill()
            .h(header_height)
            .pl(left_inset)
            .pr(8)
            .gap(9)
            .items_center()
            .drag_window()
            .children(|ui| {
                let sessions_tip = if self.sessions_open {
                    "Hide sessions"
                } else {
                    "Show sessions"
                };
                if ui
                    .toggle(&mut self.sessions_open, "Sessions")
                    .small()
                    .icon(IconName::Sidebar)
                    .icon_only()
                    .tooltip(sessions_tip)
                    .changed()
                {
                    ui.request_repaint();
                }
                let close = if let Some(session) = session {
                    ui.row()
                        .max_w(244)
                        .h(27)
                        .px(7)
                        .gap(7)
                        .items_center()
                        .bg(colors.muted)
                        .rounded(6)
                        .children(|ui| {
                            ui.icon(IconName::Terminal)
                                .size(14)
                                .text_color(colors.accent);
                            ui.text(&session.kind).font_semibold().truncate();
                            icon_button(ui, "Close session", IconName::Close).clicked()
                        })
                } else {
                    ui.icon(IconName::Terminal)
                        .size(15)
                        .text_color(colors.muted_foreground);
                    ui.text("Terminal").font_semibold();
                    false
                };
                ui.spacer();
                if let Some(session) = session {
                    let running = session.terminal.is_running();
                    let error = session.terminal.input_error();
                    let status = error.unwrap_or(if running { "Running" } else { "Ended" });
                    let dot = if error.is_some() {
                        colors.danger
                    } else if running {
                        colors.success
                    } else {
                        colors.muted_foreground
                    };
                    ui.column().size(6, 6).rounded(3).bg(dot).children(|_| {});
                    ui.text(status).text_sm().muted().truncate();
                }
                if ui
                    .toggle(&mut self.folder_open, "Files")
                    .small()
                    .icon(IconName::PanelRight)
                    .changed()
                {
                    ui.request_repaint();
                }
                close
            });
        ui.separator();
        let Some(index) = index else {
            self.new_session(ui);
            return;
        };
        if close {
            self.sessions.remove(index);
            self.active = self
                .sessions
                .get(index.min(self.sessions.len().saturating_sub(1)))
                .map(|session| session.id);
            self.focus_requested = true;
            ui.request_repaint();
        } else {
            let session = &mut self.sessions[index];
            ui.key(session.id, |ui| {
                terminal::view::show(
                    ui,
                    &mut session.terminal,
                    &mut self.focus_requested,
                    resize_terminal,
                )
            });
        }
    }

    fn new_session(&mut self, ui: &mut Ui<'_>) {
        let colors = ui.theme();
        let mut picked_shell = None;
        let submit = ui
            .column()
            .fill()
            .items_center()
            .px(22)
            .pt(88)
            .children(|ui| {
                ui.column().w_fill().max_w(400).gap(12).children(|ui| {
                    ui.row().items_center().gap(8).children(|ui| {
                        ui.icon(IconName::Terminal)
                            .size(18)
                            .text_color(colors.accent);
                        ui.heading("New session").text_size(18).font_semibold();
                    });
                    let submit = ui
                        .column()
                        .w_fill()
                        .p(13)
                        .gap(12)
                        .bg_surface()
                        .border(1, colors.border)
                        .rounded(PANE_RADIUS)
                        .children(|ui| {
                            let from_input = ui.row().w_fill().gap(8).children(|ui| {
                                let from_host = ui.column().w_fill().gap(5).children(|ui| {
                                    ui.text("Host").text_sm().font_medium();
                                    let host = ui
                                        .text_input(&mut self.host)
                                        .placeholder("Alias or user@host")
                                        .aria_label("Host")
                                        .w_fill()
                                        .response();
                                    if std::mem::take(&mut self.focus_requested) {
                                        ui.focus(&host);
                                    }
                                    host.submitted()
                                });
                                let from_port = ui.column().w(72).gap(5).children(|ui| {
                                    ui.text("Port").text_sm().font_medium();
                                    ui.text_input(&mut self.port)
                                        .placeholder("Auto")
                                        .aria_label("Port")
                                        .w_fill()
                                        .submitted()
                                });
                                from_host || from_port
                            });
                            ui.row().w_fill().justify_end().children(|ui| {
                                ui.button("Connect")
                                    .primary()
                                    .icon_end(IconName::ArrowRight)
                                    .clicked()
                            }) || from_input
                        });
                    if !self.local_shells.is_empty() {
                        ui.row().w_fill().gap(6).children(|ui| {
                            for shell in &self.local_shells {
                                if ui
                                    .button(shell.label)
                                    .small()
                                    .outline()
                                    .icon(IconName::Terminal)
                                    .clicked()
                                {
                                    picked_shell = Some(shell);
                                }
                            }
                        });
                    }
                    if let Some(error) = &self.session_error {
                        ui.text(error).text_sm().text_color(colors.danger);
                    }
                    submit
                })
            });

        if !submit && picked_shell.is_none() {
            return;
        }
        let waker = ui.waker();
        let session = if let Some(shell) = picked_shell {
            Session::local(self.next_id, shell, move || waker.wake())
        } else {
            ssh::Destination::parse(&self.host, &self.port).and_then(|destination| {
                Session::connect(self.next_id, destination, move || waker.wake())
            })
        };
        match session {
            Ok(session) => {
                self.active = Some(session.id);
                self.sessions.push(session);
                self.host.clear();
                self.port.clear();
                self.session_error = None;
                self.focus_requested = true;
                self.next_id += 1;
            }
            Err(error) => self.session_error = Some(format!("{error:#}")),
        }
        ui.request_repaint();
    }
}

fn files_title(ui: &mut Ui<'_>) {
    let muted = ui.theme().muted_foreground;
    ui.icon(IconName::Folder).size(15).text_color(muted);
    ui.text("Remote files").font_semibold().truncate();
}

fn icon_button<'u, 'a>(
    ui: &'u mut Ui<'a>,
    label: impl Display,
    icon: IconName,
) -> Element<'u, 'a, Button> {
    ui.button("")
        .small()
        .ghost()
        .w(28)
        .icon(icon)
        .aria_label(label)
}

fn suggested_download_name(name: &str) -> String {
    if cfg!(windows) {
        let name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
        let name = name.trim_end_matches(['.', ' ']);
        if name.is_empty() {
            "download".into()
        } else {
            name.into()
        }
    } else {
        name.to_owned()
    }
}

fn folder_pane(
    ui: &mut Ui<'_>,
    remote: Option<(usize, &mut RemoteSession)>,
    header_height: f32,
    choosing_destination: bool,
) -> Option<PendingDownload> {
    let border = ui.theme().border.alpha(0.65);
    ui.column()
        .w(FILES_WIDTH)
        .min_w(FILES_WIDTH)
        .h_fill()
        .bg_surface()
        .rounded(PANE_RADIUS)
        .border(1, border)
        .overflow_hidden()
        .children(|ui| {
            let Some((session_id, remote)) = remote else {
                ui.row()
                    .w_fill()
                    .h(header_height)
                    .px(10)
                    .gap(7)
                    .items_center()
                    .drag_window()
                    .children(files_title);
                ui.separator();
                ui.column().px(12).py(11).children(|ui| {
                    ui.text("Open an SSH session to browse remote files.")
                        .muted()
                        .text_sm();
                });
                return None;
            };
            ui.key(session_id, |ui| {
                remote_directory(ui, session_id, remote, header_height, choosing_destination)
            })
        })
}

fn remote_directory(
    ui: &mut Ui<'_>,
    session_id: usize,
    remote: &mut RemoteSession,
    header_height: f32,
    choosing_destination: bool,
) -> Option<PendingDownload> {
    let files = &mut remote.files;
    let loading = files.loading();
    let can_download = !choosing_destination && !loading && files.downloading().is_none();
    let mut open = None;
    let mut download = None;

    ui.row()
        .w_fill()
        .h(header_height)
        .pl(10)
        .pr(6)
        .gap(5)
        .items_center()
        .drag_window()
        .children(|ui| {
            files_title(ui);
            ui.spacer();
            if let Some(directory) = &files.directory {
                let parent = directory.parent();
                if icon_button(ui, "Parent directory", IconName::ArrowUp)
                    .disabled(loading || parent.is_none())
                    .clicked()
                {
                    open = parent;
                }
                if icon_button(ui, "Refresh directory", IconName::Refresh)
                    .disabled(loading)
                    .clicked()
                {
                    open = Some(directory.path.clone());
                }
            }
        });
    ui.separator();

    if let Some(directory) = &files.directory {
        let colors = ui.theme();
        ui.row()
            .w_fill()
            .h(29)
            .px(11)
            .items_center()
            .bg(colors.background.mix(colors.surface, 0.45))
            .children(|ui| {
                ui.text(&directory.path).mono().text_sm().muted().truncate();
            });
        ui.separator();
    }

    if loading || files.error.is_some() || files.directory.is_none() {
        ui.column().w_fill().px(12).py(10).gap(8).children(|ui| {
            if loading {
                ui.text("Loading folder…").muted().text_sm();
            }
            if let Some(error) = &files.error {
                let danger = ui.theme().danger;
                ui.text(error).text_sm().text_color(danger);
            }
            if !loading && files.directory.is_none() {
                let label = if files.error.is_some() {
                    "Retry"
                } else {
                    "Browse files"
                };
                if ui
                    .button(label)
                    .small()
                    .outline()
                    .icon(IconName::FolderOpen)
                    .clicked()
                {
                    open = Some(".".into());
                }
            }
        });
    }

    if let Some(directory) = &files.directory {
        if directory.entries.is_empty() {
            ui.column().p(12).children(|ui| {
                ui.text("Empty folder").muted().text_sm();
            });
        }
        let colors = ui.theme();
        ui.key(&directory.path, |ui| {
            ui.list(directory.entries.len())
                .row_height(colors.row_height)
                .fill()
                .show(|ui, index| {
                    let entry = &directory.entries[index];
                    ui.row().fill().px(5).items_center().children(|ui| {
                        if entry.is_dir {
                            let mut selected = false;
                            if ui
                                .sidebar_item(&mut selected, true, &entry.name)
                                .icon(IconName::Folder)
                                .disabled(loading)
                                .changed()
                            {
                                open = Some(entry.path.clone());
                            }
                        } else {
                            ui.row()
                                .w_fill()
                                .h_fill()
                                .pl(8)
                                .pr(4)
                                .items_center()
                                .gap(8)
                                .children(|ui| {
                                    ui.icon(IconName::File)
                                        .size(14)
                                        .text_color(colors.muted_foreground);
                                    ui.text(&entry.name).w_fill().truncate();
                                    if icon_button(
                                        ui,
                                        format_args!("Download {}", entry.name),
                                        IconName::DownloadLine,
                                    )
                                    .disabled(!can_download)
                                    .clicked()
                                    {
                                        download = Some(PendingDownload {
                                            session_id,
                                            name: entry.name.clone(),
                                            remote: entry.path.clone(),
                                        });
                                    }
                                });
                        }
                    });
                });
        });
    }

    download_status(ui, files);
    if let Some(path) = open {
        let waker = ui.waker();
        files.open(&remote.destination, path, move || waker.wake());
        ui.request_repaint();
    }
    download
}

fn download_status(ui: &mut Ui<'_>, files: &mut RemoteFiles) {
    if let Some((name, can_cancel)) = files.downloading() {
        ui.separator();
        let cancel = ui
            .row()
            .w_fill()
            .px(10)
            .py(6)
            .gap(6)
            .items_center()
            .children(|ui| {
                let action = if can_cancel {
                    "Downloading"
                } else {
                    "Canceling"
                };
                ui.text(format_args!("{action} {name}…"))
                    .text_sm()
                    .w_fill()
                    .truncate();
                ui.button("Cancel")
                    .small()
                    .ghost()
                    .disabled(!can_cancel)
                    .clicked()
            });
        if cancel {
            files.cancel_download();
            ui.request_repaint();
        }
    } else if let Some(notice) = &files.download_notice {
        ui.separator();
        let colors = ui.theme();
        ui.column()
            .w_fill()
            .px(10)
            .py(8)
            .children(|ui| match notice {
                DownloadNotice::Saved(path) => {
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy();
                    ui.text(format_args!("Saved {name}")).text_sm().truncate();
                }
                DownloadNotice::Failed(error) => {
                    ui.text(format_args!("Download failed. {error}"))
                        .text_sm()
                        .text_color(colors.danger);
                }
                DownloadNotice::Canceled => {
                    ui.text("Download canceled").text_sm().muted();
                }
            });
    }
}
