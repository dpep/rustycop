//! Adapted from RuboCop's `naming/memoized_instance_variable_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/MemoizedInstanceVariableName", |config| {
        let styles = [
            ("disallowed", Underscore::Disallowed),
            ("required", Underscore::Required),
            ("optional", Underscore::Optional),
        ];
        let style = EnforcedStyle::of(config, "EnforcedStyleForLeadingUnderscores", &styles)?;
        Ok(MemoizedInstanceVariableName {
            underscore: style.chosen(),
        })
    })
}

/// Before the variable's name.
#[derive(Clone, Copy, PartialEq)]
enum Underscore {
    Disallowed,
    Required,
    Optional,
}

struct MemoizedInstanceVariableName {
    underscore: Underscore,
}

impl Cop for MemoizedInstanceVariableName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::OrAsgn, Kind::Defined])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Defined {
            return self.check_defined(node, cx);
        }
        let Some(variable) = node.lhs().filter(|it| it.kind() == Kind::Ivasgn) else {
            return;
        };
        let Some((method, name)) = method_around(node) else {
            return;
        };
        let Some(body) = method.body() else {
            return cx.hand_over("RuboCop raises on a method without a body here");
        };
        let is_last = || match body.slots().last() {
            Some(Slot::Node(last)) => last.same_code(node),
            _ => false,
        };
        if body.same_code(node) || is_last() {
            self.check(name, variable, &[name_of(variable)], cx);
        }
    }
}

impl MemoizedInstanceVariableName {
    /// `return @a if defined?(@a)` at the start and `@a = b` at the end.
    fn check_defined<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(variable) = node.first_child().filter(|it| it.kind() == Kind::Ivar) else {
            return;
        };
        let Some((method, name)) = method_around(node) else {
            return;
        };
        let body = method.body().filter(|it| it.kind() == Kind::Begin);
        let Some((first, last)) = body.and_then(|body| {
            let first = body.first_child()?;
            Some((first, first.right_siblings().last()?))
        }) else {
            return;
        };
        let is_it = |it: Node<'a>| it.kind() == Kind::Ivar && it.name() == variable.name();
        let only_child = |it: Node<'a>, kind: Kind| {
            let child = it.first_child().filter(|_| it.kind() == kind)?;
            (child.right_sibling().is_none() && is_it(child)).then_some(child)
        };
        if first.kind() != Kind::If || first.place(2).is_some() {
            return;
        }
        let (Some(defined), Some(returned)) = (
            first.place(0).and_then(|it| only_child(it, Kind::Defined)),
            first.place(1).and_then(|it| only_child(it, Kind::Return)),
        ) else {
            return;
        };
        let is_assigned = last.kind() == Kind::Ivasgn && last.name() == variable.name();
        if is_assigned && last.rhs().is_some() {
            let places = [defined.span(), returned.span(), name_of(last)];
            self.check(name, last, &places, cx);
        }
    }

    fn check<'a>(&self, method: &str, variable: Node<'a>, places: &[Span], cx: &mut Cx<'a>) {
        let initializers = [
            "initialize",
            "initialize_clone",
            "initialize_copy",
            "initialize_dup",
        ];
        let bare = method.replace(['!', '?', '='], "");
        let at_name = variable.name().unwrap_or_default();
        let name = at_name.replacen('@', "", 1);
        if !is_plain_name(&bare) || initializers.contains(&method) || self.fits(&bare, &name) {
            return;
        }
        let suggested = match self.underscore {
            Underscore::Required => format!("@_{bare}"),
            _ => format!("@{bare}"),
        };
        let message = if self.underscore == Underscore::Required && !name.starts_with('_') {
            format!(
                "Memoized variable `{at_name}` does not start with `_`. Use `{suggested}` instead."
            )
        } else {
            format!(
                "Memoized variable `{at_name}` does not match method name `{method}`. Use \
                 `{suggested}` instead."
            )
        };
        for &place in places {
            cx.offense_with_fix(place, message.clone(), |fixer, _| {
                fixer.replace(place, suggested.as_str());
            });
        }
    }

    /// `variable_name_candidates`
    fn fits(&self, method: &str, variable: &str) -> bool {
        let is_private_method = method.starts_with('_');
        let with = variable.strip_prefix('_') == Some(method);
        let without = method.strip_prefix('_').unwrap_or(method) == variable;
        let same = method == variable;
        match self.underscore {
            Underscore::Required => with || is_private_method && same,
            Underscore::Disallowed => same || without,
            Underscore::Optional => same || with || without,
        }
    }
}

fn name_of(assignment: Node<'_>) -> Span {
    assignment.loc(Part::Name).unwrap_or(assignment.span())
}

/// `nameable_method?`
fn is_plain_name(name: &str) -> bool {
    !name.starts_with(|c: char| c.is_ascii_digit())
        && !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `find_definition`: the method and its name.
fn method_around(node: Node<'_>) -> Option<(Node<'_>, &str)> {
    node.ancestors().find_map(|it| {
        if it.kind().is_any_def() {
            return Some((it, it.name()?));
        }
        let call = it.send_node().filter(|_| it.kind() == Kind::Block)?;
        let name = call.first_argument()?;
        let defines = call.kind() == Kind::Send
            && matches!(
                call.method_name(),
                Some("define_method" | "define_singleton_method")
            )
            && name.right_sibling().is_none();
        let text = match name.kind() {
            Kind::Sym => name.name()?,
            Kind::Str => name.str_value()?,
            _ => return None,
        };
        defines.then_some((it, text))
    })
}
