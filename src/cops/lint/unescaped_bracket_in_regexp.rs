//! Adapted from RuboCop's `lint/unescaped_bracket_in_regexp.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::range_help::contents;
use crate::cops::support::regexp_tree::{Part, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part as Loc};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnescapedBracketInRegexp", |_| {
        Ok(UnescapedBracketInRegexp)
    })
}

struct UnescapedBracketInRegexp;

impl Cop for UnescapedBracketInRegexp {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Regexp])
            .sends(&["new", "compile"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Regexp {
            if node.source().contains(']')
                && let Some(regexp) = Regexp::of(node, cx)
            {
                check(&regexp, "\\]", cx);
            }
            return;
        }
        if node.each_node().any(|inside| inside.kind() == Kind::Dstr) {
            return;
        }
        for call in node.each_node().filter(|inside| is_regexp_new(*inside)) {
            let text = call
                .first_argument()
                .filter(|text| text.kind() == Kind::Str);
            let Some(text) = text.filter(|text| !text.is_heredoc()) else {
                continue;
            };
            let (Some(inside), Some(value)) = (contents(text), text.str_value()) else {
                continue;
            };
            if cx.text(inside) != value || !value.contains(']') {
                continue;
            }
            let opening = text.loc(Loc::Begin).map_or("", |begin| cx.text(begin));
            let is_raw = opening == "'" || opening.starts_with("%q");
            let escaped = if is_raw { "\\]" } else { "\\\\]" };
            if let Some(regexp) = Regexp::of_string(value, inside.start, cx) {
                check(&regexp, escaped, cx);
            }
        }
    }
}

fn is_regexp_new(node: Node<'_>) -> bool {
    node.kind() == Kind::Send
        && (node.is_method("new") || node.is_method("compile"))
        && node
            .receiver()
            .is_some_and(|class| class.is_global_const("Regexp"))
}

fn check(regexp: &Regexp, escaped: &str, cx: &mut Cx<'_>) {
    // The `]` after `[` or `[^` is in the set, which regexp_parser doesn't know.
    let mut is_after_empty_set = false;
    for expr in regexp.exprs() {
        match expr.part {
            Part::Set if expr.children.is_empty() => is_after_empty_set = true,
            Part::Literal => {
                for (index, _) in regexp.text(expr).match_indices(']') {
                    let start = expr.start + index;
                    if std::mem::take(&mut is_after_empty_set) || start == 0 {
                        continue;
                    }
                    let at = regexp.span(start, start + 1);
                    let message = "Regular expression has `]` without escape.";
                    cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, escaped));
                }
            }
            _ => {}
        }
    }
}
