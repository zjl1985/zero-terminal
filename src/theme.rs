use cpui::{Color, Theme};

pub(crate) fn light() -> Theme {
    Theme {
        background: Color::hex(0xe0ded7),
        foreground: Color::hex(0x1d1c1a),
        surface: Color::hex(0xebe9e2),
        muted: Color::hex(0xdedad3),
        muted_foreground: Color::hex(0x56544f),
        border: Color::hex(0xcfccc4),
        border_strong: Color::hex(0x7e7b72),
        secondary: Color::hex(0xdedad3),
        secondary_foreground: Color::hex(0x3f3c36),
        accent_foreground: Color::hex(0xf6f4ed),
        ring: Color::hex(0x716a5c).alpha(0.38),
        success: Color::hex(0x45634b),
        danger: Color::hex(0x944b3b),
        tooltip: Color::hex(0xefede6),
        tooltip_foreground: Color::hex(0x1d1c1a),
        row_height: 29.0,
        ..Theme::light()
            .compact()
            .with_radius(6)
            .with_accent(Color::hex(0x262521))
    }
}

pub(crate) fn dark() -> Theme {
    Theme {
        background: Color::hex(0x0a0a09),
        foreground: Color::hex(0xedebe5),
        surface: Color::hex(0x1b1a18),
        muted: Color::hex(0x343129),
        muted_foreground: Color::hex(0xa3a199),
        border: Color::hex(0x302e29),
        border_strong: Color::hex(0x786f61),
        secondary: Color::hex(0x25231f),
        secondary_foreground: Color::hex(0xd4d2cb),
        accent_foreground: Color::hex(0x1a1917),
        ring: Color::hex(0xc3b18b).alpha(0.38),
        success: Color::hex(0xc3ceb2),
        danger: Color::hex(0xe8a898),
        tooltip: Color::hex(0x24221e),
        tooltip_foreground: Color::hex(0xedebe5),
        row_height: 29.0,
        ..Theme::dark()
            .compact()
            .with_radius(6)
            .with_accent(Color::hex(0xded9ce))
    }
}

pub(crate) fn terminal_background(theme: Theme) -> Color {
    if theme.is_dark() {
        Color::hex(0x121211)
    } else {
        Color::hex(0xf2f0e9)
    }
}
