//! Where the first element of a literal and its closing bracket go: RuboCop's
//! `MultilineElementIndentation`, and what the two cops with it have in common.

use super::alignment::Alignment;
use super::configurable_enforced_style::EnforcedStyle;
use super::lines::line_indentation;
use super::util::{begins_its_line, same_line};
use crate::plugin::{ConfigError, CopConfig, Cx, Fixer, Kind, Node, Part, Span};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ElementStyle {
    Consistent,
    SpecialInsideParentheses,
    AlignWithBracket,
}

/// What an element is indented from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BaseKind {
    Bracket,
    AfterParenthesis,
    ParentKey,
    StartOfLine,
}

#[derive(Debug)]
pub struct ElementIndentation {
    pub alignment: Alignment,
    pub style: EnforcedStyle<ElementStyle>,
}

impl ElementIndentation {
    /// `align` is the cop's name for `AlignWithBracket`.
    ///
    /// # Errors
    /// On a style that the cop doesn't have.
    pub fn new(config: &CopConfig, align: &'static str) -> Result<Self, ConfigError> {
        let styles = [
            ("consistent", ElementStyle::Consistent),
            (
                "special_inside_parentheses",
                ElementStyle::SpecialInsideParentheses,
            ),
            (align, ElementStyle::AlignWithBracket),
        ];
        Ok(Self {
            alignment: Alignment::new(config),
            style: EnforcedStyle::new(config, &styles)?,
        })
    }

    /// `check_first`. `offset` is how much further to the right the element goes.
    pub fn check_first<'a>(
        &self,
        first: Node<'a>,
        place: Place,
        offset: i64,
        cx: &mut Cx<'a>,
        message: impl FnOnce(BaseKind) -> String,
        fix: impl FnOnce(&mut Fixer, i64, &mut Cx<'a>),
    ) {
        let column = i64::from(cx.column(first.span().start));
        let (base, kind) = self.base(Some(first), place, cx);
        let indentation = self.alignment.width + offset;
        let by = base + indentation - column;
        let fits = styles_with_base(column - indentation, place, cx);
        if by != 0 {
            cx.offense_with_fix(first, message(kind), |fixer, cx| {
                fix(fixer, by, cx);
                self.style.ambiguous_style_detected(&fits, cx);
            });
        } else if fits.len() > 1 {
            self.style.ambiguous_style_detected(&fits, cx);
        } else {
            self.style.correct_style_detected(cx);
        }
    }

    /// The closing bracket, if it starts its line.
    pub fn check_closing_bracket<'a>(
        &self,
        bracket: Span,
        first: Option<Node<'a>>,
        place: Place,
        cx: &mut Cx<'a>,
        message: impl FnOnce(BaseKind) -> String,
    ) {
        if !begins_its_line(cx, bracket) {
            return;
        }
        let (base, kind) = self.base(first, place, cx);
        let by = base - i64::from(cx.column(bracket.start));
        if by != 0 {
            cx.offense_with_fix(bracket, message(kind), |fixer, cx| {
                self.alignment.shift_span(fixer, bracket, by, cx);
            });
        }
    }

    /// `indent_base`: a column, and what is there.
    pub fn base(&self, first: Option<Node<'_>>, place: Place, cx: &Cx<'_>) -> (i64, BaseKind) {
        let column = |at: Span| i64::from(cx.column(at.start));
        if self.style.chosen() == ElementStyle::AlignWithBracket {
            return (column(place.bracket), BaseKind::Bracket);
        }
        let pair = first.and_then(|first| first.parent()?.parent());
        if let Some(pair) = pair.filter(|pair| is_followed_by_line(*pair, cx)) {
            return (column(pair.span()), BaseKind::ParentKey);
        }
        if let Some(parenthesis) = place.parenthesis
            && self.style.chosen() == ElementStyle::SpecialInsideParentheses
        {
            return (column(parenthesis) + 1, BaseKind::AfterParenthesis);
        }
        let line = cx.line(place.bracket.start);
        (line_indentation(cx, line), BaseKind::StartOfLine)
    }
}

/// The brackets that a literal is in.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub bracket: Span,
    /// The `(` on the same line of a call with the literal among its arguments.
    parenthesis: Option<Span>,
}

impl Place {
    pub fn of(literal: Node<'_>, bracket: Span, looks_for_parenthesis: bool, cx: &Cx<'_>) -> Self {
        let parenthesis = looks_for_parenthesis.then(|| call_parenthesis(literal, bracket, cx));
        Self {
            bracket,
            parenthesis: parenthesis.flatten(),
        }
    }
}

/// `each_argument_node`, seen from the literal: RuboCop goes down from each call, not
/// past a call without `&.`, and the first call to get here wins.
fn call_parenthesis(literal: Node<'_>, bracket: Span, cx: &Cx<'_>) -> Option<Span> {
    let mut outermost = None;
    let mut argument = literal;
    while let Some(parent) = argument.parent() {
        // `not(a)` is a call on `a`.
        let is_receiver = || parent.receiver().is_some_and(|on| on.is(argument));
        if parent.kind().is_call()
            && let Some(parenthesis) = parent.loc(Part::Begin)
            && same_line(cx, bracket, parenthesis)
            && !is_receiver()
        {
            outermost = Some(parenthesis);
        }
        if parent.kind() == Kind::Send {
            break;
        }
        argument = parent;
    }
    outermost
}

/// A pair that starts on one line, with another one on a line below it.
fn is_followed_by_line(pair: Node<'_>, cx: &Cx<'_>) -> bool {
    pair.kind() == Kind::Pair
        && pair
            .right_sibling()
            .is_some_and(|next| pair.last_line() < next.first_line())
        && pair
            .key()
            .zip(pair.pair_value())
            .is_some_and(|(key, value)| same_line(cx, key, value))
}

/// `detected_styles_for_column`
fn styles_with_base(base: i64, place: Place, cx: &Cx<'_>) -> Vec<ElementStyle> {
    let column = |at: Span| i64::from(cx.column(at.start));
    let mut styles = Vec::new();
    if base == line_indentation(cx, cx.line(place.bracket.start)) {
        styles.push(ElementStyle::Consistent);
        if place.parenthesis.is_none() {
            styles.push(ElementStyle::SpecialInsideParentheses);
        }
    }
    if place.parenthesis.is_some_and(|at| base == column(at) + 1) {
        styles.push(ElementStyle::SpecialInsideParentheses);
    }
    if base == column(place.bracket) {
        styles.push(ElementStyle::AlignWithBracket);
    }
    styles
}
