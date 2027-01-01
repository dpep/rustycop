//! Adapted from RuboCop's `style/arguments_forwarding.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::has_parentheses;
use crate::cops::support::util::add_parentheses;
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Fixer, Interests, Kind, Node, NodeId, Value};
use std::collections::HashSet;

const ALL: &str = "Use shorthand syntax `...` for arguments forwarding.";
const ARGUMENTS: &str = "Use anonymous positional arguments forwarding (`*`).";
const KEYWORDS: &str = "Use anonymous keyword arguments forwarding (`**`).";
const BLOCK: &str = "Use anonymous block arguments forwarding (`&`).";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ArgumentsForwarding", |config| {
        let blocks = config.for_cop("Naming/BlockForwarding");
        let block_style = blocks.get("EnforcedStyle").and_then(Value::as_str);
        let allows_rest_only = config.get("AllowOnlyRestArgument");
        Ok(ArgumentsForwarding {
            rest_names: names(config, "RedundantRestArgumentNames", "*"),
            keyword_names: names(config, "RedundantKeywordRestArgumentNames", "**"),
            block_names: names(config, "RedundantBlockArgumentNames", "&"),
            allows_rest_only: allows_rest_only.is_none_or(Value::is_truthy),
            uses_anonymous: config.is_on("UseAnonymousForwarding"),
            blocks_have_names: block_style == Some("explicit")
                && config.is_enabled("Naming/BlockForwarding"),
            ruby: config.target_ruby(),
        })
    })
    .min_ruby(2, 7)
}

/// The parameters that need no name, as written.
fn names(config: &CopConfig, option: &str, sigil: &str) -> Vec<String> {
    let names = config.get(option).and_then(Value::as_list);
    let names = names.unwrap_or_default().iter().filter_map(Value::as_str);
    let names = names.map(|name| format!("{sigil}{name}"));
    names.chain([sigil.to_owned()]).collect()
}

struct ArgumentsForwarding {
    rest_names: Vec<String>,
    keyword_names: Vec<String>,
    block_names: Vec<String>,
    allows_rest_only: bool,
    uses_anonymous: bool,
    blocks_have_names: bool,
    ruby: (u8, u8),
}

const FORWARDED: [Kind; 3] = [Kind::Restarg, Kind::Kwrestarg, Kind::Blockarg];

/// A method's parameters that may lose their names, or what a call passes them on with.
#[derive(Clone, Copy, Default)]
struct Forwarded<'a> {
    rest: Option<Node<'a>>,
    keywords: Option<Node<'a>>,
    block: Option<Node<'a>>,
}

impl<'a> Forwarded<'a> {
    fn all(self) -> impl Iterator<Item = Node<'a>> {
        [self.rest, self.keywords, self.block].into_iter().flatten()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    All,
    /// `...` as its three anonymous parts.
    AllAnonymous,
    Some,
}

struct Call<'a> {
    node: Node<'a>,
    class: Class,
    passes: Forwarded<'a>,
}

/// Those that got parentheses in a correction.
#[derive(Default)]
struct Parenthesized(HashSet<NodeId>);

