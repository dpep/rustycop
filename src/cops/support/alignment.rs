//! Moving code to the left or right: RuboCop's `Alignment` and
//! `AlignmentCorrector`.

use super::range_help::by_whole_lines;
use super::util::begins_its_line;
use crate::plugin::{CopConfig, Cx, Fixer, Node, Part, Span, Value};
use std::borrow::Cow;
use std::rc::Rc;
use unicode_width::UnicodeWidthChar;

/// The options for indentation, which are other cops'.
#[derive(Clone, Copy, Debug)]
pub struct Alignment {
    /// `configured_indentation_width`
    pub width: i64,
    /// The `Width` of `Layout/IndentationWidth`, which is what a tab stands for.
    pub tab_width: i64,
    pub uses_tabs: bool,
}

impl Alignment {
    pub fn new(config: &CopConfig) -> Self {
        let layout = config.for_cop("Layout/IndentationWidth");
        let tab_width = layout.get("Width").and_then(Value::as_int).unwrap_or(2);
        let own = config.get("IndentationWidth").and_then(Value::as_int);
        let style = config.for_cop("Layout/IndentationStyle");
        let style = style.get("EnforcedStyle").and_then(Value::as_str);
        Self {
            width: own.unwrap_or(tab_width),
            tab_width,
            uses_tabs: style == Some("tabs"),
        }
    }

    /// `indentation(node)`: of a line inside the node.
    pub fn indentation(self, node: Node<'_>, cx: &Cx<'_>) -> String {
        " ".repeat(cx.column(node.span().start) as usize + self.width.max(0) as usize)
    }

    /// `check_alignment`: reports the items that start a line and aren't at the
    /// column, which is the first one's if it isn't given.
    pub fn check<'a>(
        self,
        items: impl IntoIterator<Item = Node<'a>>,
        column: Option<i64>,
        message: &'static str,
        cx: &mut Cx<'a>,
    ) {
        for (item, by) in bad_alignments(items, column, cx) {
            let moves_already = moves_already(item, cx);
            cx.offense_with_fix(item, Cow::Borrowed(message), |fixer, cx| {
                if !moves_already {
                    self.shift(fixer, item, by, cx);
                }
            });
        }
    }

    /// Moves all lines of a node to the right, or for a negative number to the
    /// left, except those inside strings. Does nothing in a project that indents
    /// with tabs, as they can't align to a column.
    pub fn shift<'a>(self, fixer: &mut Fixer, node: Node<'a>, by: i64, cx: &Cx<'a>) {
        if !self.uses_tabs {
            shift_with_spaces(fixer, node.span(), by, &strings(node), cx);
        }
    }

    /// The same for code that isn't a node.
    pub fn shift_span(self, fixer: &mut Fixer, at: Span, by: i64, cx: &mut Cx<'_>) {
        if !self.uses_tabs {
            let strings = strings_of_file(cx);
            shift_with_spaces(fixer, at, by, &strings, cx);
        }
    }

    /// The same for whole lines.
    pub fn shift_lines(
        self,
        fixer: &mut Fixer,
        lines: impl IntoIterator<Item = u32>,
        by: i64,
        cx: &mut Cx<'_>,
    ) {
        if !self.uses_tabs {
            let strings = strings_of_file(cx);
            for line in lines {
                shift_with_spaces(fixer, cx.source().line_span(line), by, &strings, cx);
            }
        }
    }

    /// The same by whole levels of indentation, which works with tabs too:
    /// `tab_indentation: true`.
    pub fn shift_levels<'a>(self, fixer: &mut Fixer, node: Node<'a>, by: i64, cx: &Cx<'a>) {
        if self.uses_tabs {
            self.shift_with_tabs(fixer, node.span(), by, &strings(node), cx);
        } else {
            self.shift(fixer, node, by, cx);
        }
    }

    /// The same for code that isn't a node.
    pub fn shift_span_levels(self, fixer: &mut Fixer, at: Span, by: i64, cx: &mut Cx<'_>) {
        if self.uses_tabs {
            let strings = strings_of_file(cx);
            self.shift_with_tabs(fixer, at, by, &strings, cx);
        } else {
            self.shift_span(fixer, at, by, cx);
        }
    }

    /// Rewrites what each line starts with to whole tabs.
    fn shift_with_tabs(self, fixer: &mut Fixer, at: Span, by: i64, strings: &[Span], cx: &Cx<'_>) {
        if covers_block_comment(at, cx) || self.tab_width <= 0 {
            return;
        }
        for start in line_starts(at, cx) {
            let line = cx.source().line_span(cx.line(start));
            let text = cx.text(line);
            let leading = &text[..text.len() - text.trim_start_matches([' ', '\t']).len()];
            let leading_span = Span::new(line.start, line.start + leading.len() as u32);
            if leading.len() == text.len() || is_inside(leading_span, strings) {
                continue;
            }
            let columns = self.visual_width(leading) + by;
            let tabs = "\t".repeat((columns.max(0) / self.tab_width) as usize);
            if tabs != leading {
                fixer.replace(leading_span, tabs);
            }
        }
    }

    /// How wide indentation is, with tabs as wide as a level.
    pub fn visual_width(self, indentation: &str) -> i64 {
        let tabs = indentation.matches('\t').count() as i64;
        indentation.chars().count() as i64 + tabs * (self.tab_width - 1)
    }

    /// Puts an `end` at a column, on a line of its own.
    pub fn align_end(self, fixer: &mut Fixer, end: Span, column: u32, cx: &Cx<'_>) {
        let indent = if self.uses_tabs { "\t" } else { " " }.repeat(column as usize);
        let before = Span::new(by_whole_lines(cx, end).start, end.start);
        if cx.text(before).trim().is_empty() {
            fixer.replace(before, indent);
        } else {
            fixer.insert_after(before, format!("\n{indent}"));
        }
    }
}

