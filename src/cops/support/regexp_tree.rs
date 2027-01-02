//! What a regexp is made of, as the regexp_parser gem that RuboCop uses splits it up.
//!
//! Adapted from regexp_parser (MIT, Copyright (c) 2010-2026, Ammar Ali), and from RuboCop's
//! `ext/regexp_node.rb` and `ext/regexp_parser.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::contents;
use crate::plugin::{Cx, Kind, Node, Span};

/// A regexp literal's parts.
pub(crate) struct Regexp {
    /// Spaces stand for the interpolations.
    code: String,
    origin: u32,
    /// `None` if regexp_parser can't read it.
    pub(crate) tree: Option<Expr>,
}

impl Regexp {
    /// `parsed_tree` of a regexp node. A syntax that isn't known here goes to RuboCop.
    pub(crate) fn of(node: Node<'_>, cx: &mut Cx<'_>) -> Option<Regexp> {
        let inside = contents(node)?;
        let mut code = String::new();
        for part in node.children().filter(|part| part.kind() != Kind::Regopt) {
            match part.kind() {
                Kind::Str => code.push_str(part.source()),
                Kind::Begin => code.extend(std::iter::repeat_n(' ', part.source().len())),
                _ => {
                    cx.hand_over("a regexp with `#@variable`");
                    return None;
                }
            }
        }
        if code.len() != inside.len() as usize {
            cx.hand_over("a regexp in pieces");
            return None;
        }
        Self::new(code, inside.start, node.has_regexp_option('x'), cx)
    }

    /// What a string passed to `Regexp.new` contains.
    pub(crate) fn of_string(code: &str, origin: u32, cx: &mut Cx<'_>) -> Option<Regexp> {
        Self::new(code.to_owned(), origin, false, cx)
    }

    fn new(code: String, origin: u32, is_extended: bool, cx: &mut Cx<'_>) -> Option<Regexp> {
        match parse(&code, is_extended) {
            Ok(tree) => Some(Regexp { code, origin, tree }),
            Err(Unknown(what)) => {
                cx.hand_over(format!("a regexp with {what}"));
                None
            }
        }
    }

    pub(crate) fn text(&self, expr: &Expr) -> &str {
        &self.code[expr.start..expr.end]
    }

    /// Everything in the regexp, in the order of the code.
    pub(crate) fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.tree.iter().flat_map(Expr::inside)
    }

    /// Of its named groups.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.exprs().filter_map(|expr| {
            let text = self.text(expr);
            let name = text.strip_prefix("(?<").or(text.strip_prefix("(?'"))?;
            let name = &name[..name.find(['>', '\''])?];
            (!name.starts_with(['=', '!'])).then_some(name)
        })
    }

    pub(crate) fn span(&self, start: usize, end: usize) -> Span {
        Span::new(self.origin + start as u32, self.origin + end as u32)
    }

    /// Everything before its quantifier, with any space there.
    pub(crate) fn body(&self, expr: &Expr) -> Span {
        let end = expr.quantifier.as_ref().map_or(expr.end, |it| it.start);
        self.span(expr.start, end)
    }
}

/// A syntax whose reading by regexp_parser isn't known here.
#[derive(Debug, PartialEq)]
pub(crate) struct Unknown(pub(crate) &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Root,
    Literal,
    /// An escape sequence, or a needless backslash.
    Escape,
    /// `\d`, `\p{L}` or `.`
    Class,
    Posix,
    /// An anchor, a backreference or `\K`.
    Other,
    FreeSpace,
    Comment,
    Capture,
    Named,
    /// `(?:`, also the one that stands for the inner of two quantifiers.
    Passive,
    /// A lookaround, `(?>` or `(?i:`.
    Group,
    /// `(?i)`
    Options,
    Alternation,
    /// One side of a `|` or `&&`.
    Sequence,
    Set,
    Range,
    Intersection,
}

