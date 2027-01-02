use crate::cops::support::check_line_breakable::LineBreakable;
use crate::cops::support::endless_method_rewriter::{EndlessMethodRewriter, indent};
use crate::cops::support::line_length_help::code_before_directive;
use crate::cops::support::line_length_help::{LineLength as Lengths, Unbreakable};
use crate::cops::support::range_help::{offset_beyond, offset_by};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, RubyRegex, Span};
use crate::plugin::{TokenKind, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/LineLength", |config| {
        let max = config.limit_or("Max", 120)?;
        let mut lengths = Lengths::new(config)?;
        // It may run although config turns it off.
        lengths.max = Some(max);
        let brackets = "Layout/SpaceInsideArrayLiteralBrackets";
        let style_of = |cop: &str| {
            let options = config.for_cop(cop);
            let style = options.get("EnforcedStyle").and_then(Value::as_str);
            style.filter(|_| config.is_enabled(cop)).map(str::to_owned)
        };
        Ok(LineLength {
            max,
            lengths,
            heredocs: match config.get("AllowHeredoc") {
                Some(Value::Bool(true)) => Heredocs::All,
                Some(Value::List(names)) => {
                    let names = names.iter().filter_map(Value::as_str);
                    Heredocs::Named(names.map(str::to_owned).collect())
                }
                _ => Heredocs::None,
            },
            splits_strings: config.is_on("SplitStrings"),
            has_compact_brackets: style_of(brackets).as_deref() == Some("compact"),
            requires_endless: style_of("Style/EndlessMethod").as_deref() == Some("require_always"),
            rewriter: EndlessMethodRewriter::new(config),
        })
    })
}

struct LineLength {
    max: i64,
    lengths: Lengths,
    /// Those whose lines may be long.
    heredocs: Heredocs,
    splits_strings: bool,
    /// `[[1, 2]]`, where a break after the first bracket would come back.
    has_compact_brackets: bool,
    requires_endless: bool,
    rewriter: EndlessMethodRewriter,
}

enum Heredocs {
    All,
    None,
    /// By delimiter.
    Named(Vec<String>),
}

impl Cop for LineLength {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    /// The Ruby looks for a place to break at every node. Here nothing happens before a
    /// line is too long.
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let source = cx.source();
        let text = source.text().as_bytes();
        // A character has at least one byte.
        let may_be_long = source.code_lines().filter(|&(_, span)| {
            i64::from(span.len()) > self.max || text.get(span.start as usize) == Some(&b'\t')
        });
        let long: Vec<u32> = may_be_long
            .filter(|&(_, span)| self.is_long(cx.text(span)))
            .map(|(line, _)| line)
            .collect();
        if long.is_empty() {
            return;
        }
        let breaks = self.breaks(&long, cx);
        for line in long {
            self.check_line(line, &breaks, cx);
        }
    }
}

/// Where the long lines can be broken.
#[derive(Default)]
struct Breaks<'a> {
    lines: HashMap<u32, Break<'a>>,
    endless_methods: HashMap<u32, Node<'a>>,
    heredocs: Vec<Node<'a>>,
}

struct Break<'a> {
    at: u32,
    /// The quote of the string that the place is in.
    quote: Option<&'a str>,
    /// Set if it is a plain string, which can be broken again.
    string: Option<Node<'a>>,
}

impl LineLength {
    fn is_long(&self, line: &str) -> bool {
        self.lengths.of(line) > self.max
    }

