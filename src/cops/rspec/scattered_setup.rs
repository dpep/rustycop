//! Adapted from rubocop-rspec's `rspec/scattered_setup.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::final_end_location::{final_body_location, final_end_location};
use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::rspec::{Language, called};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/ScatteredSetup", |config| {
        Ok(ScatteredSetup {
            language: Language::new(config)?,
        })
    })
}

struct ScatteredSetup {
    language: Language,
}

/// Hooks behind the group that they belong to.
#[derive(Default)]
struct Hooks(Vec<(NodeId, NodeId)>);

/// What two hooks have in common that run at the same time.
struct Key<'a> {
    name: &'a str,
    scope: Scope,
    /// Names with their values, and `None` for `true`.
    metadata: Vec<(Node<'a>, Option<Node<'a>>)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Each,
    Context,
    Suite,
    Other,
}

impl Cop for ScatteredSetup {
    fn interests(&self) -> Interests {
        let hooks: Vec<&str> = self.language.hooks.iter().collect();
        Interests::new().blocks_of(&hooks)
    }

    /// The Ruby starts from the groups.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let language = &self.language;
        if !language.is_hook(node) {
            return;
        }
        let mut around = node.ancestors();
        let ends_scope = |it: &Node<'_>| {
            language.changes_scope(*it) || language.is_example(*it) || language.is_hook(*it)
        };
        let group = around.find(ends_scope);
        if let Some(group) = group.filter(|it| language.is_example_group(*it)) {
            cx.state::<Hooks>().0.push((group.id(), node.id()));
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let mut hooks = std::mem::take(&mut cx.state::<Hooks>().0);
        hooks.sort_unstable();
        for hooks in hooks.chunk_by(|a, b| a.0 == b.0) {
            if hooks.len() > 1 {
                let hooks: Vec<Node<'a>> = hooks.iter().map(|(_, hook)| cx.node(*hook)).collect();
                self.check(hooks, cx);
            }
        }
    }
}

impl ScatteredSetup {
    /// For all hooks of a group.
    fn check<'a>(&self, hooks: Vec<Node<'a>>, cx: &mut Cx<'a>) {
        let mut groups: Vec<(Key<'a>, Vec<Node<'a>>)> = Vec::new();
        for hook in hooks {
            let Some(name) = hook.send_node().and_then(called) else {
                continue;
            };
            if name == "around" || is_in_class_method(hook) || !has_known_scope(hook) {
                continue;
            }
            let Some(key) = key(hook, name) else {
                return cx.hand_over("RuboCop fails on metadata that isn't a symbol or a hash");
            };
            match groups.iter_mut().find(|(known, _)| known.is_same(&key)) {
                Some((_, hooks)) => hooks.push(hook),
                None => groups.push((key, vec![hook])),
            }
        }
        for (key, hooks) in groups.iter().filter(|(_, hooks)| hooks.len() > 1) {
            for hook in hooks {
                let lines = hooks.iter().map(|other| other.first_line());
                let others = lines.filter(|line| *line != hook.first_line());
                let lines: Vec<String> = others.map(|line| line.to_string()).collect();
                let message = format!(
                    "Do not define multiple `{}` hooks in the same example group (also defined on \
                     line{} {}).",
                    key.name,
                    if lines.len() == 1 { "" } else { "s" },
                    lines.join(", ")
                );
                cx.offense_with_fix(*hook, message, |fixer, cx| {
                    let first = hooks[0];
                    let Some(body) = first.body().filter(|_| self.can_merge(first, *hook, cx))
                    else {
                        return;
                    };
                    let moved = hook.body().map_or("", |body| {
                        let end = final_end_location(*hook, cx).start;
                        cx.text(Span::new(body.span().start, end))
                    });
                    fixer.insert_after(final_body_location(body, cx), format!("\n{moved}"));
                    fixer.remove(by_whole_lines_with_newline(cx, *hook));
                });
            }
        }
    }

    /// `mergeable?`, for a first one with a body.
    fn can_merge(&self, first: Node<'_>, hook: Node<'_>, cx: &Cx<'_>) -> bool {
        let mut between = first.right_siblings().take_while(|it| !it.is(hook));
        !first.same_code(hook)
            && !between.any(|it| self.is_setup(it))
            && cx.line(final_end_location(first, cx).start) <= first.last_line()
    }

    /// What runs before the examples and isn't a hook: `let!`, `subject!` and included code.
    fn is_setup(&self, node: Node<'_>) -> bool {
        let language = &self.language;
        let call = match node.kind() {
            Kind::Block => node.send_node(),
            _ => Some(node),
        };
        let includes =
            |name| name == "include_examples" || language.includes.has_of(&["Context"], name);
        let Some(call) = call else {
            return false;
        };
        (language.is_let(node) || language.is_subject(node)) && call.is_bang_method()
            || called(call).is_some_and(includes)
    }
}

