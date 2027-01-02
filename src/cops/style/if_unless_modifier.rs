use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::{
    Side, Space, by_whole_lines, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::statement_modifier::{
    StatementModifier, is_eligible_body, is_eligible_condition, needs_parentheses,
};
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

const NAME: &str = "Style/IfUnlessModifier";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        let modifier = StatementModifier::new(NAME, config)?;
        Ok(IfUnlessModifier { modifier })
    })
}

struct IfUnlessModifier {
    modifier: StatementModifier,
}

impl Cop for IfUnlessModifier {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(keyword), Some(condition)) = (node.loc(Part::Keyword), node.condition()) else {
            return;
        };
        if node.is_elsif() || node.has_else() || node.is_ternary() {
            return;
        }
        let fits = if node.is_modifier_form() {
            if !self.is_too_long(node, cx)
                || is_before_other_statement(node)
                || shares_line_in_operator(node, cx)
            {
                return;
            }
            false
        } else {
            if !self.fits_as_modifier(node, condition, cx) {
                return;
            }
            true
        };
        if node
            .body()
            .is_some_and(|body| body.kind().is_any_def() && body.is_endless())
            || node
                .ancestors()
                .any(|ancestor| ancestor.kind() == Kind::Dstr)
            || condition.each_node().any(|part| {
                // RuboCop doesn't look for another `defined?` in one.
                let is_inner = condition.kind() == Kind::Defined && !part.is(condition);
                !(is_inner && part.kind() == Kind::Defined) && needs_condition_first(node, part)
            })
        {
            return;
        }
        let keyword_text = cx.text(keyword);
        let message = match (fits, needs_parentheses(node)) {
            (true, true) => format!(
                "Favor modifier `{keyword_text}` usage when having a single-line body. Wrap the \
                 expression in parentheses to keep the current behavior, as it is part of a \
                 larger expression."
            ),
            (true, false) => format!(
                "Favor modifier `{keyword_text}` usage when having a single-line body. Another \
                 good alternative is the usage of control flow `&&`/`||`."
            ),
            (false, _) => {
                format!("Modifier form of `{keyword_text}` makes the line too long.")
            }
        };
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            if is_part_of_ignored_node(cx, node) || has_other_modifier_on_line(node, cx) {
                return;
            }
            let code = if fits {
                self.modifier.modifier_form(cx, node)
            } else {
                self.normal_form(node, condition, fixer, cx)
            };
            fixer.replace(node, code);
            ignore_node(cx, node);
        });
    }
}

impl IfUnlessModifier {
    /// `single_line_as_modifier?`, for an `if` without an `else`.
    fn fits_as_modifier(&self, node: Node<'_>, condition: Node<'_>, cx: &Cx<'_>) -> bool {
        node.body().is_some_and(|body| {
            body.kind() != Kind::Begin
                && self.modifier.is_eligible(cx, node)
                && !node.is_chained()
                && !body
                    .each_node()
                    .any(|node| node.kind() == Kind::If && !node.is_elsif())
                && !shares_line_in_collection(node, cx)
                && is_eligible_body(cx, body)
        }) && is_eligible_condition(condition)
            && condition.kind() != Kind::MatchWithLvasgn
            && self.modifier.fits_on_line(cx, node)
    }

    /// `too_long_single_line?`
    fn is_too_long(&self, node: Node<'_>, cx: &Cx<'_>) -> bool {
        let line = node.first_line();
        !self.modifier.line_length.is_acceptable(cx, line) && node.is_single_line()
    }

    /// The code for a modifier that is too long. A comment or a heredoc on the line moves
    /// along.
    fn normal_form(
        &self,
        node: Node<'_>,
        condition: Node<'_>,
        fixer: &mut Fixer,
        cx: &Cx<'_>,
    ) -> String {
        let keyword = node.keyword().unwrap_or_default();
        let body = node.body().map_or("", Node::source);
        let condition_code = condition.source();
        let indentation = " ".repeat(cx.column(node.span().start) as usize);
        if let Some(comment) = cx.comment_on_line(node.first_line())
            && self.is_too_long_only_with(comment.span, cx)
        {
            let side = Space {
                side: Side::Left,
                ..Space::default()
            };
            fixer.remove(with_surrounding_space(cx, comment.span, side));
            let comment = cx.text(comment.span);
            return format!("{comment}\n{indentation}{body} {keyword} {condition_code}");
        }
        for heredoc in heredocs(node, cx) {
            fixer.remove(by_whole_lines_with_newline(cx, heredoc));
        }
        let texts = |node: Option<Node<'_>>| -> String {
            let heredocs = node.map(|node| heredocs(node, cx)).unwrap_or_default();
            let texts = heredocs.into_iter().map(|heredoc| cx.text(heredoc));
            texts.flat_map(|text| ["\n", text]).collect()
        };
        format!(
            "{keyword} {condition_code}{}\n{indentation}  {body}{}\n{indentation}end",
            texts(Some(condition)),
            texts(node.body()),
        )
    }

    /// `too_long_due_to_comment_after_modifier?`
    fn is_too_long_only_with(&self, comment: Span, cx: &Cx<'_>) -> bool {
        let length = cx.line_text(cx.line(comment.start)).chars().count() as i64;
        let without = length - i64::from(cx.source().chars(comment));
        let max = self.modifier.line_length.max;
        max.is_some_and(|max| (without..=length).contains(&max))
    }
}

