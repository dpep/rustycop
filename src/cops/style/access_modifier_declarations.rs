//! Adapted from RuboCop's `style/access_modifier_declarations.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ast_with_comments::{comments_of, range_with_comments};
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::endless_method_body_help::is_command;
use crate::cops::support::range_help::{by_whole_lines, by_whole_lines_with_newline};
use crate::cops::support::util::begins_its_line;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

const MODIFIERS: [&str; 4] = ["private", "protected", "public", "module_function"];
const ATTRS: [&str; 4] = ["attr", "attr_reader", "attr_writer", "attr_accessor"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/AccessModifierDeclarations", |config| {
        let styles = [("group", true), ("inline", false)];
        Ok(AccessModifierDeclarations {
            groups: EnforcedStyle::new(config, &styles)?,
            allows_symbols: config.is_on("AllowModifiersOnSymbols"),
            allows_attrs: config.is_on("AllowModifiersOnAttrs"),
            allows_alias_method: config.is_on("AllowModifiersOnAliasMethod"),
            allows_command_in_argument: config.target_ruby() >= (4, 0),
        })
    })
}

struct AccessModifierDeclarations {
    groups: EnforcedStyle<bool>,
    allows_symbols: bool,
    allows_attrs: bool,
    allows_alias_method: bool,
    allows_command_in_argument: bool,
}

impl Cop for AccessModifierDeclarations {
    fn interests(&self) -> Interests {
        Interests::new().calls(&MODIFIERS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(selector) = node.selector().filter(|_| !self.is_allowed(node)) else {
            return;
        };
        let name = cx.text(selector);
        if !self.is_offense(node) {
            self.groups.correct_style_detected(cx);
            return;
        }
        if self.groups.chosen() {
            let message = format!("`{name}` should not be inlined in method definitions.");
            cx.offense_with_fix(selector, message, |fixer, cx| group(node, fixer, cx));
        } else {
            let message = format!("`{name}` should be inlined in method definitions.");
            cx.offense_with_fix(selector, message, |fixer, cx| inline(node, fixer, cx));
        }
        self.groups.opposite_style_detected(cx);
    }
}

impl AccessModifierDeclarations {
    fn is_allowed(&self, node: Node<'_>) -> bool {
        let is_part =
            |parent: Node<'_>| parent.kind() == Kind::Pair || parent.kind().is_any_block();
        let has_symbol = has_symbol(node);
        !node.is_access_modifier()
            || node.parent().is_some_and(is_part)
            || !has_symbol && node.arguments().any(|it| it.kind() == Kind::Splat)
            || self.allows_symbols && has_symbol
            || self.allows_attrs && has_attr(node)
            || self.allows_alias_method && has_alias_method(node)
    }

    fn is_offense(&self, node: Node<'_>) -> bool {
        if !self.groups.chosen() {
            return !node.has_arguments() && self.are_inlinable(&grouped_defs(node));
        }
        let is_left_alone = match node.parent() {
            Some(parent) => parent.kind() == Kind::If,
            None => has_symbol(node),
        };
        // Only the last one of a row, so that they stay in order.
        !is_left_alone
            && node.has_arguments()
            && !node.right_siblings().any(|sibling| {
                sibling.kind() == Kind::Send
                    && sibling.method_name() == node.method_name()
                    && !self.is_allowed(sibling)
                    && sibling.has_arguments()
                    && !modified(sibling).is_empty()
            })
    }

    fn are_inlinable(&self, defs: &[Node<'_>]) -> bool {
        let is_safe = |def: &Node<'_>| {
            let body = def.body().filter(|_| def.is_endless());
            body.is_none_or(|body| self.is_body_inlinable(body))
        };
        !defs.is_empty() && defs.iter().all(is_safe)
    }

    /// `body_unsafe_to_inline?` of an endless method, turned around: in `private def a = b c`
    /// the arguments and a `do` block may go to `private`.
    fn is_body_inlinable(&self, mut body: Node<'_>) -> bool {
        let is_do_block = |it: Node<'_>| {
            it.kind().is_any_block()
                && it.has_keywords()
                && !it.send_node().is_some_and(Node::is_lambda_literal)
        };
        if body.each_node().any(is_do_block) {
            return false;
        }
        while let Some(inner) = body.body().filter(|_| body.kind() == Kind::Rescue) {
            body = inner;
        }
        let is_not = body.is_prefix_not() && !body.is_parenthesized();
        self.allows_command_in_argument || !is_not && !is_command(body)
    }
}

/// `access_modifier_with_symbol?`
fn has_symbol(node: Node<'_>) -> bool {
    let mut arguments = node.arguments();
    let Some(first) = arguments.next() else {
        return false;
    };
    match first.kind() {
        Kind::Sym => arguments.all(|it| it.kind() == Kind::Sym),
        Kind::Splat if arguments.next().is_none() => first.first_child().is_some_and(|list| {
            list.is_any(&[Kind::Const, Kind::Send]) || list.is_percent_symbol_array()
        }),
        _ => false,
    }
}