#[derive(Default)]
struct Reported(Vec<Span>);

/// Whether an offense that this was asked about before covers the node. Two moves of
/// the same lines would garble them, so RuboCop leaves the inner one to its next run.
pub fn moves_already(node: Node<'_>, cx: &mut Cx<'_>) -> bool {
    let span = node.span();
    let reported: &mut Reported = cx.state();
    let is_covered = reported.0.iter().any(|other| other.contains(span));
    reported.0.push(span);
    is_covered
}

/// `each_bad_alignment`: the items that start a line at another column, and how
/// far to move each. Without a column it is the first one's.
pub fn bad_alignments<'a>(
    items: impl IntoIterator<Item = Node<'a>>,
    column: Option<i64>,
    cx: &Cx<'a>,
) -> Vec<(Node<'a>, i64)> {
    let mut items = items.into_iter().peekable();
    let Some(&first) = items.peek() else {
        return Vec::new();
    };
    let mut column = column;
    let mut last = None;
    let mut bad = Vec::new();
    for item in items {
        let start = item.span().start;
        // What begins its line is on a later one than an item that starts before it.
        if last < Some(start)
            && let Some(own) = indentation(cx, start)
        {
            // Most code is on one line, where the first one's column doesn't matter.
            let column = *column.get_or_insert_with(|| display_column(cx, first));
            if own != column {
                bad.push((item, column - own));
            }
        }
        last = Some(start);
    }
    bad
}

/// The column of code that begins its line. No lookup of the line is needed for that.
fn indentation(cx: &Cx<'_>, start: u32) -> Option<i64> {
    if !begins_its_line(cx, Span::new(start, start)) {
        return None;
    }
    let before = &cx.source().text().as_bytes()[..start as usize];
    Some(
        before
            .iter()
            .rev()
            .take_while(|&&byte| byte != b'\n')
            .count() as i64,
    )
}

/// The column in a terminal, where some characters take up two.
pub fn display_column(cx: &Cx<'_>, at: impl Into<Span>) -> i64 {
    let start = at.into().start;
    let line = cx.source().line_span(cx.line(start));
    let before = cx.text(Span::new(line.start, start));
    display_width(before)
}

/// As the unicode-display_width gem counts, which is character by character. Sequences
/// of emoji are wider with it in some terminals.
fn display_width(text: &str) -> i64 {
    if text.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
        return text.len() as i64;
    }
    text.chars().map(char_width).sum::<i64>().max(0)
}

fn char_width(c: char) -> i64 {
    match c {
        '\x08' => -1,
        '\0' | '\x05' | '\x07' | '\n'..='\x0f' => 0,
        // Where unicode-width differs: mostly vowel signs that take up space.
        '\u{6dd}' | '\u{115f}' | '\u{2028}' | '\u{2029}' | '\u{2d7f}' => 0,
        '\u{fff9}'..='\u{fffb}' => 0,
        '\u{ad}' | '\u{890}' | '\u{891}' | '\u{9be}' | '\u{9d7}' | '\u{b3e}' | '\u{b57}' => 1,
        '\u{bbe}' | '\u{bd7}' | '\u{cc0}' | '\u{cc2}' | '\u{cc7}' | '\u{cc8}' | '\u{cca}' => 1,
        '\u{ccb}' | '\u{cd5}' | '\u{cd6}' | '\u{d3e}' | '\u{d4e}' | '\u{d57}' | '\u{dcf}' => 1,
        '\u{ddf}' | '\u{1715}' | '\u{1734}' | '\u{17a4}' | '\u{17d8}' | '\u{1b35}' => 1,
        '\u{1b3b}' | '\u{1b3d}' | '\u{1b43}' | '\u{1b44}' | '\u{1baa}' | '\u{1bf2}' => 1,
        '\u{1bf3}' | '\u{a8fa}' | '\u{a953}' | '\u{a9c0}' => 1,
        '\u{2e3a}' | '\u{302e}' | '\u{302f}' => 2,
        '\u{2e3b}' => 3,
        _ => c.width().unwrap_or(1) as i64,
    }
}