#[derive(Clone, Debug)]
pub(crate) struct Quantifier {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) is_greedy: bool,
    pub(crate) min: u64,
    pub(crate) max: Option<u64>,
}

/// Offsets are bytes into the regexp's code.
#[derive(Clone, Debug)]
pub(crate) struct Expr {
    pub(crate) part: Part,
    pub(crate) start: usize,
    /// Before the quantifier.
    pub(crate) end: usize,
    pub(crate) is_negative: bool,
    pub(crate) quantifier: Option<Quantifier>,
    pub(crate) children: Vec<Expr>,
}

impl Expr {
    fn new(part: Part, start: usize, end: usize) -> Self {
        Expr {
            part,
            start,
            end,
            is_negative: false,
            quantifier: None,
            children: Vec::new(),
        }
    }

    /// The end, with the quantifier.
    pub(crate) fn full_end(&self) -> usize {
        self.quantifier.as_ref().map_or(self.end, |q| q.end)
    }

    /// Can't have parts.
    pub(crate) fn is_terminal(&self) -> bool {
        matches!(
            self.part,
            Part::Literal
                | Part::Escape
                | Part::Class
                | Part::Posix
                | Part::Other
                | Part::FreeSpace
        )
    }

    /// Everything inside, in the order of the code.
    pub(crate) fn inside(&self) -> impl Iterator<Item = &Expr> {
        let mut left: Vec<&Expr> = self.children.iter().rev().collect();
        std::iter::from_fn(move || {
            let next = left.pop()?;
            left.extend(next.children.iter().rev());
            Some(next)
        })
    }

    /// The list that the last thing a quantifier can be for is in, and its place there.
    fn quantifiable(&mut self) -> Option<(&mut Vec<Expr>, usize)> {
        let decorates = |expr: &Expr| matches!(expr.part, Part::FreeSpace | Part::Comment);
        let last = self.children.iter().rposition(|expr| !decorates(expr))?;
        match self.children[last].part {
            Part::Sequence => self.children[last].quantifiable(),
            _ => Some((&mut self.children, last)),
        }
    }
}

/// What is inside `code`; `None` if regexp_parser can't read it.
pub(crate) fn parse(code: &str, is_extended: bool) -> Result<Option<Expr>, Unknown> {
    let parser = Parser {
        code,
        at: 0,
        is_extended,
        spacing: Vec::new(),
        captures: 0,
        open: vec![Expr::new(Part::Root, 0, code.len())],
    };
    match parser.parse() {
        Ok(tree) => Ok(Some(tree)),
        Err(Stop::Invalid) => Ok(None),
        Err(Stop::Unknown(unknown)) => Err(unknown),
    }
}

enum Stop {
    Invalid,
    Unknown(Unknown),
}

impl From<Unknown> for Stop {
    fn from(unknown: Unknown) -> Self {
        Stop::Unknown(unknown)
    }
}

fn unknown<T>(what: &'static str) -> Result<T, Stop> {
    Err(Stop::Unknown(Unknown(what)))
}

const POSIX: [&str; 14] = [
    "alnum", "alpha", "ascii", "blank", "cntrl", "digit", "graph", "lower", "print", "punct",
    "space", "upper", "word", "xdigit",
];