    fn check_line<'a>(&self, line: u32, breaks: &Breaks<'a>, cx: &mut Cx<'a>) {
        let text = cx.line_text(line);
        if self.lengths.matches_allowed_pattern(text)
            || line == 1 && text.starts_with("#!")
            || self.is_in_allowed_heredoc(line, &breaks.heredocs, cx)
        {
            return;
        }
        let length = self.lengths.of(text);
        let limit = (self.max - self.lengths.extra_width(text)).max(0);
        if let Some(&method) = breaks.endless_methods.get(&line) {
            return self.report(line, limit, length, cx, |fixer, cx| {
                if !self.requires_endless {
                    if !has_heredoc_body_after(method, &breaks.heredocs, cx) {
                        self.rewriter.correct_to_multiline(fixer, method, cx);
                    }
                } else if let Some(block) = method.body().filter(|b| is_breakable_block(*b)) {
                    break_block(fixer, method, block, cx);
                }
            });
        }
        if let Some(comment) = cx.comment_on_line(line) {
            let code = cx.text(*comment);
            let is_bracketed = |rest: &str| rest.find(']').is_some_and(|end| end > 0);
            let is_annotation = code.starts_with("#:")
                || code.starts_with("#|")
                || code.strip_prefix("#[").is_some_and(is_bracketed);
            if self.lengths.allows_rbs_annotations && is_annotation {
                return;
            }
        }
        let fix = |fixer: &mut Fixer, cx: &mut Cx<'a>| {
            if let Some(place) = breaks.lines.get(&line) {
                self.break_line(fixer, place, cx);
            }
        };
        if self.lengths.allows_directives
            && let Some(code) = code_before_directive(cx, line)
        {
            let length = code.chars().count() as i64;
            if length > self.max {
                self.report(line, self.max, length, cx, fix);
            }
            return;
        }
        let excess = |allowed: bool, what| {
            let range = allowed.then(|| self.lengths.excessive_range(what, text));
            range.flatten()
        };
        let uri = excess(self.lengths.allows_uris, Unbreakable::Uri);
        let name = excess(
            self.lengths.allows_qualified_names,
            Unbreakable::QualifiedName,
        );
        let mut ranges = uri.into_iter().chain(name);
        let may_stay = |(start, end): (i64, i64)| start < self.max && end == length;
        let first = ranges.clone().next();
        if first.is_some() && ranges.all(may_stay) {
            return;
        }
        let from = match first {
            Some((start, end)) if start < self.max => end,
            _ => limit,
        };
        self.report(line, from, length, cx, fix);
    }

    /// Reports the line from a column on.
    fn report<'a>(
        &self,
        line: u32,
        from: i64,
        length: i64,
        cx: &mut Cx<'a>,
        fix: impl FnOnce(&mut Fixer, &mut Cx<'a>),
    ) {
        let start = cx.source().line_span(line).start;
        // The length counts more for a tab than the one character it is, so the end may
        // be on a later line, or past the last one.
        let end = offset_beyond(cx, start, length);
        let at = Span::new(offset_by(cx, start, from), end);
        let message = format!("Line is too long. [{length}/{}]", self.max);
        let needed = self.lengths.of(cx.line_text(line));
        cx.offense_with_fix(at, message, |fixer, cx| {
            cx.exclude_limit("Max", needed);
            fix(fixer, cx);
        });
    }

    fn is_in_allowed_heredoc(&self, line: u32, heredocs: &[Node<'_>], cx: &Cx<'_>) -> bool {
        let names = match &self.heredocs {
            Heredocs::None => return false,
            Heredocs::All => None,
            Heredocs::Named(names) => Some(names),
        };
        heredocs.iter().any(|heredoc| {
            let body = heredoc.loc(Part::HeredocBody);
            let Some((body, end)) = body.zip(heredoc.loc(Part::HeredocEnd)) else {
                return false;
            };
            let is_inside = (cx.line(body.start)..cx.line(body.end)).contains(&line);
            let name = cx.text(end).trim();
            is_inside && names.is_none_or(|names| names.iter().any(|known| known == name))
        })
    }
}

