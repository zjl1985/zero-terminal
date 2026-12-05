use cpui::{Color, Theme};

pub(crate) fn light() -> Theme {
    Theme {
        background: Color::hex(0xe7e9ee),
        foreground: Color::hex(0x202632),
        surface: Color::hex(0xf3f4f7),
        muted: Color::hex(0xe3e8f5),
        muted_foreground: Color::hex(0x5c6676),
        border: Color::hex(0xdce0e8),
        border_strong: Color::hex(0xbcc5d4),
        secondary: Color::hex(0xe8ecf4),
        accent_foreground: Color::hex(0xffffff),
        row_height: 29.0,
        ..Theme::light()
            .compact()
            .with_radius(6)
            .with_accent(Color::hex(0x465cb2))
    }
}

pub(crate) fn dark() -> Theme {
    Theme {
        background: Color::hex(0x1b1d23),
        foreground: Color::hex(0xe5e8ef),
        surface: Color::hex(0x252830),
        muted: Color::hex(0x343c52),
        muted_foreground: Color::hex(0xa0a8b8),
        border: Color::hex(0x343843),
        border_strong: Color::hex(0x535d73),
        secondary: Color::hex(0x303643),
        accent_foreground: Color::hex(0x171e32),
        row_height: 29.0,
        ..Theme::dark()
            .compact()
            .with_radius(6)
            .with_accent(Color::hex(0xa9bcf7))
    }
}

pub(crate) fn terminal_background(theme: Theme) -> Color {
    if theme.is_dark() {
        Color::hex(0x21242b)
    } else {
        Color::hex(0xfbfcfe)
    }
}
