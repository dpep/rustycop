//! Adapted from RuboCop's `style/redundant_return.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantReturn", |config| {
        let allows_several = config.is_on("AllowMultipleReturnValues");
        Ok(RedundantReturn { allows_several })
    })
}

struct RedundantReturn {
    /// `return a, b`
    allows_several: bool,
}

impl Cop for RedundantReturn {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF).blocks_of(&[
            "define_method",
            "define_singleton_method",
            "lambda",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = node.send_node();
        if call.is_none_or(|call| call.kind() == Kind::Send) {
            self.check(node.body(), cx);
        }
    }
}

impl RedundantReturn {
    /// `check_branch`
    fn check<'a>(&self, node: Option<Node<'a>>, cx: &mut Cx<'a>) {
        let Some(node) = node else {
            return;
        };
        match node.kind() {
            Kind::Return => self.check_return(node, cx),
            Kind::Case | Kind::CaseMatch => {
                for branch in node.branches() {
                    self.check(branch, cx);
                }
            }
            Kind::If if !node.is_ternary() => {
                self.check(node.if_branch(), cx);
                self.check(node.else_branch(), cx);
            }
            Kind::Rescue => {
                for branch in node.branches() {
                    self.check(branch, cx);
                }
                if !node.has_else() {
                    self.check(node.body(), cx);
                }
            }
            Kind::Ensure => self.check(node.place(0), cx),
            Kind::Begin | Kind::Kwbegin => self.check(node.children().last(), cx),
            _ => {}
        }
    }

    fn check_return<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let has_several = node.child(1).is_some();
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let message = match has_several {
            true if self.allows_several => return,
            true => "Redundant `return` detected. To return multiple values, use an array.",
            false => "Redundant `return` detected.",
        };
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            correct(fixer, node, keyword, cx);
        });
    }
}

fn correct<'a>(fixer: &mut Fixer, node: Node<'a>, keyword: Span, cx: &Cx<'a>) {
    let Some(argument) = node.first_argument() else {
        fixer.replace(node, "nil");
        return;
    };
    let mut enclose = |around: Node<'a>, open: &str, close: &str| {
        let parts = around.first_child().zip(around.children().last());
        if let Some((first, last)) = parts {
            fixer.insert_before(first, open);
            fixer.insert_after(last, close);
        }
    };
    if node.child(1).is_some() {
        enclose(node, "[", "]");
    } else if argument.kind() == Kind::Hash && !argument.has_braces() {
        enclose(argument, "{", "}");
    }
    if node.has_splat_argument() {
        let source = argument.source();
        fixer.replace(argument, source.strip_prefix('*').unwrap_or(source));
    }
    let right = Space {
        side: Side::Right,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, keyword, right));
}