/// Looking for a place to break.
impl LineLength {
    fn breaks<'a>(&self, long: &[u32], cx: &Cx<'a>) -> Breaks<'a> {
        let mut breaks = Breaks::default();
        let text = cx.source().text();
        if let Some(root) = cx.root() {
            let whole = root.is_heredoc().then_some(root);
            breaks.heredocs = whole.into_iter().chain(root.heredocs()).collect();
        }
        let spans: Vec<Span> = long.iter().map(|&n| cx.source().line_span(n)).collect();
        // Without working out the line of every node.
        let has_long = |at: Span| {
            let line = spans.partition_point(|line| line.end < at.start);
            spans.get(line).is_some_and(|line| line.start <= at.end)
        };
        let is_long = |at: u32| has_long(Span::new(at, at));
        let has_semicolon = spans.iter().any(|&line| cx.text(line).contains(';'));
        let tokens = if has_semicolon { cx.tokens() } else { &[] };
        for token in tokens.iter().rev() {
            if token.kind != TokenKind::Semicolon || !is_long(token.span.start) {
                continue;
            }
            let (line, at) = (cx.line(token.span.start), token.span.end);
            let next = text[at as usize..].chars().next();
            if !matches!(next, Some('\r' | '\n' | ';'))
                && !is_after_heredoc(at, &breaks.heredocs, cx)
            {
                breaks.lines.insert(line, Break::new(at));
            }
        }
        let mut collections = LineBreakable::default();
        let Some(root) = cx.root() else {
            return breaks;
        };
        let mut nodes = root.each_node();
        while let Some(node) = nodes.next() {
            // Only the body of a heredoc is outside of the code around it.
            if breaks.heredocs.is_empty() && node.has_span() && !has_long(node.span()) {
                nodes.skip_children();
                continue;
            }
            let kind = node.kind();
            let may_break = kind.is_any_block()
                || kind.is_any_def()
                || kind.is_call()
                || matches!(kind, Kind::Str | Kind::Dstr | Kind::Array | Kind::Hash);
            if !may_break || !is_long(node.span().start) {
                continue;
            }
            let line = node.first_line();
            if kind.is_any_block() {
                let in_string = breaks.lines.get(&line).is_some_and(|b| b.quote.is_some());
                let at = block_break(node).filter(|_| node.is_single_line() && !in_string);
                if let Some(at) = at.filter(|&at| !is_after_heredoc(at, &breaks.heredocs, cx)) {
                    breaks.lines.insert(line, Break::new(at));
                }
            } else if matches!(kind, Kind::Str | Kind::Dstr) {
                if self.splits_strings
                    && !breaks.lines.contains_key(&line)
                    && let Some(place) = self.string_break(node, &breaks.heredocs, cx)
                {
                    breaks.lines.insert(line, place);
                }
            } else if kind.is_any_def() && node.is_endless() {
                breaks.endless_methods.insert(line, node);
            } else if let Some(element) = collections.extract_breakable_node(node, self.max, cx) {
                let at = element.span().start;
                let comes_back = self.has_compact_brackets
                    && node.has_square_brackets()
                    && node.first_child().is_some_and(|first| first.is(element))
                    && element.source().starts_with('[');
                if !comes_back && !is_after_heredoc(at, &breaks.heredocs, cx) {
                    let line = breaks.lines.entry(element.first_line());
                    line.or_insert(Break::new(at));
                }
            }
        }
        breaks
    }

    fn string_break<'a>(
        &self,
        node: Node<'a>,
        heredocs: &[Node<'a>],
        cx: &Cx<'a>,
    ) -> Option<Break<'a>> {
        let parent = node.parent();
        let is_in = |kinds: &[Kind]| parent.is_some_and(|parent| parent.is_any(kinds));
        if !node.is_single_line()
            || node.is_heredoc()
            || is_in(&[Kind::Pair, Kind::Kwoptarg, Kind::Array])
            || is_after_heredoc(node.span().start, heredocs, cx)
        {
            return None;
        }
        let outer = parent.filter(|parent| parent.kind() == Kind::Dstr);
        let opening = node.loc(Part::Begin);
        let quote = opening.or_else(|| outer?.loc(Part::Begin))?;
        let quote = Some(cx.text(quote)).filter(|quote| matches!(*quote, "'" | "\""));
        quote?;
        if node.kind() == Kind::Str {
            let at = Literal::new(node, cx).break_position(self.max)?;
            return Some(Break {
                at: offset_by(cx, node.span().start, at as i64),
                quote,
                string: opening.map(|_| node),
            });
        }
        if node.child(0).is_some() && node.child(1).is_none() {
            return None;
        }
        let opening = opening.map(|opening| opening.end);
        let mut parts = node.children().filter(|part| part.kind() == Kind::Begin);
        let part = parts.find(|part| {
            let span = part.span();
            let is_first = |opening| is_blank(cx.text(Span::new(opening, span.start)));
            i64::from(cx.column(span.start)) < self.max
                && i64::from(cx.column(span.end)) >= self.max
                && !opening.is_some_and(is_first)
        })?;
        Some(Break {
            at: part.span().start,
            quote,
            string: None,
        })
    }

    fn break_line<'a>(&self, fixer: &mut Fixer, place: &Break<'a>, cx: &Cx<'a>) {
        let here = |at| Span::new(at, at);
        let Some(quote) = place.quote else {
            return fixer.insert_before(here(place.at), "\n");
        };
        let code = format!("{quote} \\\n{quote}");
        fixer.insert_before(here(place.at), code.as_str());
        let Some(string) = place.string.filter(|s| s.loc(Part::End).is_some()) else {
            return;
        };
        let mut at = place.at;
        loop {
            let rest = cx.text(Span::new(at, string.span().end));
            let rest = cx.parse(format!("{quote}{rest}"));
            let Some(rest) = rest.as_ref().and_then(|rest| rest.root()) else {
                return;
            };
            if rest.kind() != Kind::Str {
                return;
            }
            let Some(next) = Literal::alone(rest).break_position(self.max) else {
                return;
            };
            at = offset_by(cx, at, next as i64 - 1);
            fixer.insert_before(here(at), code.as_str());
        }
    }
}