impl Cop for ArgumentsForwarding {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&FORWARDED)
    }

    fn on_node<'a>(&self, parameter: Node<'a>, cx: &mut Cx<'a>) {
        let method = parameter.parent().and_then(Node::parent);
        let Some(node) = method.filter(|method| method.kind().is_any_def()) else {
            return;
        };
        let first = node.arguments().find(|it| it.is_any(&FORWARDED));
        if !first.is_some_and(|first| first.is(parameter)) {
            return;
        }
        let parameter = |kind: Kind, names: &[String]| {
            let parameter = node.arguments().find(|it| it.kind() == kind);
            parameter.filter(|it| names.iter().any(|name| name == it.source()))
        };
        let parameters = Forwarded {
            rest: parameter(Kind::Restarg, &self.rest_names),
            keywords: parameter(Kind::Kwrestarg, &self.keyword_names),
            block: parameter(Kind::Blockarg, &self.block_names),
        };
        let Some(body) = node.body() else {
            return;
        };
        if parameters.all().next().is_none() {
            return;
        }
        let used = used_names(body, parameters);
        let is_call = |n: &Node<'a>| n.kind().is_call() || n.is_any(&[Kind::Super, Kind::Yield]);
        let (calls, others): (Vec<Call<'a>>, Vec<Node<'a>>) = {
            let (mut calls, mut others) = (Vec::new(), Vec::new());
            for call in node.descendants().filter(is_call) {
                match self.classify(node, call, parameters, &used) {
                    Some(call) => calls.push(call),
                    None => others.push(call),
                }
            }
            (calls, others)
        };
        if calls.is_empty() {
            return;
        }
        let forwards_all = calls.iter().all(|call| call.class != Class::Some)
            && !others.into_iter().any(forwards_anonymous);
        if forwards_all {
            self.report_all(node, &calls, parameters, cx);
        } else if self.ruby >= (3, 2) && self.uses_anonymous {
            self.report_some(node, &calls, parameters, cx);
        }
    }
}

