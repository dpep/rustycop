use crate::cops::support::preceding_following_alignment::{
    AlignedEquals, aligned_with_preceding_equals_operator, aligned_with_subsequent_equals_operator,
    is_aligned_with_operator, is_aligned_with_something,
};
use crate::cops::support::range_help::{Space, with_surrounding_space};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

/// Operators between two operands. `!` and `[]` don't look like one.
const OPERATORS: [&str; 20] = [
    "|", "^", "&", "<=>", "==", "===", "=~", ">", ">=", "<", "<=", "<<", ">>", "+", "-", "*", "/",
    "%", "**", "!=",
];
const TWO_SPACES: &str = "  ";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAroundOperators", |config| {
        let is_space = |option| config.get(option).and_then(Value::as_str) == Some("space");
        let hashes = config.for_cop("Layout/HashAlignment");
        let extra = config.for_cop("Layout/ExtraSpacing");
        let is_on = |value: Option<&Value>| value.is_some_and(Value::is_truthy);
        Ok(SpaceAroundOperators {
            allows_alignment: is_on(config.get("AllowForAlignment")),
            spaces_exponent: is_space("EnforcedStyleForExponentOperator"),
            spaces_rational: is_space("EnforcedStyleForRationalLiterals"),
            hashes_are_tables: match hashes.get("EnforcedHashRocketStyle") {
                Some(Value::List(styles)) => styles.iter().any(|s| s.as_str() == Some("table")),
                style => style.and_then(Value::as_str) == Some("table"),
            },
            forces_equal_signs: is_on(extra.get("ForceEqualSignAlignment")),
            has_patterns: config.target_ruby() >= (3, 0),
        })
    })
}

struct SpaceAroundOperators {
    allows_alignment: bool,
    /// `a ** b`
    spaces_exponent: bool,
    /// `a / 2r`
    spaces_rational: bool,
    hashes_are_tables: bool,
    /// `Layout/ExtraSpacing` puts the space before `=`.
    forces_equal_signs: bool,
    has_patterns: bool,
}

/// What an operator can be lined up with.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    /// Other assignments.
    Assignment,
    /// The same, but only if `Layout/ExtraSpacing` does it.
    OtherAssignment,
    Pair,
    Other,
}

impl Cop for SpaceAroundOperators {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new()
            .kinds(&[Sclass, Class, Pair, If, Resbody, Def, Defs, And, Or])
            .kinds(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn, Masgn])
            .kinds(&[OpAsgn, OrAsgn, AndAsgn, MatchPattern, MatchAlt, MatchAs])
            .sends(&OPERATORS)
            .sends(&["!~"])
            .setters()
            .tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (used, operator, operand) = match node.kind() {
            Kind::If => {
                if node.is_ternary() {
                    self.check(Use::Other, node.loc(Part::Question), node.if_branch(), cx);
                    self.check(Use::Other, node.loc(Part::Colon), node.else_branch(), cx);
                }
                return;
            }
            Kind::Pair => {
                if !node.has_hash_rocket() || self.hashes_are_tables && !is_on_shared_line(node) {
                    return;
                }
                (Use::Pair, node.loc(Part::Operator), Some(node))
            }
            Kind::Resbody => (Use::Other, node.loc(Part::Assoc), node.exception_variable()),
            Kind::Class => (Use::Other, node.loc(Part::Operator), node.parent_class()),
            Kind::Def | Kind::Defs => (Use::Assignment, node.loc(Part::Assignment), node.body()),
            Kind::Send if node.is_setter_method() => {
                let value = node.first_argument();
                (Use::OtherAssignment, node.loc(Part::Operator), value)
            }
            Kind::Send => {
                if !is_regular_operation(node) {
                    return;
                }
                (Use::Other, node.selector(), node.first_argument())
            }
            Kind::MatchPattern if !self.has_patterns => return,
            Kind::Sclass | Kind::MatchPattern | Kind::MatchAlt | Kind::MatchAs => {
                (Use::Other, node.loc(Part::Operator), Some(node))
            }
            kind => {
                let used = match kind {
                    Kind::And | Kind::Or => Use::Other,
                    Kind::OpAsgn => Use::OtherAssignment,
                    _ => Use::Assignment,
                };
                (used, node.loc(Part::Operator), node.rhs())
            }
        };
        self.check(used, operator, operand, cx);
    }
}