impl Break<'_> {
    fn new(at: u32) -> Self {
        Self {
            at,
            quote: None,
            string: None,
        }
    }
}

/// The body of a heredoc comes after the line that opens it, so nothing after the
/// opening can go to a new line.
fn is_after_heredoc(at: u32, heredocs: &[Node<'_>], cx: &Cx<'_>) -> bool {
    let line = cx.line(at);
    let is_before = |heredoc: &Node<'_>| heredoc.first_line() == line && heredoc.span().start < at;
    heredocs.iter().any(is_before)
}

/// After the parameters of a block, or after what opens it.
fn block_break(block: Node<'_>) -> Option<u32> {
    let parameters = block.args().filter(|args| args.first_child().is_some());
    if let Some(parameters) = parameters.filter(|_| !block.is_lambda()) {
        return Some(parameters.loc(Part::End)?.end);
    }
    Some(block.loc(Part::Begin)?.end)
}

fn has_heredoc_body_after(method: Node<'_>, heredocs: &[Node<'_>], cx: &Cx<'_>) -> bool {
    let Some(body) = method.body() else {
        return false;
    };
    heredocs.iter().any(|heredoc| {
        let (line, start) = (heredoc.first_line(), heredoc.span().start);
        line == cx.line(method.span().start) && start < body.span().start
            || line == method.last_line() && start < method.span().end
    })
}

fn is_breakable_block(block: Node<'_>) -> bool {
    let has_heredoc = |on: Node<'_>| on.each_node().any(Node::is_heredoc);
    block.kind().is_any_block()
        && block.has_braces()
        && block.is_single_line()
        && block.body().is_some()
        && !block.receiver().is_some_and(has_heredoc)
}

fn break_block<'a>(fixer: &mut Fixer, method: Node<'a>, block: Node<'a>, cx: &Cx<'a>) {
    let (Some(call), Some(body)) = (block.send_node(), block.body()) else {
        return;
    };
    let parameters = block.args().filter(|args| args.first_child().is_some());
    let parameters = parameters.map(|args| format!(" {}", args.source()));
    let column = cx.column(method.span().start);
    let code = format!(
        "{} do{}\n{}{}\n{}end",
        call.source(),
        parameters.unwrap_or_default(),
        indent(column + 2),
        body.source(),
        indent(column),
    );
    fixer.replace(block, code);
}

fn is_blank(text: &str) -> bool {
    text.chars().all(|c| is_space(c) || c == '\0')
}

