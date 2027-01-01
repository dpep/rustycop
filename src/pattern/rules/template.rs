//! What a rule's texts and edits refer to: `{1}`, `{_name}`, `{node}`, a part
//! of any of them, or a named group of a `source` regexp.

use crate::pattern::Capture;
use crate::pattern::compile::{Compiled, did_you_mean};
use crate::pattern::run::Names;
use crate::source::{Source, Span};
use crate::tree::{Literal, Node, Part, Slot};
use std::borrow::Cow;

const PARTS: [(&str, Part); 16] = [
    ("keyword", Part::Keyword),
    ("begin", Part::Begin),
    ("end", Part::End),
    ("else", Part::Else),
    ("selector", Part::Selector),
    ("dot", Part::Dot),
    ("operator", Part::Operator),
    ("name", Part::Name),
    ("heredoc_body", Part::HeredocBody),
    ("heredoc_end", Part::HeredocEnd),
    ("question", Part::Question),
    ("colon", Part::Colon),
    ("double_colon", Part::DoubleColon),
    ("in", Part::In),
    ("assoc", Part::Assoc),
    ("assignment", Part::Assignment),
];

/// What a pattern and the regexps of a rule give names to.
pub(super) struct Scope<'s> {
    pub(super) pattern: &'s Compiled,
    pub(super) groups: &'s [String],
}

#[derive(Clone, Debug)]
pub(super) struct Target {
    what: What,
    part: Option<Part>,
}

#[derive(Clone, Copy, Debug)]
enum What {
    Node,
    /// From 0.
    Capture(usize),
    Name(usize),
    Group(usize),
}

/// A match, to read targets from.
pub(super) struct Match<'a> {
    pub(super) node: Node<'a>,
    pub(super) captures: Vec<Capture<'a>>,
    pub(super) names: Names<'a>,
    pub(super) groups: Vec<Group>,
    pub(super) source: &'a Source,
}

/// What a regexp's group matched.
#[derive(Clone, Default)]
pub(super) struct Group {
    pub(super) text: String,
    /// `None` when the text isn't the source's.
    pub(super) at: Option<Span>,
}

impl Target {
    pub(super) const NODE: Target = Target {
        what: What::Node,
        part: None,
    };

    pub(super) fn parse(text: &str, scope: &Scope<'_>) -> Result<Self, String> {
        let part = |name: &str| {
            let known = PARTS.iter().find(|(known, _)| *known == name);
            known.map(|(_, part)| *part)
        };
        if let Some((what, rest)) = text.split_once('.') {
            let what = Self::parse(what, scope)?;
            if matches!(what, Target { part: Some(_), .. }) || matches!(what.what, What::Group(_)) {
                return Err(format!("`{text}`: only a node has parts"));
            }
            let Some(part) = part(rest) else {
                let names = PARTS.iter().map(|(name, _)| *name);
                let hint = did_you_mean(rest, names.clone());
                let names: Vec<&str> = names.collect();
                return Err(format!(
                    "`{rest}` is not a part of a node{hint}; the parts are {}",
                    names.join(", ")
                ));
            };
            return Ok(Target {
                part: Some(part),
                ..what
            });
        }
        let what = if text == "node" {
            What::Node
        } else if let Ok(number) = text.parse::<usize>() {
            let count = scope.pattern.captures;
            if number == 0 || number > count {
                let has = match count {
                    0 => "captures nothing: put `$` before a term".to_owned(),
                    1 => "has one capture".to_owned(),
                    _ => format!("has {count} captures"),
                };
                return Err(format!("there is no capture {number}: the pattern {has}"));
            }
            What::Capture(number - 1)
        } else if let Some(name) = text.strip_prefix('_') {
            match scope.pattern.name(name) {
                Some(number) => What::Name(number),
                None if scope.pattern.names.iter().any(|known| known == name) => {
                    return Err(format!(
                        "`_{name}` is only set in some branches of the pattern"
                    ));
                }
                None => return Err(format!("the pattern has no `_{name}`")),
            }
        } else if let Some(number) = scope.groups.iter().position(|known| known == text) {
            What::Group(number)
        } else if let Some(part) = part(text) {
            return Ok(Target {
                part: Some(part),
                ..Self::NODE
            });
        } else {
            return Err(format!(
                "`{text}` is nothing here; use `node`, a capture's number, a `_name` of the \
                 pattern, or a named group of a `source` regexp. A brace that is only text is written `\\{{`"
            ));
        };
        Ok(Target { what, part: None })
    }

