use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::lines::line_start;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideBlockBraces", |config| {
        let styles = [("space", true), ("no_space", false)];
        let parameters = config.get("SpaceBeforeBlockParameters");
        let empty = config.get("EnforcedStyleForEmptyBraces");
        Ok(SpaceInsideBlockBraces {
            style: EnforcedStyle::new(config, &styles)?,
            space_in_empty: empty.and_then(Value::as_str) == Some("space"),
            space_before_parameters: parameters.is_some_and(Value::is_truthy),
        })
    })
}

struct SpaceInsideBlockBraces {
    style: EnforcedStyle<bool>,
    space_in_empty: bool,
    space_before_parameters: bool,
}

/// A block between braces that has something in them.
#[derive(Clone, Copy)]
struct Braces<'a> {
    left: Span,
    right: Span,
    inner: &'a str,
}

impl Cop for SpaceInsideBlockBraces {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.has_braces() {
            return;
        }
        let (Some(left), Some(right)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        if node.body().is_none() && !node.is_single_line_block() {
            return;
        }
        let between = Span::new(left.end, right.start);
        let inner = cx.text(between);
        if between.is_empty() {
            if self.space_in_empty {
                let message = "Space missing inside empty braces.";
                self.report(left.to(right), message, false, cx);
            }
        } else if !inner.chars().all(is_space) {
            let braces = Braces { left, right, inner };
            self.check_left(node, braces, cx);
            self.check_right(node, braces, cx);
        } else if !self.space_in_empty {
            self.report(between, "Space inside empty braces detected.", false, cx);
        }
    }
}

impl SpaceInsideBlockBraces {
    fn check_left<'a>(&self, node: Node<'a>, braces: Braces<'a>, cx: &mut Cx<'a>) {
        let pipe = (node.kind() == Kind::Block)
            .then(|| node.args()?.loc(Part::Begin))
            .flatten()
            .filter(|begin| cx.text(*begin) == "|");
        let left = braces.left;
        let has_space = braces.inner.starts_with(is_space);
        match pipe {
            Some(_) if has_space == self.space_before_parameters => {
                self.style.correct_style_detected(cx);
            }
            Some(pipe) if has_space => {
                let space = Span::new(left.end, pipe.start);
                self.report(space, "Space between { and | detected.", true, cx);
            }
            Some(pipe) if left.end == pipe.start => {
                self.report(left.to(pipe), "Space between { and | missing.", true, cx);
            }
            Some(_) => self.style.correct_style_detected(cx),
            None if !has_space => {
                let first = braces.inner.chars().next().map_or(0, char::len_utf8);
                let at = Span::new(left.end, left.end + first as u32);
                self.expect_space(at, "Space missing inside {.", cx);
            }
            None => {
                let side = Space {
                    side: Side::Right,
                    ..Space::default()
                };
                let space = with_surrounding_space(cx, left, side);
                let next = &cx.source().text()[space.end as usize..];
                let breaks = cx.text(space).contains('\n');
                if !breaks && !next.starts_with('#') {
                    let space = Span::new(left.end, space.end);
                    self.expect_no_space(space, "Space inside { detected.", cx);
                }
            }
        }
    }

    fn check_right<'a>(&self, node: Node<'a>, braces: Braces<'a>, cx: &mut Cx<'a>) {
        let Braces { left, right, inner } = braces;
        let is_single_line = !inner.contains('\n');
        if is_single_line && !inner.ends_with(is_space) {
            self.expect_space(right, "Space missing inside }.", cx);
            return;
        }
        if is_single_line && self.style.chosen() {
            self.style.correct_style_detected(cx);
            return;
        }
        let column = i64::from(cx.column(node.span().start));
        let last_line = inner.split('\n').rfind(|line| !line.is_empty());
        let spaces = last_line.unwrap_or("").matches(' ').count() as i64;
        let is_aligned = || {
            let right_column = i64::from(cx.column(right.start));
            let start = line_start(cx, left.start);
            let line = &cx.source().text()[start as usize..];
            let indentation = line.chars().take_while(|&c| is_space(c)).count() as i64;
            column == right_column
                || column == spaces
                || begins_its_line(cx, right) && right_column == indentation
        };
        if !is_single_line && is_aligned() {
            return;
        }
        let side = Space {
            side: Side::Left,
            ..Space::default()
        };
        let spaced = with_surrounding_space(cx, right, side);
        let (mut start, mut end) = (i64::from(spaced.start), i64::from(spaced.end) - 1);
        if cx.text(spaced).contains('\n') {
            start = end - (i64::from(cx.column(right.start)) - column);
        }
        let own_line = inner.rsplit('\n').next().unwrap_or(inner);
        if own_line.trim_start_matches(is_space) == "]" {
            end -= 1;
            start = end - (spaces - column);
        }
        if start < end {
            let space = Span::new(start.max(0) as u32, end as u32);
            self.expect_no_space(space, "Space inside } detected.", cx);
        } else if self.style.chosen() {
            self.style.correct_style_detected(cx);
        }
    }

    fn expect_space(&self, at: Span, message: &'static str, cx: &mut Cx<'_>) {
        if self.style.chosen() {
            self.report(at, message, true, cx);
        } else {
            self.style.correct_style_detected(cx);
        }
    }

    fn expect_no_space(&self, space: Span, message: &'static str, cx: &mut Cx<'_>) {
        if self.style.chosen() {
            self.style.correct_style_detected(cx);
        } else {
            self.report(space, message, true, cx);
        }
    }

    /// `tells_style` unless it is about empty braces, which have a style of their own.
    fn report(&self, at: Span, message: &'static str, tells_style: bool, cx: &mut Cx<'_>) {
        if at.is_empty() {
            return;
        }
        cx.offense_with_fix(at, message, |fixer, cx| {
            let code = cx.text(at);
            if code.contains(is_space) {
                fixer.remove(at);
            } else if code == "{}" {
                fixer.replace(at, "{ }");
            } else if code == "{|" {
                fixer.replace(at, "{ |");
            } else {
                fixer.insert_before(at, " ");
            }
            if tells_style {
                self.style.opposite_style_detected(cx);
            }
        });
    }
}
