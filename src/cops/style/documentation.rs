//! Adapted from RuboCop's `style/documentation.rb` and `mixin/documentation_comment.rb` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::annotation_comment::Annotations;
use crate::cops::support::ast_with_comments::comments_of;
use crate::cops::support::util::is_space;
use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, Kind, Node, Part, Slot, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Documentation", |config| {
        let allowed = config.get("AllowedConstants");
        let allowed = allowed.into_iter().flat_map(Value::strings);
        Ok(Documentation {
            allowed: allowed.map(str::to_owned).collect(),
            annotations: Annotations::new(config)?,
        })
    })
}

struct Documentation {
    allowed: Vec<String>,
    annotations: Annotations,
}

impl Cop for Documentation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let body = node.body();
        let (Some(name), Some(path)) = (node.identifier(), node.loc(Part::Name)) else {
            return;
        };
        if body.is_none() && node.kind() == Kind::Class
            || body.is_some_and(is_namespace)
            || self.is_documented(node, cx)
            || self.allowed.iter().any(|known| name.name() == Some(known))
            || is_hidden(node, name, cx)
            || body.is_some_and(|body| has_only_includes(Slot::Node(body)))
        {
            return;
        }
        let Some(full) = full_name(node) else {
            return cx.hand_over("a class in something unusual");
        };
        let message = format!(
            "Missing top-level documentation comment for `{} {full}`.",
            node.kind().name()
        );
        cx.offense(Span::new(node.span().start, path.end), message);
    }
}

impl Documentation {
    /// `documentation_comment?`
    fn is_documented<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) -> bool {
        let mut comments = comments_of(cx, node);
        comments.retain(|comment| comment.line < node.first_line());
        let is_right_above = comments.last().is_some_and(|last| {
            last.line + 1 == node.first_line() && cx.text(*last).starts_with('#')
        });
        is_right_above && comments.iter().any(|comment| self.is_prose(comment, cx))
    }

    fn is_prose(&self, comment: &Comment, cx: &Cx<'_>) -> bool {
        let text = cx.text(*comment);
        let word = text.trim_start_matches('#').trim_start_matches(is_space);
        let is_magic = text.starts_with('#')
            && !text.starts_with("##")
            && ["frozen_string_literal:", "encoding:"]
                .iter()
                .any(|magic| word.starts_with(magic));
        !is_magic && cx.directive(comment).is_none() && self.annotations.parts(text).is_none()
    }
}

/// `namespace?`: it has nothing but classes, modules and constants.
fn is_namespace(body: Node<'_>) -> bool {
    let is_constant = |node: Node<'_>| node.is_any(&[Kind::Class, Kind::Module, Kind::Casgn]);
    let is_visibility = |node: Node<'_>| {
        let mut arguments = node.arguments();
        let name = arguments.next().filter(|_| node.receiver().is_none());
        matches!(
            node.method_name(),
            Some("public_constant" | "private_constant")
        ) && node.kind() == Kind::Send
            && name.is_some_and(|name| name.is_any(&[Kind::Sym, Kind::Str]))
            && arguments.next().is_none()
    };
    match body.kind() {
        Kind::Begin => body
            .children()
            .all(|child| is_constant(child) || is_visibility(child)),
        _ => is_constant(body),
    }
}

/// `include_statement_only?`, which is true of all code without names and values too.
fn has_only_includes(part: Slot<'_>) -> bool {
    let Slot::Node(node) = part else {
        return false;
    };
    let is_include = || {
        let mut arguments = node.arguments();
        let module = arguments.next().filter(|_| node.receiver().is_none());
        matches!(node.method_name(), Some("include" | "extend" | "prepend"))
            && node.kind() == Kind::Send
            && module.is_some_and(|module| module.kind() == Kind::Const)
            && arguments.next().is_none()
    };
    is_include() || node.slots().all(has_only_includes)
}

/// `nodoc_self_or_outer_module?`
fn is_hidden<'a>(node: Node<'a>, name: Node<'a>, cx: &mut Cx<'a>) -> bool {
    if cx.comments().is_empty() {
        return false;
    }
    if has_nodoc(node, cx) {
        return true;
    }
    let is_compact = name.namespace().is_some();
    let is_outer = |node: &Node<'a>| {
        let inner = node.namespace().filter(|_| node.kind() == Kind::Const);
        inner.is_some_and(|inner| inner.kind() == Kind::Const && inner.namespace().is_none())
    };
    let outer = || node.each_node().find(is_outer);
    is_compact && outer().is_some_and(|outer| has_nodoc(outer, cx))
}

/// `nodoc_comment?`: the first child has the comment, on the line of the node. Those around
/// it need `:nodoc: all`.
fn has_nodoc<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> bool {
    for (n, node) in std::iter::once(node).chain(node.ancestors()).enumerate() {
        let first = match node.slots().next() {
            Some(Slot::Node(first)) => first,
            Some(Slot::Nil) | None => return false,
            Some(_) => continue,
        };
        let comment = comments_of(cx, first).first().copied();
        if let Some(comment) = comment.filter(|comment| comment.line == node.first_line()) {
            let text = cx.text(comment).strip_prefix('#').unwrap_or_default();
            let text = text.trim_start_matches(is_space);
            let all = text.strip_prefix(":nodoc:").map(|rest| {
                // Ruby reads the `\s` in RuboCop's string as a space.
                rest.trim_start_matches(' ')
                    .strip_prefix("all")
                    .filter(|_| rest.starts_with(' '))
            });
            let is_all = |rest: &str| rest.trim_start_matches(' ').is_empty();
            if all.is_some_and(|all| n == 0 || all.is_some_and(is_all)) {
                return true;
            }
        }
    }
    false
}

/// `identifier`: with the names of the classes and modules around it.
fn full_name(node: Node<'_>) -> Option<String> {
    let around = node.ancestors();
    let around = around.filter(|node| node.is_any(&[Kind::Class, Kind::Module]));
    let mut names = Vec::new();
    for node in std::iter::once(node).chain(around) {
        let mut scope = node.identifier();
        while let Some(part) = scope {
            scope = match part.kind() {
                Kind::Const => {
                    names.push(part.name()?);
                    part.namespace()
                }
                Kind::Cbase
                | Kind::SelfRef
                | Kind::Send
                | Kind::Csend
                | Kind::Lvar
                | Kind::Ivar
                | Kind::Cvar
                | Kind::Gvar => {
                    names.push(part.source());
                    None
                }
                _ => return None,
            };
        }
    }
    names.reverse();
    Some(names.join("::").replacen("::::", "::", 1))
}