    /// Its text and place. `None` if it is absent, as `nil` is.
    pub(super) fn read<'a>(&self, found: &Match<'a>) -> Option<(Cow<'a, str>, Option<Span>)> {
        let slot = match self.what {
            What::Node => Slot::Node(found.node),
            What::Name(number) => found.names[number],
            What::Group(number) => {
                let group = &found.groups[number];
                return Some((group.text.clone().into(), group.at));
            }
            What::Capture(number) => match &found.captures[number] {
                Capture::One(slot) => *slot,
                Capture::Many(all) => {
                    let mut spans = Vec::new();
                    spans_of(all, &mut spans);
                    let at = spans.into_iter().reduce(Span::join)?;
                    return Some((found.source.slice(at).into(), Some(at)));
                }
            },
        };
        let text = match slot {
            Slot::Nil => return None,
            Slot::Node(node) => {
                let at = match self.part {
                    Some(part) => node.loc(part)?,
                    None if node.has_span() => node.span(),
                    None => return None,
                };
                return Some((found.source.slice(at).into(), Some(at)));
            }
            Slot::Name(text) => text.into(),
            Slot::Value(value) => match value {
                Literal::Str(text)
                | Literal::BigInt(text)
                | Literal::Rational(text)
                | Literal::Complex(text) => text.into(),
                Literal::Bytes(bytes) => String::from_utf8_lossy(bytes),
                Literal::Int(number) => number.to_string().into(),
                Literal::Float(number) => number.to_string().into(),
            },
        };
        Some((text, None))
    }
}

fn spans_of(captures: &[Capture<'_>], spans: &mut Vec<Span>) {
    for capture in captures {
        match capture {
            Capture::One(Slot::Node(node)) if node.has_span() => spans.push(node.span()),
            Capture::One(_) => {}
            Capture::Many(captures) => spans_of(captures, spans),
        }
    }
}

/// Text with `{targets}` in it.
#[derive(Clone, Debug)]
pub(super) struct Template(Vec<Piece>);

#[derive(Clone, Debug)]
enum Piece {
    Text(String),
    Target(Target),
}

impl Template {
    /// An error comes with the offset it is about.
    ///
    /// Braces around anything but a target are text, so that code may have them,
    /// and `\{` is a brace.
    pub(super) fn parse(text: &str, scope: &Scope<'_>) -> Result<Self, (usize, String)> {
        let mut pieces = Vec::new();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let offset = text.len() - rest.len();
            if let Some(after) = rest.strip_prefix("\\{") {
                plain.push('{');
                rest = after;
                continue;
            }
            let is_target = |inside: &&str| {
                let wordy = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.');
                !inside.is_empty() && inside.chars().all(wordy)
            };
            let braced = rest.strip_prefix('{').and_then(|rest| rest.split_once('}'));
            if let Some((name, after)) = braced.filter(|(inside, _)| is_target(inside)) {
                let target = Target::parse(name, scope).map_err(|err| (offset + 1, err))?;
                if matches!(
                    target,
                    Target {
                        what: What::Node,
                        part: Some(_)
                    }
                ) && !name.contains('.')
                {
                    let err = format!("for that part of the node, write `{{node.{name}}}`");
                    return Err((offset + 1, err));
                }
                pieces.push(Piece::Text(std::mem::take(&mut plain)));
                pieces.push(Piece::Target(target));
                rest = after;
                continue;
            }
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
        pieces.push(Piece::Text(plain));
        pieces.retain(|piece| !matches!(piece, Piece::Text(text) if text.is_empty()));
        Ok(Self(pieces))
    }

    pub(super) fn fill(&self, found: &Match<'_>) -> String {
        let mut out = String::new();
        for piece in &self.0 {
            match piece {
                Piece::Text(text) => out.push_str(text),
                Piece::Target(target) => {
                    out.push_str(&target.read(found).unwrap_or_default().0);
                }
            }
        }
        out
    }
}