/// The properties that are in use, without `_`. Others are valid too.
const PROPERTIES: [&str; 81] = [
    "alnum",
    "alpha",
    "ascii",
    "blank",
    "cntrl",
    "digit",
    "graph",
    "lower",
    "print",
    "punct",
    "space",
    "upper",
    "word",
    "xdigit",
    "any",
    "assigned",
    "l",
    "ll",
    "lm",
    "lo",
    "lt",
    "lu",
    "m",
    "mn",
    "mc",
    "me",
    "n",
    "nd",
    "nl",
    "no",
    "p",
    "pc",
    "pd",
    "ps",
    "pe",
    "pi",
    "pf",
    "po",
    "s",
    "sm",
    "sc",
    "sk",
    "so",
    "z",
    "zs",
    "zl",
    "zp",
    "c",
    "cc",
    "cf",
    "cn",
    "co",
    "cs",
    "letter",
    "uppercaseletter",
    "lowercaseletter",
    "titlecaseletter",
    "modifierletter",
    "otherletter",
    "mark",
    "nonspacingmark",
    "number",
    "decimalnumber",
    "punctuation",
    "symbol",
    "separator",
    "emoji",
    "extendedpictographic",
    "latin",
    "greek",
    "cyrillic",
    "han",
    "hiragana",
    "katakana",
    "hangul",
    "arabic",
    "hebrew",
    "thai",
    "devanagari",
    "invariationselectors",
    "invariationselectorssupplement",
];