impl ArgumentsForwarding {
    /// `SendNodeClassifier`
    fn classify<'a>(
        &self,
        method: Node<'a>,
        call: Node<'a>,
        parameters: Forwarded<'a>,
        used: &[&str],
    ) -> Option<Call<'a>> {
        let name = |parameter: Option<Node<'a>>| parameter.and_then(Node::name);
        let is_used = |parameter| name(parameter).is_some_and(|name| used.contains(&name));
        let passes_on = |node: Node<'a>, parameter| {
            let value = node
                .first_child()
                .filter(|value| value.kind() == Kind::Lvar);
            value.is_some_and(|value| value.name() == name(parameter))
        };
        let find = |parameter, is_it: &dyn Fn(Node<'a>) -> Option<Node<'a>>| {
            let found = || call.arguments().find_map(is_it);
            (!is_used(parameter)).then(found).flatten()
        };
        let passes = Forwarded {
            rest: find(parameters.rest, &|it| {
                let is_it = it.kind() == Kind::Splat && passes_on(it, parameters.rest);
                is_it.then_some(it)
            }),
            keywords: find(parameters.keywords, &|it| {
                let is_it = |part: &Node<'a>| {
                    part.kind() == Kind::Kwsplat && passes_on(*part, parameters.keywords)
                };
                let parts = (it.kind() == Kind::Hash).then(|| it.children());
                parts.and_then(|mut parts| parts.find(is_it))
            }),
            block: find(parameters.block, &|it| {
                let is_it = it.kind() == Kind::BlockPass
                    && (it.first_child().is_none() || passes_on(it, parameters.block));
                is_it.then_some(it)
            }),
        };
        passes.all().next()?;
        let class = if passes_all_anonymous(method, call) {
            Class::AllAnonymous
        } else if [parameters.rest, parameters.keywords, parameters.block]
            .into_iter()
            .any(is_used)
            || !self.can_forward_all(method, call, parameters, passes)
        {
            Class::Some
        } else {
            Class::All
        };
        Some(Call {
            node: call,
            class,
            passes,
        })
    }

    fn can_forward_all<'a>(
        &self,
        method: Node<'a>,
        call: Node<'a>,
        parameters: Forwarded<'a>,
        passes: Forwarded<'a>,
    ) -> bool {
        let has = |kinds: &[Kind]| method.arguments().any(|it| it.is_any(kinds));
        // `def a(b = 1, ...)` is a syntax error in 3.0.
        if self.ruby <= (3, 0) && has(&[Kind::Optarg])
            || self.ruby >= (3, 2) && (passes.rest.is_none() || passes.keywords.is_none())
        {
            return false;
        }
        let forwards_block = match parameters.block {
            Some(_) => passes.block.is_some(),
            None => !self.allows_rest_only,
        };
        let has_other_keywords = has(&[Kind::Kwarg, Kind::Kwoptarg])
            || passes
                .keywords
                .and_then(Node::parent)
                .is_some_and(|hash| hash.child(1).is_some());
        if call.has_block() || !forwards_block || has_other_keywords {
            return false;
        }
        let is_missing = |parameter: Option<Node<'a>>, passed: Option<Node<'a>>| {
            parameter.is_some_and(|it| it.name().is_some()) && passed.is_none()
        };
        let count = parameters.all().count();
        let has_no_others = !is_missing(parameters.rest, passes.rest)
            && !is_missing(parameters.keywords, passes.keywords)
            && method.arguments().count() == count
            && call.arguments().count() == count;
        has_no_others
            || self.ruby >= (3, 0)
                && passes
                    .rest
                    .and_then(Node::right_sibling)
                    .is_none_or(|next| next.is_any(&[Kind::Hash, Kind::BlockPass]))
    }

    /// `add_forward_all_offenses`
    fn report_all<'a>(
        &self,
        method: Node<'a>,
        calls: &[Call<'a>],
        parameters: Forwarded<'a>,
        cx: &mut Cx<'a>,
    ) {
        for call in calls {
            let first = call.passes.rest.or(call.passes.keywords);
            if first.is_none() && call.class != Class::AllAnonymous {
                if call
                    .passes
                    .block
                    .is_some_and(|it| self.may_be_anonymous(it))
                {
                    self.report_block(true, method.args(), parameters.block, cx);
                    self.report_block(true, Some(call.node), call.passes.block, cx);
                }
                return;
            }
            let anonymous = || {
                let arguments = call.node.arguments();
                arguments
                    .filter(|it| it.kind() == Kind::ForwardedRestarg)
                    .last()
            };
            report_dots(call.node, call.node, first.or_else(anonymous), cx);
        }
        if let Some(arguments) = method.args() {
            report_dots(
                method,
                arguments,
                parameters.rest.or(parameters.keywords),
                cx,
            );
        }
    }

    /// `add_post_ruby_32_offenses`
    fn report_some<'a>(
        &self,
        method: Node<'a>,
        calls: &[Call<'a>],
        parameters: Forwarded<'a>,
        cx: &mut Cx<'a>,
    ) {
        if !calls.iter().all(|call| self.may_be_anonymous(call.node)) {
            return;
        }
        let places = |call: &Call<'a>| [method.args(), Some(call.node)];
        for call in calls {
            let Forwarded {
                rest,
                keywords,
                block,
            } = call.passes;
            if rest.is_some_and(|it| self.may_be_anonymous(it)) {
                for (around, it) in places(call).into_iter().zip([parameters.rest, rest]) {
                    report_one(it, ARGUMENTS, "*", around, cx);
                }
            }
            // The offense for the rest arguments takes care of the parentheses.
            let adds_parentheses = rest.is_none();
            if keywords.is_some_and(|it| self.may_be_anonymous(it)) {
                for (around, it) in places(call)
                    .into_iter()
                    .zip([parameters.keywords, keywords])
                {
                    report_one(it, KEYWORDS, "**", around.filter(|_| adds_parentheses), cx);
                }
            }
            if block.is_some_and(|it| self.may_be_anonymous(it)) {
                for (around, it) in places(call).into_iter().zip([parameters.block, block]) {
                    self.report_block(adds_parentheses, around, it, cx);
                }
            }
        }
    }

    fn report_block<'a>(
        &self,
        adds_parentheses: bool,
        around: Option<Node<'a>>,
        block: Option<Node<'a>>,
        cx: &mut Cx<'a>,
    ) {
        let has_name = block.is_some_and(|block| block.source() != "&");
        if self.ruby > (3, 0) && has_name && !self.blocks_have_names {
            report_one(block, BLOCK, "&", around.filter(|_| adds_parentheses), cx);
        }
    }

    /// Ruby 3.3.0 rejects an anonymous argument in a block.
    fn may_be_anonymous(&self, node: Node<'_>) -> bool {
        self.ruby >= (3, 4) || !is_in_block(node)
    }
}

