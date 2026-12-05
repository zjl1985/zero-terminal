use std::num::NonZeroU16;

use cpui::{Color, Font, Key, KeyCode, Painter, Rect, Shortcut, Sizing, Ui};
use vt100::Screen;

use super::Terminal;

const FONT: Font = Font::mono(14.0);
const LINE_HEIGHT: f32 = 20.0;
const PADDING: f32 = 16.0;
const ANSI_DARK: [u32; 16] = [
    0x171a20, 0xe7878f, 0x93c8a2, 0xddbd82, 0x98adee, 0xc1a4de, 0x83bfcf, 0xdde2ee, 0x737f94,
    0xf49da5, 0xb1dfbc, 0xeecf8f, 0xb4c6ff, 0xd9bae8, 0xa0d4e0, 0xffffff,
];
const ANSI_LIGHT: [u32; 16] = [
    0x232b38, 0xa9344a, 0x346548, 0x855b0d, 0x36569f, 0x794992, 0x266575, 0xebedf5, 0x65718c,
    0xc7475c, 0x407d59, 0x946407, 0x4c64a9, 0x9254a3, 0x347586, 0xffffff,
];

pub(crate) fn show(
    ui: &mut Ui<'_>,
    terminal: &mut Terminal,
    focus_requested: &mut bool,
    resize_terminal: bool,
) {
    let running = terminal.is_running();
    let response = ui
        .canvas(Sizing::FILL, Sizing::FILL)
        .keys(&[Key::Tab, Key::Escape, Key::PageUp, Key::PageDown])
        .ime()
        .aria_label("SSH terminal")
        .paint(|painter| {
            let (width, height) = painter.size();
            let cell_width = painter.measure(FONT, "M").max(1.0);
            if resize_terminal && width > PADDING * 2.0 && height > PADDING * 2.0 {
                let rows = cells_that_fit(height, LINE_HEIGHT);
                let cols = cells_that_fit(width, cell_width);
                terminal.resize(rows, cols);
            }
            paint_screen(painter, terminal.screen(), cell_width, running);
        });

    if std::mem::take(focus_requested) {
        ui.focus(&response);
        ui.request_repaint();
    }
    if response.hovered() && ui.input().scroll != 0.0 {
        let rows = ui.input().scroll / LINE_HEIGHT;
        let step = -(rows.signum() * rows.abs().ceil()) as isize;
        terminal.scroll(step);
        ui.request_repaint();
    }
    if !running || !response.focused() {
        return;
    }

    let screen = terminal.screen();
    let mut bytes = Vec::new();
    let pasted = ui.input().shortcuts.contains(&Shortcut::command('v'));
    if let Some(ime) = ui.ime_on(&response) {
        let text = ime.text();
        if pasted && screen.bracketed_paste() && !text.is_empty() {
            bytes.extend_from_slice(b"\x1b[200~");
            bytes.extend_from_slice(text.as_bytes());
            bytes.extend_from_slice(b"\x1b[201~");
        } else {
            bytes.extend_from_slice(text.as_bytes());
        }
    }
    for shortcut in &ui.input().shortcuts {
        if let Some(byte) = control_byte(*shortcut) {
            bytes.push(byte);
        }
    }
    for &key in &ui.input().keys {
        if !ui.key_pressed_on(&response, key) {
            continue;
        }
        bytes.extend_from_slice(key_bytes(
            key,
            screen.application_cursor(),
            ui.input().shift,
        ));
        if key == Key::Tab {
            // CPUI also advances widget focus on Tab. Restore the live terminal's focus.
            *focus_requested = true;
        }
    }
    if !bytes.is_empty() {
        terminal.write(bytes);
        ui.request_repaint();
    }
}

fn cells_that_fit(area: f32, cell: f32) -> NonZeroU16 {
    let count = ((area - PADDING * 2.0) / cell).clamp(1.0, f32::from(i16::MAX));
    NonZeroU16::new(count as u16).expect("cell count is positive")
}