/// The only argument, if it is a call of one of these without a receiver.
fn only_call<'a>(node: Node<'a>, names: &[&str]) -> Option<Node<'a>> {
    let only = node
        .first_argument()
        .filter(|_| node.arguments().count() == 1)?;
    let is_one = only.kind() == Kind::Send
        && only.receiver().is_none()
        && only.method_name().is_some_and(|name| names.contains(&name));
    is_one.then_some(only)
}

fn has_attr(node: Node<'_>) -> bool {
    only_call(node, &ATTRS).is_some_and(Node::has_arguments)
}

fn has_alias_method(node: Node<'_>) -> bool {
    only_call(node, &["alias_method"]).is_some_and(|call| call.arguments().count() == 2)
}

/// `find_corresponding_def_nodes`: none if a symbol's method isn't defined here.
fn modified(node: Node<'_>) -> Vec<Node<'_>> {
    if !has_symbol(node) {
        return node.first_argument().into_iter().collect();
    }
    let symbols = node.arguments().filter(|it| it.kind() == Kind::Sym);
    let names: Vec<_> = symbols.map(Node::name).collect();
    let siblings = node.parent().into_iter().flat_map(Node::children);
    let defs = siblings.filter(|it| it.kind() == Kind::Def && names.contains(&it.method_name()));
    let defs: Vec<_> = defs.collect();
    if defs.len() == names.len() {
        defs
    } else {
        Vec::new()
    }
}

/// `select_grouped_def_nodes`: the methods up to the next bare modifier.
fn grouped_defs(node: Node<'_>) -> Vec<Node<'_>> {
    let is_bare = |it: &Node<'_>| {
        it.kind() == Kind::Send
            && it.first_child().is_none()
            && it
                .method_name()
                .is_some_and(|name| MODIFIERS.contains(&name))
    };
    let group = node.right_siblings().take_while(|it| !is_bare(it));
    group.filter(|it| it.kind() == Kind::Def).collect()
}

fn group<'a>(node: Node<'a>, fixer: &mut Fixer, cx: &mut Cx<'a>) {
    let defs = modified(node);
    let Some(name) = node.method_name().filter(|_| !defs.is_empty()) else {
        return;
    };
    let comments = comments_of(cx, node);
    let comments = comments.iter().map(|comment| cx.text(comment.span));
    let lines: Vec<&str> = comments
        .chain(defs.iter().map(|def| def.source()))
        .collect();
    let code = lines.join("\n");
    let is_bare = |it: &Node<'_>| {
        it.kind() == Kind::Send && it.method_name() == Some(name) && !it.has_arguments()
    };
    let bare = node
        .parent()
        .and_then(|parent| parent.children().find(is_bare));
    let scopes = [Kind::Class, Kind::Module, Kind::Sclass];
    let scope = node.ancestors().find(|it| it.is_any(&scopes));
    if let Some(bare) = bare {
        fixer.insert_after(bare, format!("\n\n{code}"));
    } else if let Some(end) = scope.and_then(|scope| scope.loc(Part::End)) {
        let newline = if begins_its_line(cx, end) { "" } else { "\n" };
        fixer.insert_before(end, format!("{newline}{name}\n\n{code}\n"));
    } else {
        fixer.replace(node, format!("{name}\n\n{code}"));
        return;
    }
    for it in defs.into_iter().chain([node]) {
        remove(it, fixer, cx);
    }
}

fn inline<'a>(node: Node<'a>, fixer: &mut Fixer, cx: &mut Cx<'a>) {
    let next = node.right_sibling();
    match next.filter(|_| node.parent().is_some_and(|it| it.kind() == Kind::Begin)) {
        Some(next) => {
            let comments = comments_of(cx, next);
            let above = comments.iter().find(|it| it.line < next.first_line());
            let end = above.map_or(next.span().start, |comment| comment.span.start);
            fixer.remove(Span::new(node.span().start, end));
        }
        None => remove(node, fixer, cx),
    }
    let name = node.method_name().unwrap_or_default();
    for def in grouped_defs(node) {
        fixer.insert_before(def, format!("{name} "));
    }
}

/// With its comments and lines, if nothing else is on them.
fn remove<'a>(node: Node<'a>, fixer: &mut Fixer, cx: &mut Cx<'a>) {
    let lines = cx.text(by_whole_lines(cx, node));
    let is_space = |c: char| c == '\0' || c.is_ascii_whitespace() || c == '\x0b';
    if lines.trim_matches(is_space) == node.source() {
        let with_comments = range_with_comments(cx, node);
        fixer.remove(by_whole_lines_with_newline(cx, with_comments));
    } else {
        fixer.remove(node);
    }
}