fn is_in_block(node: Node<'_>) -> bool {
    node.ancestors().any(|around| around.kind().is_any_block())
}

/// `non_splat_or_block_pass_lvar_references`, of the parameters' names.
fn used_names<'a>(body: Node<'a>, parameters: Forwarded<'a>) -> Vec<&'a str> {
    let is_forwarding = |node: Node<'_>| {
        let around = node.parent().map(Node::kind);
        matches!(around, Some(Kind::Splat | Kind::Kwsplat | Kind::BlockPass))
    };
    let uses = body.descendants().filter(|node| match node.kind() {
        Kind::Lvar => !is_forwarding(*node),
        kind => kind == Kind::Lvasgn,
    });
    let uses: Vec<&str> = uses.filter_map(Node::name).collect();
    let names = parameters.all().filter_map(Node::name);
    names.filter(|name| uses.contains(name)).collect()
}

/// `ruby_32_only_anonymous_forwarding?`
fn passes_all_anonymous(method: Node<'_>, call: Node<'_>) -> bool {
    use Kind::*;
    let parameters: Vec<_> = method.arguments().collect();
    let arguments: Vec<_> = call.arguments().collect();
    let (Some(parameters), Some(arguments)) =
        (parameters.last_chunk::<3>(), arguments.last_chunk::<3>())
    else {
        return false;
    };
    let kinds = [Restarg, Kwrestarg, Blockarg];
    let is_anonymous =
        |(node, kind): (&Node<'_>, Kind)| node.kind() == kind && node.name().is_none();
    let [rest, keywords, block] = arguments;
    call.kind().is_call()
        && parameters.iter().zip(kinds).all(is_anonymous)
        && rest.kind() == ForwardedRestarg
        && keywords.kind() == Hash
        && keywords.child(1).is_none()
        && keywords
            .first_child()
            .is_some_and(|it| it.kind() == ForwardedKwrestarg)
        && block.kind() == BlockPass
        && block.first_child().is_none()
        && !is_in_block(call)
}

/// `forwards_anonymous_args?`
fn forwards_anonymous(call: Node<'_>) -> bool {
    call.arguments().any(|argument| match argument.kind() {
        Kind::Hash => {
            let mut parts = argument.children();
            parts.any(|part| part.kind() == Kind::ForwardedKwrestarg)
        }
        kind => kind == Kind::ForwardedRestarg,
    })
}

/// `register_forward_all_offense`
fn report_dots<'a>(node: Node<'a>, around: Node<'a>, first: Option<Node<'a>>, cx: &mut Cx<'a>) {
    if let (Some(first), Some(last)) = (first, node.last_argument()) {
        let at = first.span().to(last.span());
        cx.offense_with_fix(at, ALL, |fixer, cx| {
            add_missing_parentheses(fixer, around, cx);
            fixer.replace(at, "...");
        });
    }
}

fn report_one<'a>(
    node: Option<Node<'a>>,
    message: &'static str,
    sigil: &str,
    around: Option<Node<'a>>,
    cx: &mut Cx<'a>,
) {
    if let Some(node) = node {
        cx.offense_with_fix(node, message, |fixer, cx| {
            if let Some(around) = around {
                add_missing_parentheses(fixer, around, cx);
            }
            fixer.replace(node, sigil);
        });
    }
}

fn add_missing_parentheses<'a>(fixer: &mut Fixer, node: Node<'a>, cx: &mut Cx<'a>) {
    let is_operator = || node.is_setter_method() || node.is_operator_method() && !has_dot(node);
    if !has_parentheses(node)
        && !(node.kind().is_call() && is_operator())
        && cx.state::<Parenthesized>().0.insert(node.id())
    {
        add_parentheses(fixer, node, cx);
    }
}

fn has_dot(call: Node<'_>) -> bool {
    call.loc(crate::plugin::Part::Dot).is_some()
}
