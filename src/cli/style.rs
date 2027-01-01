//! Terminal colors, as the Rainbow gem writes them.

use crate::config::Env;
use crate::cop::Severity;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    pub(crate) enabled: bool,
}

const GREEN: &str = "32";
const YELLOW: &str = "33";
const RED: &str = "31";
const MAGENTA: &str = "35";
const CYAN: &str = "36";
const GRAY: &str = "38;5;188";

impl Style {
    /// RuboCop colors nothing on its own unless both output streams are
    /// terminals.
    pub(crate) fn for_messages(color: Option<bool>, env: &Env, terminals: bool) -> Self {
        let wanted = terminals && env.var("TERM") != Some("dumb");
        let forced = env.var("CLICOLOR_FORCE") == Some("1");
        Self {
            enabled: color.unwrap_or(wanted || forced),
        }
    }

    /// For results, which may go to a file.
    pub(crate) fn for_output(self, color: Option<bool>, is_terminal: bool) -> Self {
        Self {
            enabled: color.unwrap_or(self.enabled && is_terminal),
        }
    }

    fn paint(self, text: &str, code: &str) -> String {
        if !self.enabled {
            return text.into();
        }
        // A color that is already there stays in front.
        let mut at = 0;
        while let Some(rest) = text[at..].strip_prefix("\x1b[") {
            let digits = rest.find(|c: char| !c.is_ascii_digit() && c != ';');
            match digits {
                Some(end) if rest[end..].starts_with('m') => at += end + 3,
                _ => break,
            }
        }
        let (before, text) = text.split_at(at);
        let end = if text.ends_with("\x1b[0m") {
            ""
        } else {
            "\x1b[0m"
        };
        format!("{before}\x1b[{code}m{text}{end}")
    }

    pub(crate) fn green(self, text: &str) -> String {
        self.paint(text, GREEN)
    }

    pub(crate) fn yellow(self, text: &str) -> String {
        self.paint(text, YELLOW)
    }

    pub(crate) fn red(self, text: &str) -> String {
        self.paint(text, RED)
    }

    pub(crate) fn magenta(self, text: &str) -> String {
        self.paint(text, MAGENTA)
    }

    pub(crate) fn cyan(self, text: &str) -> String {
        self.paint(text, CYAN)
    }

    /// The severity's letter.
    pub(crate) fn code(self, severity: Severity) -> String {
        let color = match severity {
            Severity::Info => GRAY,
            Severity::Refactor | Severity::Convention => YELLOW,
            Severity::Warning => MAGENTA,
            Severity::Error | Severity::Fatal => RED,
        };
        self.paint(severity_code(severity), color)
    }
}

pub(crate) fn severity_code(severity: Severity) -> &'static str {
    ["I", "R", "C", "W", "E", "F"][severity as usize]
}