fn paint_screen(painter: &mut Painter<'_>, screen: &Screen, cell_width: f32, running: bool) {
    let theme = *painter.theme();
    let background = crate::theme::terminal_background(theme);
    let palette = if theme.is_dark() {
        &ANSI_DARK
    } else {
        &ANSI_LIGHT
    };
    let (rows, cols) = screen.size();
    for row in 0..rows.get() {
        let y = PADDING + f32::from(row) * LINE_HEIGHT;
        for col in 0..cols.get() {
            let Some(cell) = screen.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let x = PADDING + f32::from(col) * cell_width;
            let width = if cell.is_wide() {
                2.0 * cell_width
            } else {
                cell_width
            };
            let mut fg = terminal_color(cell.fgcolor(), theme.foreground, palette);
            let mut bg = terminal_color(cell.bgcolor(), background, palette);
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            if bg != background {
                painter.rect(Rect::new(x, y, width, LINE_HEIGHT), bg);
            }
            if cell.has_contents() {
                let font = if cell.bold() { FONT.bold() } else { FONT };
                painter.text(font, (x, y + 1.0), cell.contents(), fg);
            }
            if cell.underline() {
                painter.rect(Rect::new(x, y + LINE_HEIGHT - 3.0, width, 1.0), fg);
            }
        }
    }
    if running && !screen.hide_cursor() && screen.scrollback() == 0 {
        let (row, col) = screen.cursor_position();
        let x = PADDING + f32::from(col.min(cols.get() - 1)) * cell_width;
        let y = PADDING + f32::from(row) * LINE_HEIGHT;
        painter.rect(
            Rect::new(x, y + LINE_HEIGHT - 2.0, cell_width, 2.0),
            painter.theme().accent,
        );
        painter.ime_caret(Rect::new(x, y, cell_width, LINE_HEIGHT));
    }
}

fn terminal_color(color: vt100::Color, default: Color, palette: &[u32; 16]) -> Color {
    match color {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => rgb(r, g, b),
        vt100::Color::Idx(index @ 0..=15) => Color::hex(palette[usize::from(index)]),
        vt100::Color::Idx(index @ 16..=231) => {
            let index = index - 16;
            let step = [0, 95, 135, 175, 215, 255];
            rgb(
                step[usize::from(index / 36)],
                step[usize::from(index / 6 % 6)],
                step[usize::from(index % 6)],
            )
        }
        vt100::Color::Idx(index) => {
            let gray = 8 + (index - 232) * 10;
            rgb(gray, gray, gray)
        }
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::hex(u32::from_be_bytes([0, r, g, b]))
}

fn control_byte(shortcut: Shortcut) -> Option<u8> {
    if !shortcut.mods.ctrl
        || shortcut.mods.cmd
        || shortcut.mods.alt
        || shortcut.mods.shift
        || shortcut == Shortcut::command('v')
    {
        return None;
    }
    match shortcut.key {
        KeyCode::Char(character @ 'a'..='z') => Some(character as u8 - b'a' + 1),
        KeyCode::Char(character @ '['..=']') => Some(character as u8 - b'[' + 27),
        KeyCode::Named(Key::Space) => Some(0),
        _ => None,
    }
}

fn key_bytes(key: Key, application_cursor: bool, shift: bool) -> &'static [u8] {
    match key {
        Key::Enter => b"\r",
        Key::Tab if shift => b"\x1b[Z",
        Key::Tab => b"\t",
        Key::Escape => b"\x1b",
        Key::Backspace => b"\x7f",
        Key::Delete => b"\x1b[3~",
        Key::PageUp => b"\x1b[5~",
        Key::PageDown => b"\x1b[6~",
        Key::Up if application_cursor => b"\x1bOA",
        Key::Down if application_cursor => b"\x1bOB",
        Key::Right if application_cursor => b"\x1bOC",
        Key::Left if application_cursor => b"\x1bOD",
        Key::Up => b"\x1b[A",
        Key::Down => b"\x1b[B",
        Key::Right => b"\x1b[C",
        Key::Left => b"\x1b[D",
        Key::Home => b"\x1b[H",
        Key::End => b"\x1b[F",
        _ => b"",
    }
}
