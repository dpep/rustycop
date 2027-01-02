//! Adapted from rubocop-performance's `performance/compare_with_block.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{Arg, Cop, CopDef, Cx, Interests, Kind, Node, Pattern};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/CompareWithBlock", |_| Ok(CompareWithBlock))
}

static COMPARE: Pattern =
    Pattern::new("(block $(send _ _) (args (arg $_a) (arg $_b)) $(send send :<=> send))");

static BODY: Pattern =
    Pattern::new("(send (send (lvar %1) $_method $...) :<=> (send (lvar %2) _method $...))");

struct CompareWithBlock;

impl Cop for CompareWithBlock {
    fn interests(&self) -> Interests {
        Interests::new().plain_blocks_of(&["sort", "sort!", "min", "max", "minmax"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some((call, a, b, body)) = COMPARE.captures::<(Node, &str, &str, Node)>(block) else {
            return;
        };
        let parameters = [("1", Arg::Name(a)), ("2", Arg::Name(b))];
        let Some((method, arguments, others)) = BODY
            .with(&parameters)
            .captures::<(&str, Vec<Node>, Vec<Node>)>(body)
        else {
            return;
        };
        let key = match (method, &arguments[..], &others[..]) {
            ("[]", [key], [other]) => Some((key, other)),
            (name, [], []) if name != "[]" => None,
            _ => return,
        };
        let is_plain = |key: Node<'_>| key.is_any(&[Kind::Sym, Kind::Str, Kind::Int]);
        if key.is_some_and(|(key, other)| !is_plain(*key) || !key.same_code(*other)) {
            return;
        }
        let Some(at) = from_selector(call, block) else {
            return;
        };
        let compare = call.method_name().unwrap_or_default();
        let prefer = match compare.strip_suffix('!') {
            Some(name) => format!("{name}_by!"),
            None => format!("{compare}_by"),
        };
        let (instead, called) = match key.map(|(key, _)| key.source()) {
            Some(key) => (format!(" {{ |a| a[{key}] }}"), format!("[{key}]")),
            None => (format!("(&:{method})"), format!(".{method}")),
        };
        let message = format!(
            "Use `{prefer}{instead}` instead of `{compare} {{ |{a}, {b}| {a}{called} <=> {b}{called} }}`."
        );
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, prefer + &instead));
    }
}
