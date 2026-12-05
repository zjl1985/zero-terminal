use cpui::{App, IconName, Ui};

use crate::{session::Session, ssh::Destination, terminal};

pub(crate) struct Workspace {
    sessions: Vec<Session>,
    active: Option<usize>,
    next_id: usize,
    host: String,
    port: String,
    connect_error: Option<String>,
    folder_open: bool,
    focus_requested: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            sessions: Vec::new(),
            active: None,
            next_id: 1,
            host: String::new(),
            port: String::new(),
            connect_error: None,
            folder_open: true,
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
        }

        ui.column().fill().children(|ui| {
            self.toolbar(ui);
            ui.separator();
            ui.row().fill().children(|ui| {
                self.session_list(ui);
                vertical_divider(ui);
                ui.column().fill().children(|ui| self.main_pane(ui));
                if self.folder_open {
                    vertical_divider(ui);
                    folder_pane(ui);
                }
            });
        });
    }
}

impl Workspace {
    fn toolbar(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.row()
            .w_fill()
            .h(54)
            .px(16)
            .gap(10)
            .items_center()
            .bg_surface()
            .children(|ui| {
                ui.icon(IconName::Terminal)
                    .size(20)
                    .text_color(theme.accent);
                ui.text("Zero Terminal").text_size(16).font_semibold();
                ui.spacer();
                if ui
                    .toggle(&mut self.folder_open, "Folder")
                    .small()
                    .outline()
                    .icon(IconName::Folder)
                    .changed()
                {
                    ui.request_repaint();
                }
            });
    }

    fn session_list(&mut self, ui: &mut Ui<'_>) {
        let previous = self.active;
        ui.column().w(208).h_fill().bg_surface().children(|ui| {
            ui.row()
                .w_fill()
                .h(50)
                .px(14)
                .items_center()
                .gap(6)
                .children(|ui| {
                    ui.text("Sessions").font_semibold();
                    ui.spacer();
                    if ui
                        .button("New")
                        .small()
                        .ghost()
                        .icon(IconName::Plus)
                        .clicked()
                    {
                        self.active = None;
                        self.connect_error = None;
                        self.focus_requested = true;
                    }
                });
            ui.scroll().fill().px(8).gap(4).children(|ui| {
                if self.sessions.is_empty() {
                    ui.column().p(6).children(|ui| {
                        ui.text("No sessions yet").muted().text_sm();
                    });
                }
                for session in &self.sessions {
                    ui.key(session.id, |ui| {
                        ui.sidebar_item(&mut self.active, Some(session.id), &session.destination)
                            .icon(IconName::Terminal);
                    });
                }
            });
        });
        self.focus_requested |= self.active != previous;
    }

    fn main_pane(&mut self, ui: &mut Ui<'_>) {
        let Some(index) = self
            .sessions
            .iter()
            .position(|session| Some(session.id) == self.active)
        else {
            self.connect_form(ui);
            return;
        };

        let session = &mut self.sessions[index];
        let close =
            ui.row()
                .w_fill()
                .h(50)
                .px(14)
                .gap(10)
                .items_center()
                .children(|ui| {
                    ui.text(&session.destination).font_semibold().truncate();
                    ui.spacer();
                    let status = session.terminal.input_error().unwrap_or(
                        if session.terminal.is_running() {
                            "OpenSSH running"
                        } else {
                            "Session ended"
                        },
                    );
                    ui.text(status).text_sm().muted().truncate();
                    ui.button("Close").small().ghost().clicked()
                });
        ui.separator();
        if close {
            self.sessions.remove(index);
            self.active = self
                .sessions
                .get(index.min(self.sessions.len().saturating_sub(1)))
                .map(|session| session.id);
            self.focus_requested = true;
            ui.request_repaint();
        } else {
            ui.key(session.id, |ui| {
                terminal::view::show(ui, &mut session.terminal, &mut self.focus_requested)
            });
        }
    }

    fn connect_form(&mut self, ui: &mut Ui<'_>) {
        let submit = ui.column().fill().center().px(20).children(|ui| {
            ui.column().w_fill().max_w(392).gap(16).children(|ui| {
                ui.column().gap(6).children(|ui| {
                    ui.heading("Connect over SSH").text_size(24);
                    ui.text("Use a hostname or an alias from your SSH config.")
                        .muted();
                });
                let from_input = ui.row().w_fill().gap(10).children(|ui| {
                    let from_host = ui.column().w_fill().gap(6).children(|ui| {
                        ui.text("Host").text_sm().font_medium();
                        let host = ui
                            .text_input(&mut self.host)
                            .placeholder("user@hostname")
                            .aria_label("Host")
                            .w_fill()
                            .response();
                        if std::mem::take(&mut self.focus_requested) {
                            ui.focus(&host);
                        }
                        host.submitted()
                    });
                    let from_port = ui.column().w(94).gap(6).children(|ui| {
                        ui.text("Port").text_sm().font_medium();
                        ui.text_input(&mut self.port)
                            .placeholder("Default")
                            .aria_label("Port")
                            .w_fill()
                            .submitted()
                    });
                    from_host || from_port
                });
                if let Some(error) = &self.connect_error {
                    let color = ui.theme().danger;
                    ui.text(error).text_sm().text_color(color);
                }
                ui.button("Connect")
                    .primary()
                    .icon(IconName::Terminal)
                    .clicked()
                    || from_input
            })
        });

        if submit {
            let waker = ui.waker();
            let session = Destination::parse(&self.host, &self.port).and_then(|destination| {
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

fn vertical_divider(ui: &mut Ui<'_>) {
    let border = ui.theme().border;
    ui.column().w(1).h_fill().bg(border).children(|_| {});
}

fn folder_pane(ui: &mut Ui<'_>) {
    let muted = ui.theme().muted_foreground;
    ui.column().w(224).h_fill().bg_surface().children(|ui| {
        ui.row()
            .w_fill()
            .h(50)
            .px(14)
            .items_center()
            .gap(8)
            .children(|ui| {
                ui.icon(IconName::Folder).size(16).text_color(muted);
                ui.text("Folder").font_semibold();
            });
        ui.separator();
        ui.column().p(14).children(|ui| {
            ui.text("Remote file browsing is planned.")
                .muted()
                .text_sm();
        });
    });
}
