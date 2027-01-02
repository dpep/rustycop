//! Adapted from RuboCop's `lint/useless_times.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::regexp_tree;
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessTimes", |_config| Ok(UselessTimes))
}

struct UselessTimes;

impl Cop for UselessTimes {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["times"])
    }

    fn on_node<'a>(&self, call: Node<'a>, cx: &mut Cx<'a>) {
        let count = match call.receiver().and_then(Node::value) {
            Some(Literal::Int(count)) if count <= 1 => count.to_string(),
            Some(Literal::BigInt(count)) if count.starts_with('-') => {
                cx.hand_over("an integer that takes more than 64 bits");
                return;
            }
            _ => return,
        };
        let mut arguments = call.arguments();
        let method = match (arguments.next(), arguments.next()) {
            (None, _) => None,
            (Some(given), None) if given.kind() == Kind::BlockPass => {
                let method = given.first_child().filter(|it| it.kind() == Kind::Sym);
                let Some(method) = method.and_then(Node::name) else {
                    return;
                };
                Some(method)
            }
            _ => return,
        };
        let node = call.block_node().unwrap_or(call);
        let message = format!("Useless call to `{count}.times` detected.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            let is_in_send = node.parent().is_some_and(|it| it.kind() == Kind::Send);
            if is_in_send || !starts_line(node, cx) {
                return;
            }
            let is_block = node.kind() == Kind::Block;
            if count != "1" || is_block && node.body().is_none() {
                if !has_code_after(node, cx) {
                    fixer.remove(by_whole_lines_with_newline(cx, node));
                }
            } else if let Some(method) = method {
                fixer.replace(node, method);
            } else if let Some(better) = node.body().and_then(|it| body_alone(node, it, cx)) {
                fixer.replace(node, better);
            }
        });
    }
}

/// `own_line?`
fn starts_line(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let line = cx.line_text(node.first_line());
    let column = cx.column(node.span().start) as usize;
    line.chars().take(column).all(is_space)
}

fn has_code_after(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let end = node.span().end;
    let line = by_whole_lines_with_newline(cx, node);
    let after = cx
        .text(Span::new(end, line.end))
        .trim_start_matches(is_space);
    !after.is_empty() && !after.starts_with('#')
}

/// `autocorrect_block`: the body of a block that runs once.
fn body_alone<'a>(block: Node<'a>, body: Node<'a>, cx: &mut Cx<'a>) -> Option<String> {
    if block.kind() != Kind::Block || needs_block(block, body) {
        return None;
    }
    let mut parameters = block.arguments();
    let parameter = match (parameters.next(), parameters.next()) {
        (None, _) => None,
        (Some(only), None) if only.kind() == Kind::Arg => only.name(),
        _ => return None,
    };
    let mut source = body.source().to_owned();
    if let Some(name) = parameter {
        if body.each_node().any(|it| writes(it, name, cx)) {
            return None;
        }
        let is_use = |it: &Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(name);
        let uses: Vec<Node<'a>> = body.each_node().filter(is_use).collect();
        if !uses.iter().all(|it| is_replaceable(*it)) {
            return None;
        }
        for it in uses.iter().rev() {
            let at = |offset: u32| (offset - body.span().start) as usize;
            source.replace_range(at(it.span().start)..at(it.span().end), "0");
        }
    }
    Some(with_indentation_of(block, body, &source, cx))
}

/// `needs_enclosing_block?` and `orphans_loop_control_keyword?`
fn needs_block(block: Node<'_>, body: Node<'_>) -> bool {
    use Kind::*;
    let is_loop = |it: Node<'_>| it.kind().is_any_block() || it.is_any(&[While, Until, For]);
    let is_orphan = |it: Node<'_>| {
        let mut inside = it.ancestors().take_while(|around| !around.is(block));
        it.is_any(&[Next, Break, Redo]) && !inside.any(is_loop)
    };
    body.is_any(&[Rescue, Ensure]) || body.each_node().any(|it| it.is_heredoc() || is_orphan(it))
}

/// `writes_argument?`
fn writes<'a>(node: Node<'a>, name: &str, cx: &mut Cx<'a>) -> bool {
    use Kind::*;
    match node.kind() {
        Arg | Optarg | Restarg | Kwarg | Kwoptarg | Kwrestarg | Blockarg | Shadowarg | Lvasgn
        | MatchVar => node.name() == Some(name),
        MatchWithLvasgn => {
            let Some(regexp) = node
                .first_child()
                .and_then(|it| regexp_tree::Regexp::of(it, cx))
            else {
                return true;
            };
            let named = ["(?<", "(?'"].map(|open| format!("{open}{name}"));
            regexp.exprs().any(|expr| {
                let text = regexp.text(expr);
                let after = named
                    .iter()
                    .find_map(|open| text.strip_prefix(open.as_str()));
                after.is_some_and(|after| after.starts_with(['>', '\'']))
            })
        }
        _ => false,
    }
}

fn is_replaceable(variable: Node<'_>) -> bool {
    let parent = variable.parent();
    !parent.is_some_and(|it| it.kind() == Kind::Pin || it.is_value_omission())
        && !variable.ancestors().any(|it| it.kind() == Kind::Defined)
}

/// `fix_indentation`
fn with_indentation_of(block: Node<'_>, body: Node<'_>, source: &str, cx: &Cx<'_>) -> String {
    let column = cx.column(block.span().start) as usize;
    let shift = (cx.column(body.span().start) as usize).checked_sub(column);
    let takes_less = begins_its_line(cx, body);
    let mut lines = source.trim_end_matches('\n').split('\n');
    let mut code = lines.next().unwrap_or_default().to_owned();
    for line in lines {
        let blank = line.len() - line.trim_start_matches([' ', '\t']).len();
        let excess = match (blank.checked_sub(column), shift) {
            (Some(excess), Some(shift)) if takes_less || excess >= shift => excess.min(shift),
            _ => 0,
        };
        let kept = if excess == 0 { 0 } else { column };
        code.push('\n');
        code.push_str(&line[..kept]);
        code.push_str(&line[kept + excess..]);
    }
    code
}