fn shift_with_spaces(fixer: &mut Fixer, at: Span, by: i64, strings: &[Span], cx: &Cx<'_>) {
    if covers_block_comment(at, cx) {
        return;
    }
    let text = cx.source().text();
    let size = by.unsigned_abs() as u32;
    for start in line_starts(at, cx) {
        if by > 0 {
            let here = Span::new(start, start);
            if !text[start as usize..].starts_with('\n') && !is_inside(here, strings) {
                fixer.insert_before(here, " ".repeat(by as usize));
            }
            continue;
        }
        // The first line starts after its indentation, the others before it.
        let range = if text[start as usize..].starts_with(' ') {
            Span::new(start, start + size)
        } else {
            Span::new(start.saturating_sub(size), start)
        };
        let blank = text
            .as_bytes()
            .get(range.start as usize..range.end as usize);
        let blank = blank.is_some_and(|b| b.iter().all(|b| matches!(b, b' ' | b'\t')));
        if blank && !range.is_empty() && !is_inside(range, strings) {
            fixer.remove(range);
        }
    }
}

/// Where the code starts, and each line in it after that.
fn line_starts(at: Span, cx: &Cx<'_>) -> Vec<u32> {
    let lines = cx.text(at).split_inclusive('\n');
    let starts = lines.scan(at.start, |next, line| {
        let start = *next;
        *next += line.len() as u32;
        Some(start)
    });
    starts.collect()
}

fn is_inside(at: Span, strings: &[Span]) -> bool {
    strings.iter().any(|string| string.contains(at))
}

fn covers_block_comment(at: Span, cx: &Cx<'_>) -> bool {
    let mut comments = cx.comments_in(at).iter();
    comments.any(|comment| cx.text(*comment).starts_with("=begin") && at.contains(comment.span))
}

/// The strings of the whole file, looked for once.
fn strings_of_file(cx: &mut Cx<'_>) -> Rc<[Span]> {
    let root = cx.root();
    let found: &mut Option<Rc<[Span]>> = cx.state();
    let strings = found.get_or_insert_with(|| root.map(strings).unwrap_or_default().into());
    Rc::clone(strings)
}

/// What is between the delimiters of each string in a node.
fn strings(node: Node<'_>) -> Vec<Span> {
    use crate::plugin::Kind::{Dstr, Str, Xstr};
    let literals = node.each_node().filter(|n| n.is_any(&[Str, Dstr, Xstr]));
    literals.filter_map(contents).collect()
}

fn contents(string: Node<'_>) -> Option<Span> {
    if let (Some(body), Some(end)) = (string.loc(Part::HeredocBody), string.loc(Part::HeredocEnd)) {
        return Some(body.join(end));
    }
    super::range_help::contents(string)
}

/// Whether `Layout/ArgumentAlignment` is on, and indents by a fixed width:
/// `enforce_first_argument_with_fixed_indentation?`.
pub fn arguments_have_fixed_indentation(config: &CopConfig) -> bool {
    has_fixed_indentation(config, "Layout/ArgumentAlignment")
}

/// The same for `Layout/ArrayAlignment`.
pub fn elements_have_fixed_indentation(config: &CopConfig) -> bool {
    has_fixed_indentation(config, "Layout/ArrayAlignment")
}

/// The same for `Layout/ParameterAlignment`.
pub fn parameters_have_fixed_indentation(config: &CopConfig) -> bool {
    has_fixed_indentation(config, "Layout/ParameterAlignment")
}

fn has_fixed_indentation(config: &CopConfig, cop: &str) -> bool {
    let options = config.for_cop(cop);
    let style = options.get("EnforcedStyle").and_then(Value::as_str);
    config.is_enabled(cop) && style == Some("with_fixed_indentation")
}

/// Whether `Layout/HashAlignment` is on, and aligns separators:
/// `enforce_hash_argument_with_separator?`.
pub fn aligns_separators(config: &CopConfig) -> bool {
    let options = config.for_cop("Layout/HashAlignment");
    let is_separator = |value: &Value| value.as_str().is_some_and(|s| s.contains("separator"));
    let has_separator = |option| match options.get(option) {
        Some(Value::List(styles)) => styles.iter().any(|s| s.as_str() == Some("separator")),
        Some(style) => is_separator(style),
        None => false,
    };
    config.is_enabled("Layout/HashAlignment")
        && ["EnforcedColonStyle", "EnforcedHashRocketStyle"]
            .into_iter()
            .any(has_separator)
}
