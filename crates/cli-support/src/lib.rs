//! What Torso's command lines share, so they look and read alike: [`STYLES`] for their colours and
//! [`examples`] for the Examples section ending their help.
//!
//! ```ignore
//! #[derive(clap::Parser)]
//! #[command(
//!     name = "torso-formula",
//!     styles = torso_cli_support::STYLES,
//!     arg_required_else_help = true,
//!     after_help = torso_cli_support::examples(&[
//!         ("List the functions", "torso-formula functions"),
//!     ]),
//! )]
//! pub struct Cli { /* … */ }
//! ```

use std::fmt::Write as _;

use clap::builder::StyledStr;
use clap::builder::styling::{AnsiColor, Effects, Style, Styles};

const HEADER: Style = AnsiColor::Green.on_default().effects(Effects::BOLD);
const LITERAL: Style = AnsiColor::Cyan.on_default().effects(Effects::BOLD);
const DIM: Style = Style::new().effects(Effects::DIMMED);

/// The colours of every Torso command line's help and errors. Plain text when output isn't a
/// terminal or `NO_COLOR` is set (clap strips them).
pub const STYLES: Styles = Styles::styled()
    .header(HEADER)
    .usage(HEADER)
    .literal(LITERAL)
    .placeholder(AnsiColor::Cyan.on_default())
    .error(AnsiColor::Red.on_default().effects(Effects::BOLD))
    .valid(LITERAL)
    .invalid(AnsiColor::Yellow.on_default().effects(Effects::BOLD));

/// An Examples section for `after_help`: each a description and the command line it explains.
#[must_use]
pub fn examples(items: &[(&str, &str)]) -> StyledStr {
    let mut s = String::new();
    let _ = write!(s, "{HEADER}Examples:{HEADER:#}");
    for (what, command) in items {
        let _ = write!(
            s,
            "\n  {DIM}# {what}{DIM:#}\n  {LITERAL}{command}{LITERAL:#}"
        );
    }
    StyledStr::from(s)
}

/// A heading styled like clap's own (`Usage:`, `Commands:`), for help sections written by hand.
#[must_use]
pub fn heading(text: &str) -> String {
    format!("{HEADER}{text}{HEADER:#}")
}

/// A command, option or product name styled like clap's literals.
#[must_use]
pub fn literal(text: &str) -> String {
    format!("{LITERAL}{text}{LITERAL:#}")
}
