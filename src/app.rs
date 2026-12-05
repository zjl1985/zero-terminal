use cpui::{App, IconName, Motion, Ui};

use crate::{session::Session, ssh, terminal, theme};

const PANE_GAP: f32 = 5.0;
const PANE_RADIUS: f32 = 9.0;
const SESSIONS_WIDTH: f32 = 216.0;
const FILES_WIDTH: f32 = 232.0;

pub(crate) struct Workspace {
    sessions: Vec<Session>,
    active: Option<usize>,
    next_id: usize,
    hosts: Vec<String>,
    host: String,
    port: String,
    connect_error: Option<String>,
    sessions_open: bool,
    folder_open: bool,
    panes_settled: bool,
    focus_requested: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            sessions: Vec::new(),
            active: None,
            next_id: 1,
            hosts: ssh::config_aliases(),
            host: String::new(),
            port: String::new(),
            connect_error: None,
            sessions_open: true,
            folder_open: true,
            panes_settled: true,
            focus_requested: true,
        }
    }
}

impl App for Workspace {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        for session in &mut self.sessions {
            if session.terminal.update() {
                ui.request_repaint();
            }
            session.files.update();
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
        ui.row()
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
                    let session = self
                        .sessions
                        .iter_mut()
                        .find(|session| Some(session.id) == self.active);
                    ui.row()
                        .w(FILES_WIDTH * files)
                        .h_fill()
                        .overflow_hidden()
                        .children(|ui| {
                            folder_pane(
                                ui,
                                session.filter(|session| session.terminal.is_running()),
                                header_height,
                            );
                        });
                }
            });
    }
}

impl Workspace {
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
                        if ui
                            .button("New session")
                            .small()
                            .ghost()
                            .icon(IconName::Plus)
                            .icon_only()
                            .tooltip("New session")
                            .clicked()
                        {
                            self.active = None;
                            self.host.clear();
                            self.port.clear();
                            self.connect_error = None;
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
                            ui.sidebar_item(
                                &mut self.active,
                                Some(session.id),
                                &session.destination,
                            )
                            .icon(IconName::Terminal)
                            .when(!session.terminal.is_running(), |item| item.badge("Ended"))
                            .tooltip(&session.destination);
                        });
                    }
                    if !self.hosts.is_empty() {
                        ui.sidebar_label("SSH Hosts");
                        let mut selected_host = self.active.is_none().then_some(self.host.as_str());
                        for alias in &self.hosts {
                            let selected = ui.key(("ssh-host", alias), |ui| {
                                ui.sidebar_item(&mut selected_host, Some(alias.as_str()), alias)
                                    .icon(IconName::Server)
                                    .tooltip(alias)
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
            self.connect_error = None;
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
                            ui.text(&session.destination)
                                .font_semibold()
                                .truncate()
                                .tooltip(&session.destination);
                            ui.button("Close session")
                                .small()
                                .ghost()
                                .icon(IconName::Close)
                                .icon_only()
                                .tooltip("Close session")
                                .clicked()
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
                    let status = error.unwrap_or(if running {
                        "OpenSSH running"
                    } else {
                        "Session ended"
                    });
                    let dot = if error.is_some() {
                        colors.danger
                    } else if running {
                        colors.success
                    } else {
                        colors.muted_foreground
                    };
                    ui.column().size(6, 6).rounded(3).bg(dot).children(|_| {});
                    ui.text(if error.is_some() {
                        "Input error"
                    } else if running {
                        "Running"
                    } else {
                        "Ended"
                    })
                    .text_sm()
                    .muted()
                    .tooltip(status);
                }
                let tip = if self.folder_open {
                    "Hide remote files"
                } else {
                    "Show remote files"
                };
                if ui
                    .toggle(&mut self.folder_open, "Files")
                    .small()
                    .icon(IconName::PanelRight)
                    .tooltip(tip)
                    .changed()
                {
                    ui.request_repaint();
                }
                close
            });
        ui.separator();
        let Some(index) = index else {
            self.connect_form(ui);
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

    fn connect_form(&mut self, ui: &mut Ui<'_>) {
        let colors = ui.theme();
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
                        ui.heading("New SSH session").text_size(18).font_semibold();
                    });
                    ui.column()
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
                                        .tooltip("Use the SSH config port when empty")
                                        .w_fill()
                                        .submitted()
                                });
                                from_host || from_port
                            });
                            if let Some(error) = &self.connect_error {
                                ui.text(error).text_sm().text_color(colors.danger);
                            }
                            ui.row().w_fill().justify_end().children(|ui| {
                                ui.button("Connect")
                                    .primary()
                                    .icon_end(IconName::ArrowRight)
                                    .clicked()
                            }) || from_input
                        })
                })
            });

        if submit {
            let waker = ui.waker();
            let session = ssh::Destination::parse(&self.host, &self.port).and_then(|destination| {
                Session::connect(self.next_id, destination, move || waker.wake())
            });
            match session {
                Ok(session) => {
                    self.active = Some(session.id);
                    self.sessions.push(session);
                    self.host.clear();
                    self.port.clear();
                    self.connect_error = None;
                    self.focus_requested = true;
                    self.next_id += 1;
                }
                Err(error) => self.connect_error = Some(format!("{error:#}")),
            }
            ui.request_repaint();
        }
    }
}

fn files_title(ui: &mut Ui<'_>) {
    let muted = ui.theme().muted_foreground;
    ui.icon(IconName::Folder).size(15).text_color(muted);
    ui.text("Remote files").font_semibold().truncate();
}

fn folder_pane(ui: &mut Ui<'_>, session: Option<&mut Session>, header_height: f32) {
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
            let Some(session) = session else {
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
                    ui.text("Connect to browse files.").muted().text_sm();
                });
                return;
            };
            ui.key(session.id, |ui| {
                remote_directory(ui, session, header_height)
            });
        });
}

fn remote_directory(ui: &mut Ui<'_>, session: &mut Session, header_height: f32) {
    let files = &mut session.files;
    let loading = files.loading();
    let mut open = None;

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
                if ui
                    .button("Up")
                    .small()
                    .ghost()
                    .icon(IconName::ArrowUp)
                    .icon_only()
                    .tooltip("Parent directory")
                    .disabled(loading || parent.is_none())
                    .clicked()
                {
                    open = parent;
                }
                if ui
                    .button("Refresh")
                    .small()
                    .ghost()
                    .icon(IconName::Refresh)
                    .icon_only()
                    .tooltip("Refresh directory")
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
                ui.text(&directory.path)
                    .mono()
                    .text_sm()
                    .muted()
                    .truncate()
                    .tooltip(&directory.path);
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
                                .tooltip(&entry.name)
                                .changed()
                            {
                                open = Some(entry.path.clone());
                            }
                        } else {
                            ui.row()
                                .w_fill()
                                .h_fill()
                                .px(8)
                                .items_center()
                                .gap(8)
                                .children(|ui| {
                                    ui.icon(IconName::File)
                                        .size(14)
                                        .text_color(colors.muted_foreground);
                                    ui.text(&entry.name).truncate().tooltip(&entry.name);
                                });
                        }
                    });
                });
        });
    }

    if let Some(path) = open {
        let waker = ui.waker();
        files.open(&session.destination, path, move || waker.wake());
        ui.request_repaint();
    }
}