impl SpaceAroundOperators {
    fn check<'a>(
        &self,
        used: Use,
        operator: Option<Span>,
        operand: Option<Node<'a>>,
        cx: &mut Cx<'a>,
    ) {
        let (Some(operator), Some(operand)) = (operator, operand) else {
            return;
        };
        let text = cx.text(operator);
        let is_tight = match text {
            "**" => !self.spaces_exponent,
            "/" => !self.spaces_rational && operand.kind() == Kind::Rational,
            _ => false,
        };
        if !is_tight && has_single_spaces(operator, cx) {
            return;
        }
        let spaced = with_surrounding_space(cx, operator, Space::default());
        let code = cx.text(spaced);
        let ends_before = |column| cx.column(spaced.end) == column;
        let comment = cx.comment_on_line(cx.line(operator.start));
        if code.starts_with('\n') || comment.is_some_and(|c| ends_before(cx.column(c.span.start))) {
            return;
        }
        let message = if is_tight {
            if spaced == operator {
                return;
            }
            format!("Space around operator `{text}` detected.")
        } else if is_space_missing(spaced, cx) {
            format!("Surrounding space missing for operator `{text}`.")
        } else if self.has_excess_before(used, operator, spaced, operand, cx)
            || code.ends_with(TWO_SPACES)
                && !(self.allows_alignment && is_aligned_with_something(cx, operand.span()))
        {
            format!("Operator `{text}` should be surrounded by a single space.")
        } else {
            return;
        };
        cx.offense_with_fix(operator, message, |fixer, _| {
            if is_tight {
                fixer.replace(spaced, text);
            } else if code.ends_with('\n') {
                fixer.replace(spaced, format!(" {text}\n"));
            } else if self.forces_equal_signs && !code.ends_with(' ') {
                fixer.insert_after(spaced, " ");
            } else {
                fixer.replace(spaced, format!(" {text} "));
            }
        });
    }

    fn has_excess_before<'a>(
        &self,
        used: Use,
        operator: Span,
        spaced: Span,
        operand: Node<'a>,
        cx: &mut Cx<'a>,
    ) -> bool {
        if !self.allows_alignment || !cx.text(spaced).starts_with(TWO_SPACES) {
            return false;
        }
        let in_group = match used {
            Use::Assignment => true,
            Use::OtherAssignment => self.forces_equal_signs,
            _ => false,
        };
        if !in_group {
            return !is_aligned_with_operator(cx, operator)
                && !(used == Use::Pair && has_rocket_in_column(operand, cx));
        }
        aligned_with_preceding_equals_operator(cx, operator) != AlignedEquals::Yes
            && aligned_with_subsequent_equals_operator(cx, operator) == AlignedEquals::No
    }
}

/// How most operators are written, so that nothing else needs to be looked at.
fn has_single_spaces(operator: Span, cx: &Cx<'_>) -> bool {
    let text = cx.source().text().as_bytes();
    let (before, after) = text.split_at(operator.start as usize);
    let after = &after[operator.len() as usize..];
    let is_code = |byte: &u8| !is_space((*byte).into()) && *byte != b'\\';
    matches!(before, [.., code, b' '] if is_code(code))
        && matches!(after, [b' ', code, ..] if is_code(code))
}

fn is_space_missing(spaced: Span, cx: &Cx<'_>) -> bool {
    let code = cx.text(spaced);
    let starts = code.starts_with(is_space);
    let continues = || cx.source().text()[spaced.end as usize..].starts_with("\\\n");
    !(starts && code.ends_with(is_space) || starts && continues())
}

fn is_regular_operation(node: Node<'_>) -> bool {
    let is_rational = || {
        node.is_method("/")
            && node.receiver().is_some_and(|r| r.kind() == Kind::Int)
            && node
                .first_argument()
                .is_some_and(|a| a.kind() == Kind::Rational)
    };
    // `a.b, c[0] = 1` sets without an operator of their own.
    node.loc(Part::Dot).is_none()
        && !node.is_assignment_method()
        && !node.is_unary_operation()
        && !is_rational()
}

/// `pairs_on_same_line?`: some pairs of its hash are next to each other.
fn is_on_shared_line(pair: Node<'_>) -> bool {
    let Some(hash) = pair.parent() else {
        return false;
    };
    let pairs: Vec<_> = hash.pairs().collect();
    let mut neighbours = pairs.windows(2);
    neighbours.any(|pair| pair[0].last_line() == pair[1].first_line())
}

/// Another pair of its hash has its `=>` in the same column.
fn has_rocket_in_column(pair: Node<'_>, cx: &Cx<'_>) -> bool {
    let rocket = |pair: Node<'_>| {
        let rocket = pair.loc(Part::Operator).filter(|_| pair.has_hash_rocket());
        rocket.map(|rocket| cx.column(rocket.start))
    };
    let column = rocket(pair);
    let pairs = pair.parent().into_iter().flat_map(Node::pairs);
    pairs.filter(|other| rocket(*other) == column).count() > 1
}
