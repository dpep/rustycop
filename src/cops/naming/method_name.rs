//! Adapted from RuboCop's `naming/method_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_formatting::{NAMING, NameFormat};
use crate::cops::support::identifiers::ForbiddenNames;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Span};

const ACCESSORS: [&str; 4] = ["attr", "attr_reader", "attr_writer", "attr_accessor"];

const OPERATORS: [&str; 30] = [
    "|", "^", "&", "<=>", "==", "===", "=~", ">", ">=", "<", "<=", "<<", ">>", "+", "-", "*", "/",
    "%", "**", "~", "+@", "-@", "!@", "~@", "[]", "[]=", "!", "!=", "!~", "`",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/MethodName", |config| {
        Ok(MethodName {
            format: NameFormat::new(config, &NAMING)?,
            forbidden: ForbiddenNames::new(config)?,
        })
    })
}

struct MethodName {
    format: NameFormat,
    forbidden: ForbiddenNames,
}

impl Cop for MethodName {
    fn interests(&self) -> Interests {
        let others = [
            "define_method",
            "define_singleton_method",
            "new",
            "define",
            "alias_method",
        ];
        Interests::new()
            .kinds(&[Kind::Def, Kind::Defs, Kind::Alias])
            .sends(&others)
            .sends(&ACCESSORS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::Def | Kind::Defs => self.check_def(node, cx),
            Kind::Alias => {
                let name = node.first_child().filter(|name| name.kind() == Kind::Sym);
                self.check_literal(name, cx);
            }
            _ => self.check_call(node, cx),
        }
    }
}

impl MethodName {
    fn check_def<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = node.method_name() else {
            return;
        };
        if node.is_operator_method() || self.format.is_allowed(name) {
            return;
        }
        let at = || node.loc(Part::Name).unwrap_or(node.span());
        self.check(node, name, at, at, cx);
    }

    fn check_call<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let on = |name| node.receiver().is_some_and(|on| on.is_global_const(name));
        let arguments = || node.arguments();
        match node.method_name().unwrap_or_default() {
            "define_method" | "define_singleton_method" => {
                let Some((argument, name)) = node.first_argument().and_then(named) else {
                    return;
                };
                if !self.format.is_allowed(name) && (self.forbidden.has(name) || !is_operator(name))
                {
                    self.check(node, name, || after_selector(node), || argument.span(), cx);
                }
            }
            "new" if on("Struct") => {
                // The first one may be the name of the class.
                let is_class = |node: &Node<'_>| node.kind() == Kind::Str;
                let skipped = usize::from(node.first_argument().as_ref().is_some_and(is_class));
                arguments()
                    .skip(skipped)
                    .for_each(|name| self.check_literal(Some(name), cx));
            }
            "define" if on("Data") => {
                arguments().for_each(|name| self.check_literal(Some(name), cx));
            }
            "alias_method" if arguments().count() == 2 => {
                self.check_literal(node.first_argument(), cx);
            }
            name if ACCESSORS.contains(&name) && node.receiver().is_none() => {
                self.check_accessors(node, cx);
            }
            _ => {}
        }
    }

    /// A name that is a symbol or a string.
    fn check_literal<'a>(&self, literal: Option<Node<'a>>, cx: &mut Cx<'a>) {
        let Some((node, name)) = literal.and_then(named) else {
            return;
        };
        if !self.format.is_allowed(name) && (self.forbidden.has(name) || !is_operator(name)) {
            self.check(node, name, || node.span(), || node.span(), cx);
        }
    }

    fn check_accessors<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(last) = node.last_argument() else {
            return;
        };
        for (_, name) in node.arguments().filter_map(named) {
            if self.format.is_allowed(name) {
                continue;
            }
            if self.forbidden.has(name) {
                // RuboCop names the last one, whichever it is about.
                let name = named(last).map_or("", |(_, name)| name);
                cx.offense(last, forbidden(name));
            } else {
                self.check(node, name, || after_selector(node), || last.span(), cx);
            }
        }
    }

    /// `name_at` is where a forbidden name is reported.
    fn check<'a>(
        &self,
        node: Node<'a>,
        name: &str,
        at: impl FnOnce() -> Span,
        name_at: impl FnOnce() -> Span,
        cx: &mut Cx<'a>,
    ) {
        if self.forbidden.has(name) {
            cx.offense(name_at(), forbidden(name));
            return;
        }
        let message = |style: &str| format!("Use {style} for method names.").into();
        self.format.check(node, name, at, message, cx);
    }
}

fn forbidden(name: &str) -> String {
    format!("`{name}` is forbidden, use another method name instead.")
}

fn named(node: Node<'_>) -> Option<(Node<'_>, &str)> {
    let is_name = matches!(node.kind(), Kind::Sym | Kind::Str);
    match node.value().filter(|_| is_name)? {
        Literal::Str(name) => Some((node, name)),
        _ => None,
    }
}

/// What a call is given, and a parenthesis after it.
fn after_selector(node: Node<'_>) -> Span {
    let start = node.selector().map_or(node.span().start, |at| at.end + 1);
    Span::new(start, node.span().end)
}

fn is_operator(name: &str) -> bool {
    !name.starts_with(|c: char| c.is_alphanumeric() || c == '_') && OPERATORS.contains(&name)
}
