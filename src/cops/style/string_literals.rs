use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::string_literals_help::{Quotes, is_inside_interpolation};
use crate::cops::support::util::double_quotes_required;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

const INCONSISTENT: &str = "Inconsistent quote style.";
const PREFER_SINGLE: &str = "Prefer single-quoted strings when you don't need string \
                             interpolation or special symbols.";
const PREFER_DOUBLE: &str = "Prefer double-quoted strings unless you need single quotes to avoid \
                             extra backslashes for escaping.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StringLiterals", |config| {
        let consistent = config.get("ConsistentQuotesInMultiline");
        Ok(StringLiterals {
            style: Quotes::enforced(config)?,
            consistent_multiline: consistent.is_some_and(Value::is_truthy),
        })
    })
}

struct StringLiterals {
    style: EnforcedStyle<Quotes>,
    consistent_multiline: bool,
}

impl Cop for StringLiterals {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str, Kind::Dstr, Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::Str => {
                if node.loc(Part::Begin).is_none() || is_part_of_ignored_node(cx, node) {
                    return;
                }
                if self.style.chosen().are_wrong_for(node.source())
                    && !is_inside_interpolation(node)
                {
                    cx.offense_with_fix(node, self.message(), |fixer, cx| {
                        self.style.opposite_style_detected(cx);
                        self.style.chosen().correct(fixer, node);
                    });
                } else {
                    self.style.correct_style_detected(cx);
                }
            }
            Kind::Dstr if self.consistent_multiline => self.check_multiline(node, cx),
            Kind::Dstr => {}
            _ => ignore_node(cx, node),
        }
    }
}

impl StringLiterals {
    fn message(&self) -> &'static str {
        match self.style.chosen() {
            Quotes::Single => PREFER_SINGLE,
            Quotes::Double => PREFER_DOUBLE,
        }
    }

    fn report<'a>(&self, node: Node<'a>, message: &'static str, cx: &mut Cx<'a>) {
        cx.offense_with_fix(node, message, |fixer, _| {
            self.style.chosen().correct(fixer, node)
        });
    }

    /// Strings continued with a backslash at the end of the line.
    fn check_multiline<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_string = |part: Node<'_>| matches!(part.kind(), Kind::Str | Kind::Dstr);
        if node.is_heredoc() || !node.children().all(is_string) {
            return;
        }
        let quote_of = |part: Node<'a>| part.loc(Part::Begin).map(|quote| cx.text(quote));
        let mut quotes = node.children().map(quote_of);
        // A string that spans lines without closing its quotes has them on the
        // whole, not on each part.
        let first = quotes.next().flatten();
        let consistent = quotes.all(|quote| quote == first);
        if !consistent {
            self.report(node, INCONSISTENT, cx);
        } else if self.is_wrong_multiline(node, first.or(quote_of(node))) {
            self.report(node, self.message(), cx);
        }
        ignore_node(cx, node);
    }

    fn is_wrong_multiline(&self, node: Node<'_>, quote: Option<&str>) -> bool {
        let mut parts = node.children();
        match (self.style.chosen(), quote) {
            (Quotes::Double, Some("'")) => {
                parts.all(|part| self.style.chosen().are_wrong_for(part.source()))
            }
            (Quotes::Single, Some("\"")) => !parts
                .any(|part| part.kind() == Kind::Dstr || double_quotes_required(part.source())),
            _ => false,
        }
    }
}
