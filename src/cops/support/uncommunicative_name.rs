//! Names of parameters that say too little: RuboCop's `UncommunicativeName`.

use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Node, Slot, Span};

pub struct UncommunicativeName {
    min_length: i64,
    allows_numbers: bool,
    allowed: Vec<String>,
    forbidden: Vec<String>,
}

impl UncommunicativeName {
    /// # Errors
    /// If `MinNameLength` is not a number.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        Ok(Self {
            min_length: config.minimum("MinNameLength")?,
            allows_numbers: config.is_on("AllowNamesEndingInNumbers"),
            allowed: config.names("AllowedNames"),
            forbidden: config.names("ForbiddenNames"),
        })
    }

    /// `what` is in front of `parameter` in the messages.
    pub fn check<'a>(&self, method: Node<'a>, what: [&str; 2], cx: &mut Cx<'a>) {
        for parameter in method.arguments() {
            match parameter.slots().next() {
                Some(Slot::Name(name)) => self.check_name(parameter, name, what, cx),
                // RuboCop goes by how it prints the first part of `(a, b)`.
                Some(Slot::Node(part)) => {
                    let has_uppercase = part.source().contains(char::is_uppercase);
                    if has_uppercase || self.min_length > 8 {
                        cx.hand_over("the name of a parameter with parts");
                    }
                }
                _ => {}
            }
        }
    }

    fn check_name<'a>(
        &self,
        parameter: Node<'a>,
        full_name: &str,
        [what, capitalized]: [&str; 2],
        cx: &mut Cx<'a>,
    ) {
        let name = full_name.trim_start_matches('_');
        if full_name == "_" || self.allowed.iter().any(|allowed| allowed == name) {
            return;
        }
        let sigil = match parameter.kind() {
            Kind::Restarg => 1,
            Kind::Kwrestarg => 2,
            _ => 0,
        };
        let start = parameter.span().start;
        let length = full_name.chars().count() + sigil;
        let rest = cx.source().text()[start as usize..].char_indices();
        let end = rest.map(|(at, c)| at + c.len_utf8()).nth(length - 1);
        let at = Span::new(start, start + end.unwrap_or(0) as u32);
        if self.forbidden.iter().any(|forbidden| forbidden == name) {
            let message = format!("Do not use {name} as a name for a {what} parameter.");
            cx.offense(at, message);
        }
        if name.contains(char::is_uppercase) {
            let message = format!("Only use lowercase characters for {what} parameter.");
            cx.offense(at, message);
        }
        if (name.chars().count() as i64) < self.min_length {
            let message = format!(
                "{capitalized} parameter must be at least {} characters long.",
                self.min_length
            );
            cx.offense(at, message);
        }
        if !self.allows_numbers && name.ends_with(|c: char| c.is_ascii_digit()) {
            cx.offense(at, format!("Do not end {what} parameter with a number."));
        }
    }
}