/// A `defined?(a)` of what the body would define, or a pattern, whose variables the
/// body uses.
fn needs_condition_first(node: Node<'_>, part: Node<'_>) -> bool {
    match part.kind() {
        Kind::MatchPattern | Kind::MatchPatternP => true,
        Kind::Defined => part
            .first_child()
            .is_some_and(|argument| match argument.kind() {
                Kind::Send => true,
                Kind::Lvar => !node
                    .left_siblings()
                    .any(|other| other.kind() == Kind::Lvasgn && other.name() == argument.name()),
                _ => false,
            }),
        _ => false,
    }
}

/// `another_statement_on_same_line?`
fn is_before_other_statement(node: Node<'_>) -> bool {
    let mut statement = node;
    for parent in node.ancestors() {
        if parent.kind() == Kind::Begin {
            let next = statement.right_sibling();
            return next.is_some_and(|next| next.first_line() == node.last_line());
        }
        statement = parent;
    }
    false
}

/// `find_containing_collection`
fn collection(node: Node<'_>) -> Option<Node<'_>> {
    use Kind::*;
    let parent = match node.parent()? {
        parent if parent.kind() == Begin => parent.parent()?,
        parent => parent,
    };
    match parent.kind() {
        Array | Send | Csend | And | Or => Some(parent),
        Pair => parent.parent(),
        _ => None,
    }
}

/// `multiline_inside_collection?`
fn shares_line_in_collection(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(collection) = collection(node) else {
        return false;
    };
    collection.children().any(|child| {
        let child = match child.kind() {
            Kind::Pair => child.pair_value(),
            _ => Some(child),
        };
        let inner = child.and_then(|child| match child.kind() {
            Kind::Begin => child.first_child(),
            _ => Some(child),
        });
        inner.is_some_and(|inner| {
            let shares = |from: Node<'_>, to: Node<'_>| {
                let end = from.loc(Part::End);
                end.is_some_and(|end| same_line(cx, to.span().at_start(), end))
            };
            inner.kind() == Kind::If
                && !inner.is_ternary()
                && (shares(node, inner) || shares(inner, node))
        })
    })
}

/// `modifier_sharing_line_in_logical_operator?`
fn shares_line_in_operator(node: Node<'_>, cx: &Cx<'_>) -> bool {
    collection(node).is_some_and(|parent| matches!(parent.kind(), Kind::And | Kind::Or))
        && has_other_modifier_on_line(node, cx)
}

/// `another_modifier_if_on_same_line?`
fn has_other_modifier_on_line(node: Node<'_>, cx: &Cx<'_>) -> bool {
    collection(node).is_some_and(|collection| {
        collection.descendants().any(|other| {
            other.kind() == Kind::If
                && other.is_modifier_form()
                && same_line(cx, other.span().at_start(), node.span().at_start())
                && !other.same_code(node)
        })
    })
}

/// The texts of a node's heredocs with their ends, by whole lines. One inside another
/// moves along with it.
fn heredocs(node: Node<'_>, cx: &Cx<'_>) -> Vec<Span> {
    let heredocs = node.each_node().filter_map(|node| {
        let body = node.loc(Part::HeredocBody)?;
        Some(by_whole_lines(cx, body.to(node.loc(Part::HeredocEnd)?)))
    });
    let spans: Vec<Span> = heredocs.collect();
    let is_inside = |span: &Span| {
        let mut others = spans.iter();
        others.any(|other| other != span && other.contains(*span))
    };
    spans
        .iter()
        .filter(|span| !is_inside(span))
        .copied()
        .collect()
}