struct Parser<'s> {
    code: &'s str,
    at: usize,
    is_extended: bool,
    /// What `is_extended` was outside of each open group.
    spacing: Vec<bool>,
    captures: u64,
    /// The root and every open group, alternation, sequence, set and range.
    open: Vec<Expr>,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.code[self.at..]
    }

    fn parse(mut self) -> Result<Expr, Stop> {
        while let Some(c) = self.rest().chars().next() {
            let (start, end) = (self.at, self.at + c.len_utf8());
            match c {
                '[' => {
                    self.at = end;
                    self.set(start)?;
                }
                '(' => self.group()?,
                ')' => self.close_group()?,
                '|' => self.separate(Part::Alternation, end),
                '\\' => self.escape(false)?,
                '.' => self.leaf(Part::Class, end),
                '^' | '$' => self.leaf(Part::Other, end),
                '?' | '*' | '+' => self.quantifier(end)?,
                '{' => match interval(self.rest()) {
                    Some(length) => self.quantifier(start + length)?,
                    None => self.literal(end),
                },
                ' ' | '\t' | '\r' | '\n' | '\x0b' | '\x0c' if self.is_extended => {
                    let spaces = self
                        .rest()
                        .trim_start_matches([' ', '\t', '\r', '\n', '\x0b', '\x0c']);
                    self.leaf(Part::FreeSpace, self.code.len() - spaces.len());
                }
                '#' if self.is_extended => {
                    let line = self
                        .rest()
                        .find('\n')
                        .map_or(self.code.len(), |n| start + n + 1);
                    self.leaf(Part::FreeSpace, line);
                }
                _ => self.literal(end),
            }
        }
        self.end_separated();
        match self.open.pop() {
            Some(root) if self.open.is_empty() => Ok(root),
            _ => Err(Stop::Invalid),
        }
    }

    fn add(&mut self, expr: Expr) {
        if let Some(parent) = self.open.last_mut() {
            parent.children.push(expr);
        }
    }

    fn leaf(&mut self, part: Part, end: usize) {
        self.add(Expr::new(part, self.at, end));
        self.at = end;
    }

    /// Characters are one literal until something else comes.
    fn literal(&mut self, end: usize) {
        let last = self
            .open
            .last_mut()
            .and_then(|open| open.children.last_mut());
        match last {
            Some(last)
                if last.part == Part::Literal
                    && last.end == self.at
                    && last.quantifier.is_none() =>
            {
                last.end = end;
                self.at = end;
            }
            _ => self.leaf(Part::Literal, end),
        }
    }

    fn close(&mut self, end: usize) {
        if let Some(mut closed) = self.open.pop() {
            closed.end = end;
            self.add(closed);
        }
    }

    /// The `|` or `&&` that ends here.
    fn separate(&mut self, part: Part, end: usize) {
        if self
            .open
            .last()
            .is_some_and(|open| open.part == Part::Sequence)
        {
            self.close(self.at);
        } else if let Some(around) = self.open.last_mut() {
            let children = std::mem::take(&mut around.children);
            let start = children.first().map_or(self.at, |first| first.start);
            let mut first = Expr::new(Part::Sequence, start, self.at);
            first.children = children;
            let mut separated = Expr::new(part, start, self.at);
            separated.children.push(first);
            self.open.push(separated);
        }
        self.open.push(Expr::new(Part::Sequence, end, end));
        self.at = end;
    }

    fn end_separated(&mut self) {
        if self
            .open
            .last()
            .is_some_and(|open| open.part == Part::Sequence)
        {
            self.close(self.at);
            self.close(self.at);
        }
    }

    fn quantifier(&mut self, end: usize) -> Result<(), Stop> {
        let (start, text) = (self.at, &self.code[self.at..end]);
        let is_interval = text.starts_with('{');
        let mode = self.code[end..].chars().next().unwrap_or_default();
        // `{1}?` is two quantifiers, and so is `{1,2}+`.
        let has_mode = match mode {
            '?' => !is_interval || text.contains(','),
            '+' => !is_interval,
            _ => false,
        };
        let end = end + usize::from(has_mode);
        let (min, max) = match text {
            "?" => (0, Some(1)),
            "*" => (0, None),
            "+" => (1, None),
            _ => {
                let inside = text.trim_matches(['{', '}']);
                let (min, max) = inside.split_once(',').unwrap_or((inside, inside));
                let number = |digits: &str| digits.parse::<u64>().unwrap_or(u64::MAX);
                let min = if min.is_empty() { 0 } else { number(min) };
                (min, (!max.is_empty()).then(|| number(max)))
            }
        };
        let quantifier = Quantifier {
            start,
            end,
            is_greedy: !has_mode,
            min,
            max,
        };
        let Some((exprs, last)) = self.open.last_mut().and_then(Expr::quantifiable) else {
            return Err(Stop::Invalid);
        };
        let is_next = last + 1 == exprs.len();
        let target = &mut exprs[last];
        if target.part == Part::Options {
            return Err(Stop::Invalid);
        }
        if target.part == Part::Literal && is_next {
            let text = &self.code[target.start..target.end];
            let length = text.chars().next_back().map_or(0, char::len_utf8);
            if length < text.len() {
                target.end -= length;
                let mut single = Expr::new(Part::Literal, target.end, target.end + length);
                single.quantifier = Some(quantifier);
                exprs.push(single);
                self.at = end;
                return Ok(());
            }
        }
        if let Some(inner) = &target.quantifier {
            let mut around = Expr::new(Part::Passive, target.start, inner.end);
            around.children.push(target.clone());
            *target = around;
        }
        target.quantifier = Some(quantifier);
        self.at = end;
        Ok(())
    }

    fn group(&mut self) -> Result<(), Stop> {
        let start = self.at;
        let rest = self.rest();
        let Some(special) = rest.strip_prefix("(?") else {
            self.captures += 1;
            self.open_group(Part::Capture, 1);
            return Ok(());
        };
        let plain = [
            (":", Part::Passive),
            (">", Part::Group),
            ("=", Part::Group),
            ("!", Part::Group),
            ("<=", Part::Group),
            ("<!", Part::Group),
        ];
        if let Some((text, part)) = plain.iter().find(|(text, _)| special.starts_with(text)) {
            self.open_group(*part, 2 + text.len());
        } else if special.starts_with('#') {
            let Some(length) = special.find(')') else {
                return Err(Stop::Invalid);
            };
            if special[..length].contains('\\') {
                return unknown("a backslash in a comment");
            }
            self.leaf(Part::Comment, start + 2 + length + 1);
        } else if let Some(name) = special.strip_prefix(['<', '\'']) {
            let close = if special.starts_with('<') { '>' } else { '\'' };
            let Some(length) = name.find(close).filter(|length| is_name(&name[..*length])) else {
                return unknown("a group's name");
            };
            self.open_group(Part::Named, 3 + length + 1);
        } else {
            let options = special.trim_start_matches(['m', 'i', 'x', 'd', 'a', 'u']);
            let options = match options.strip_prefix('-') {
                Some(off) => off.trim_start_matches(['m', 'i', 'x']),
                None => options,
            };
            let length = special.len() - options.len();
            if length == 0 || !options.starts_with([':', ')']) {
                return unknown("a group");
            }
            let (on, off) = special[..length]
                .split_once('-')
                .unwrap_or((&special[..length], ""));
            let is_extended = (self.is_extended || on.contains('x')) && !off.contains('x');
            if options.starts_with(')') {
                self.leaf(Part::Options, start + 2 + length + 1);
            } else {
                self.open_group(Part::Group, 2 + length + 1);
            }
            self.is_extended = is_extended;
        }
        Ok(())
    }

    fn open_group(&mut self, part: Part, length: usize) {
        self.open.push(Expr::new(part, self.at, self.at));
        self.spacing.push(self.is_extended);
        self.at += length;
    }

    fn close_group(&mut self) -> Result<(), Stop> {
        self.end_separated();
        let Some(is_extended) = self.spacing.pop() else {
            return Err(Stop::Invalid);
        };
        self.is_extended = is_extended;
        self.at += 1;
        self.close(self.at);
        Ok(())
    }

    /// From after the `[` to after its `]`.
    fn set(&mut self, start: usize) -> Result<(), Stop> {
        self.open.push(Expr::new(Part::Set, start, start));
        if self.rest().starts_with('^') {
            self.at += 1;
            if let Some(set) = self.open.last_mut() {
                set.is_negative = true;
            }
        }
        let (mut can_range, mut range_end) = (false, None);
        loop {
            let rest = self.rest();
            let Some(c) = rest.chars().next() else {
                return Err(Stop::Invalid);
            };
            let (at, end) = (self.at, self.at + c.len_utf8());
            let mut is_plain = true;
            match c {
                ']' => {
                    self.end_separated();
                    self.at = end;
                    self.close(end);
                    return Ok(());
                }
                '-' if can_range
                    && range_end != Some(at)
                    && !rest[1..].starts_with(']')
                    && !rest[1..].starts_with("&&") =>
                {
                    let first = self.open.last_mut().and_then(|open| open.children.pop());
                    let Some(first) = first else {
                        return Err(Stop::Invalid);
                    };
                    let mut range = Expr::new(Part::Range, first.start, end);
                    range.children.push(first);
                    self.open.push(range);
                    self.at = end;
                    can_range = false;
                    continue;
                }
                '&' if rest.starts_with("&&") => {
                    self.separate(Part::Intersection, end + 1);
                    is_plain = false;
                }
                '[' if rest.starts_with("[:") => {
                    let name = rest[2..].split(":]").next().unwrap_or_default();
                    if !POSIX.contains(&name.strip_prefix('^').unwrap_or(name)) {
                        return unknown("a class in a set");
                    }
                    self.leaf(Part::Posix, at + name.len() + 4);
                }
                '[' => {
                    self.at = end;
                    self.set(at)?;
                    is_plain = false;
                }
                '\\' => self.escape(true)?,
                _ => self.leaf(Part::Literal, end),
            }
            can_range = is_plain;
            if self
                .open
                .last()
                .is_some_and(|open| open.part == Part::Range)
            {
                range_end = Some(self.at);
                self.close(self.at);
            }
        }
    }

    fn escape(&mut self, in_set: bool) -> Result<(), Stop> {
        let rest = &self.rest()[1..];
        let Some(c) = rest.chars().next() else {
            return Err(Stop::Invalid);
        };
        let count = |is: fn(&char) -> bool, most: usize| {
            1 + rest[1..].chars().take(most).take_while(is).count()
        };
        let is_octal = |c: &char| matches!(c, '0'..='7');
        let (part, length) = match c {
            'd' | 'D' | 'h' | 'H' | 's' | 'S' | 'w' | 'W' => (Part::Class, 1),
            'R' | 'X' if !in_set => (Part::Class, 1),
            'A' | 'b' | 'B' | 'z' | 'Z' | 'G' | 'K' if !in_set => (Part::Other, 1),
            '0'..='7' if in_set => (Part::Escape, count(is_octal, 2)),
            '0' => (Part::Escape, count(is_octal, 2)),
            '1'..='9' if !in_set => {
                let length = count(char::is_ascii_digit, usize::MAX);
                let number = rest[..length].parse::<u64>().unwrap_or(u64::MAX);
                let is_reference = length == 1 || number <= self.captures;
                if !is_reference && (length > 3 || rest[..length].contains(['8', '9'])) {
                    return unknown("a number after a backslash");
                }
                let part = if is_reference {
                    Part::Other
                } else {
                    Part::Escape
                };
                (part, length)
            }
            'k' | 'g' if in_set || !rest[1..].starts_with(['<', '\'']) => (Part::Escape, 1),
            'k' | 'g' => {
                let name = rest[1..]
                    .strip_prefix('<')
                    .and_then(|name| name.split_once('>'));
                let is_known = |name: &str| {
                    let is_number = name.bytes().all(|byte| byte.is_ascii_digit());
                    is_number && name.starts_with(|c| matches!(c, '1'..='9'))
                        || is_name(name) && !name.contains('-')
                };
                let Some((name, _)) = name.filter(|(name, _)| is_known(name)) else {
                    return unknown("a reference");
                };
                (Part::Other, name.len() + 3)
            }
            'p' | 'P' => {
                let name = rest[1..]
                    .strip_prefix('{')
                    .and_then(|name| name.split_once('}'));
                let Some((name, _)) = name else {
                    return unknown("a property");
                };
                let mut plain = name.strip_prefix('^').unwrap_or(name).to_ascii_lowercase();
                plain.retain(|c| !matches!(c, ' ' | '_' | '-'));
                if !PROPERTIES.contains(&plain.as_str()) {
                    return unknown("a property");
                }
                (Part::Class, name.len() + 3)
            }
            'x' => {
                let digits = count(char::is_ascii_hexdigit, 2);
                if digits == 1 {
                    return unknown("an empty byte");
                }
                (Part::Escape, digits)
            }
            'u' if rest[1..].starts_with('{') => {
                let inside = rest[2..].split_once('}').map_or("", |(inside, _)| inside);
                let is_number = |digits: &str| {
                    (1..=6).contains(&digits.len())
                        && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
                };
                let is_list = inside.contains(' ');
                let after = &rest[(inside.len() + 3).min(rest.len())..];
                if !inside.split(' ').all(is_number)
                    || is_list && !in_set && after.starts_with(['?', '*', '+', '{', ' ', '\n', '#'])
                {
                    return unknown("a list of characters");
                }
                (Part::Escape, inside.len() + 3)
            }
            'u' => {
                let length = count(char::is_ascii_hexdigit, 4);
                if length != 5 {
                    return unknown("a character's number");
                }
                (Part::Escape, length)
            }
            'c' | 'C' | 'M' | 'K' | 'R' | 'X' => return unknown("an escape"),
            '8' | '9' => return unknown("a number in a set"),
            c => (Part::Escape, c.len_utf8()),
        };
        self.leaf(part, self.at + 1 + length);
        Ok(())
    }
}

fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The length of `{1}`, `{1,}`, `{,2}` or `{1,2}`.
fn interval(code: &str) -> Option<usize> {
    let (inside, _) = code.strip_prefix('{')?.split_once('}')?;
    let (min, max) = inside.split_once(',').unwrap_or((inside, ""));
    let is_number = |digits: &str| digits.bytes().all(|byte| byte.is_ascii_digit());
    (is_number(min) && is_number(max) && !(min.is_empty() && max.is_empty()))
        .then_some(inside.len() + 2)
}