impl Key<'_> {
    fn is_same(&self, other: &Key<'_>) -> bool {
        let is_same_value = |a: Option<Node<'_>>, b: Option<Node<'_>>| match (a, b) {
            (Some(a), Some(b)) => a.same_code(b),
            (None, None) => true,
            _ => false,
        };
        self.name == other.name
            && self.scope == other.scope
            && self.metadata.len() == other.metadata.len()
            && self.metadata.iter().all(|(name, value)| {
                let mut others = other.metadata.iter();
                others.any(|(other, its)| name.same_code(*other) && is_same_value(*value, *its))
            })
    }
}

/// `None` where RuboCop fails.
fn key<'a>(hook: Node<'a>, name: &'a str) -> Option<Key<'a>> {
    let mut arguments = hook.send_node()?.arguments().peekable();
    let scope = match arguments.peek() {
        Some(it) if it.kind() == Kind::Sym => match it.name() {
            Some("each" | "example") => Scope::Each,
            Some("context" | "all") => Scope::Context,
            Some("suite") => Scope::Suite,
            _ => Scope::Other,
        },
        _ => Scope::Each,
    };
    let mut metadata: Vec<(Node<'a>, Option<Node<'a>>)> = Vec::new();
    // The Ruby takes none from a block with `_1` or `it`.
    if hook.kind() == Kind::Block {
        let is_scope = arguments.peek().is_some_and(|it| it.kind() == Kind::Sym);
        if is_scope && scope != Scope::Other {
            arguments.next();
        }
        let mut add = |name: Node<'a>, value: Option<Node<'a>>| {
            metadata.retain(|(known, _)| !known.same_code(name));
            metadata.push((name, value));
        };
        for argument in arguments {
            match argument.kind() {
                Kind::Sym => add(argument, None),
                Kind::Hash => {
                    for pair in argument.children().filter(|it| it.kind() == Kind::Pair) {
                        let value = pair.pair_value().filter(|it| it.kind() != Kind::True);
                        add(pair.key()?, value);
                    }
                }
                _ => return None,
            }
        }
    }
    Some(Key {
        name,
        scope,
        metadata,
    })
}

/// `knowable_scope?`
fn has_known_scope(hook: Node<'_>) -> bool {
    let scope = hook.send_node().and_then(Node::first_argument);
    scope.is_none_or(|scope| scope.is_any(&[Kind::Sym, Kind::Hash]))
}

/// `inside_class_method?`, for a hook that is all of the method.
fn is_in_class_method(hook: Node<'_>) -> bool {
    hook.parent().is_some_and(|method| match method.kind() {
        Kind::Defs => true,
        Kind::Def => {
            let mut around = method.ancestors();
            let first = around.next();
            let class = match first {
                Some(it) if it.kind() == Kind::Begin => around.next(),
                _ => first,
            };
            class.is_some_and(|it| it.kind() == Kind::Sclass)
        }
        _ => false,
    })
}
