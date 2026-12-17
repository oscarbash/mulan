//! Markup functions for applying pretty styles to user-facing messages.

use std::fmt::{self, Display};

use owo_colors::OwoColorize as _;

/// A wrapper around [`owo_colors`] that only styles the provided text
/// in supported environments (e.g., without `NO_COLOR=1`).
pub struct StderrStyled(String, owo_colors::Style);

impl Display for self::StderrStyled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .if_supports_color(owo_colors::Stream::Stderr, |s| s.style(self.1))
            .fmt(f)
    }
}

/// Styles filesystem paths.
pub const fn fs_path(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().cyan().bold())
}

/// Styles web links.
pub const fn link(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().cyan().bold().underline())
}

/// Styles code: message keys, parameter types, config keys, commands.
pub const fn code(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().yellow())
}

/// Styles locale names.
pub const fn locale(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().bold())
}

/// Styles OS error messages.
pub const fn os_error(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().red().italic())
}

/// Makes text bold.
pub const fn bold(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().bold())
}

/// Styles short labels like ` Mulan ` in headings.
/// Put spaces around the text to pad the background.
pub const fn badge(s: String) -> self::StderrStyled {
    self::StderrStyled(s, owo_colors::Style::new().red().reversed().bold())
}
