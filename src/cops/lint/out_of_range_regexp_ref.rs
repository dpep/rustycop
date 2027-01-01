//! Adapted from RuboCop's `lint/out_of_range_regexp_ref.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::regexp_tree::{Part, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Slot};

const METHODS: [&str; 18] = [
    "=~",
    "===",
    "match",
    "grep",
    "gsub",
    "gsub!",
    "sub",
    "sub!",
    "[]",
    "slice",
    "slice!",
    "index",
    "rindex",
    "scan",
    "partition",
    "rpartition",
    "start_with?",
    "end_with?",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/OutOfRangeRegexpRef", |_| Ok(OutOfRangeRegexpRef))
}

struct OutOfRangeRegexpRef;

/// The file has a `$1`.
#[derive(Default)]
struct HasRef(bool);

impl Cop for OutOfRangeRegexpRef {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::NthRef])
    }

    fn on_node<'a>(&self, _: Node<'a>, cx: &mut Cx<'a>) {
        cx.state::<HasRef>().0 = true;
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        if !cx.state::<HasRef>().0 {
            return;
        }
        // The captures of the last match, if they are known.
        let mut groups = Some(0);
        let mut left: Vec<(Node<'a>, bool)> =
            cx.root().map(|root| (root, false)).into_iter().collect();
        while let Some((node, is_done)) = left.pop() {
            if is_done {
                after_call(node, &mut groups, cx);
                continue;
            }
            match node.kind() {
                Kind::MatchWithLvasgn => {
                    if let Some(regexp) = node.first_child() {
                        groups = captures(regexp, cx).or(groups);
                    }
                }
                Kind::When => {
                    let conditions = node.conditions().filter(|c| c.kind() == Kind::Regexp);
                    groups = conditions.filter_map(|regexp| captures(regexp, cx)).max();
                }
                Kind::InPattern => {
                    let Some(pattern) = node.first_child() else {
                        continue;
                    };
                    let regexps = pattern.each_node().filter(|n| n.kind() == Kind::Regexp);
                    let is_regexp = pattern.kind() == Kind::Regexp;
                    let regexps = regexps.filter(|regexp| !is_regexp || regexp.is(pattern));
                    groups = regexps.filter_map(|regexp| captures(regexp, cx)).max();
                }
                Kind::NthRef => check(node, groups, cx),
                kind if kind.is_call() && METHODS.iter().any(|name| node.is_method(name)) => {
                    left.push((node, true));
                }
                _ => {}
            }
            let first = left.len();
            left.extend(node.children().map(|child| (child, false)));
            left[first..].reverse();
        }
    }
}

fn check<'a>(node: Node<'a>, groups: Option<i64>, cx: &mut Cx<'a>) {
    let Some(Slot::Value(Literal::Int(number))) = node.slots().next() else {
        return;
    };
    let Some(groups) = groups.filter(|groups| number > *groups) else {
        return;
    };
    let (count, group) = match groups {
        0 => ("no".to_owned(), "groups"),
        1 => ("1".to_owned(), "group"),
        groups => (groups.to_string(), "groups"),
    };
    let message = format!("${number} is out of range ({count} regexp capture {group} detected).");
    cx.offense(node, message);
}

/// `after_send`
fn after_call<'a>(node: Node<'a>, groups: &mut Option<i64>, cx: &mut Cx<'a>) {
    let is_regexp = |node: &Node<'a>| node.kind() == Kind::Regexp;
    let receiver = node.receiver().filter(is_regexp);
    let first = node.first_argument();
    if receiver.is_none()
        && first.is_some_and(|n| n.kind().is_basic_literal() && n.kind() != Kind::Str)
    {
        return;
    }
    let first = first.filter(|first| is_regexp(first) && !node.is_method("==="));
    *groups = first.or(receiver).and_then(|regexp| captures(regexp, cx));
}

/// The number of captures that the match sets; an interpolation could have more.
fn captures<'a>(regexp: Node<'a>, cx: &mut Cx<'a>) -> Option<i64> {
    if regexp.has_interpolation() {
        return None;
    }
    let regexp = Regexp::of(regexp, cx)?;
    let count = |part| regexp.exprs().filter(|expr| expr.part == part).count() as i64;
    Some(match count(Part::Named) {
        0 => count(Part::Capture),
        named => named,
    })
}
