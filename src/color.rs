use std::ffi::OsStr;

/// When to color output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum ColorWhen {
    Always,
    Never,
    /// Only when stdout is a terminal and NO_COLOR is unset or empty.
    #[default]
    Auto,
}

/// Whether WHEN colors the output, given whether stdout is a terminal and
/// the value of NO_COLOR.
pub fn color_enabled(when: ColorWhen, is_tty: bool, no_color: Option<&OsStr>) -> bool {
    match when {
        ColorWhen::Always => true,
        ColorWhen::Never => false,
        ColorWhen::Auto => is_tty && no_color.is_none_or(OsStr::is_empty),
    }
}

/// What a piece of output is colored as.
#[derive(Clone, Copy)]
pub(crate) enum Paint {
    Id,
    Ready,
    Claimed,
    Blocked,
    Done,
}

impl Paint {
    fn code(self) -> &'static str {
        match self {
            Self::Ready => "32",
            Self::Claimed => "33",
            Self::Blocked => "31",
            Self::Done => "90",
            Self::Id => "35",
        }
    }
}

pub(crate) fn paint(color: bool, text: &str, key: Paint) -> String {
    if color && !text.is_empty() {
        format!("\x1b[{}m{text}\x1b[0m", key.code())
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_colors_only_a_terminal_without_no_color() {
        assert!(color_enabled(ColorWhen::Auto, true, None));
        assert!(color_enabled(ColorWhen::Auto, true, Some(OsStr::new(""))));
        assert!(!color_enabled(ColorWhen::Auto, true, Some(OsStr::new("1"))));
        assert!(!color_enabled(ColorWhen::Auto, false, None));
    }

    #[test]
    fn always_and_never_ignore_the_terminal() {
        assert!(color_enabled(
            ColorWhen::Always,
            false,
            Some(OsStr::new("1"))
        ));
        assert!(!color_enabled(ColorWhen::Never, true, None));
    }

    #[test]
    fn empty_text_stays_plain() {
        assert_eq!(paint(true, "", Paint::Id), "");
        assert_eq!(paint(true, "x", Paint::Id), "\x1b[35mx\x1b[0m");
    }
}