/// A string on one line, with its quotes. All positions count its characters.
struct Literal {
    text: Vec<char>,
    column: i64,
    /// Where what it holds starts and ends.
    start: usize,
    end: usize,
    /// Nothing is between the quote and it.
    follows_quote: bool,
}

impl Literal {
    fn new(node: Node<'_>, cx: &Cx<'_>) -> Self {
        let outer = node.parent().filter(|outer| outer.kind() == Kind::Dstr);
        let quote = outer.and_then(|outer| outer.loc(Part::Begin));
        let mut literal = Self::alone(node);
        literal.column = i64::from(cx.column(node.span().start));
        literal.follows_quote |= quote.is_some_and(|quote| quote.end == node.span().start);
        literal
    }

    fn alone(node: Node<'_>) -> Self {
        let text: Vec<char> = node.source().chars().collect();
        let size = |part| node.loc(part).map(|quote: Span| quote.len() as usize);
        Self {
            column: 0,
            start: size(Part::Begin).unwrap_or(0),
            end: text.len() - size(Part::End).unwrap_or(0),
            follows_quote: size(Part::Begin).is_some(),
            text,
        }
    }

    /// Where the rest has to go to a new line: before a word, and not inside an escape
    /// sequence.
    fn break_position(&self, max: i64) -> Option<usize> {
        if self.column + (self.text.len() as i64) < max {
            return None;
        }
        let mut at = self.before_word(max)?;
        if at > self.start && self.follows_quote && self.is_blank(self.start, at) {
            at = self.at_limit(max)?;
        }
        (at > self.start && !self.is_blank(at, self.end)).then_some(at)
    }

    fn before_word(&self, max: i64) -> Option<usize> {
        let size = (max - 3 - self.column).max(0) as usize;
        let size = size.min(self.text.len());
        let space = self.space_before_word(size as i64 - 1);
        let limit = self.end as i64 - 1;
        let space = match space {
            Some(space) if space as i64 + 1 > limit => self.space_before_word(limit - 1),
            space => space,
        };
        if let Some(space) = space {
            let kept = (space + 1).min(size);
            return Some(self.escape_start(kept).unwrap_or(space + 1));
        }
        self.escape_start(size).or_else(|| self.at_limit(max))
    }

    fn space_before_word(&self, last: i64) -> Option<usize> {
        let last = usize::try_from(last).ok()?;
        (0..=last).rev().find(|&at| {
            let next = self.text.get(at + 1);
            self.text.get(at).copied().is_some_and(is_space)
                && next.is_some_and(|&next| !is_space(next))
        })
    }

    fn at_limit(&self, max: i64) -> Option<usize> {
        let size = self.text.len() as i64;
        let over = max - (self.column + size) - 3;
        let mut kept = usize::try_from(size + over).ok()?;
        if kept > 0 && self.text.get(kept).copied().is_some_and(is_space) {
            let code = (0..kept).rev().find(|&at| !is_space(self.text[at]));
            kept = code.unwrap_or(kept);
        }
        Some(self.escape_start(kept).unwrap_or(kept))
    }

    /// Where an escape sequence starts that goes on after this many characters.
    fn escape_start(&self, size: usize) -> Option<usize> {
        static TAIL: LazyLock<RubyRegex> = LazyLock::new(|| {
            RubyRegex::new(
                r"(?i)(?<!\\)(?:\\\\)*\K\\(?:(?:[MC]-|c)\\)*(?:u\{[\da-f\x20]*|u[\da-f]{0,4}|x[\da-f]{0,2}|[0-7]{0,3}|[MC]-?|c)?\z",
            )
            .expect("the pattern is fixed")
        });
        let text: String = self.text[..size].iter().collect();
        let (start, _) = TAIL.find_from(&text, 0)?;
        Some(text[..start].chars().count())
    }

    fn is_blank(&self, from: usize, to: usize) -> bool {
        let inside = self.text.get(from..to).unwrap_or_default();
        inside.iter().all(|&c| is_space(c) || c == '\0')
    }
}
