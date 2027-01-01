//! Adapted from RuboCop's `style/expand_path_arguments.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::arguments;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ExpandPathArguments", |_config| {
        Ok(ExpandPathArguments)
    })
}

struct ExpandPathArguments;

impl Cop for ExpandPathArguments {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["expand_path"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        let mut given = node.arguments();
        match (given.next(), given.next(), given.next()) {
            (None, ..) => check_pathname(node, receiver, cx),
            (Some(path), Some(from), None) if receiver.is_global_const("File") => {
                check_file(node, path, from, cx);
            }
            _ => {}
        }
    }
}

/// `File.expand_path('../a', __FILE__)`
fn check_file<'a>(node: Node<'a>, path: Node<'a>, from: Node<'a>, cx: &mut Cx<'a>) {
    if from.source() != "__FILE__" || path.kind() != Kind::Str {
        return;
    }
    let (Some(selector), Some(both)) = (node.selector(), arguments(node)) else {
        return;
    };
    let mut inside = path.source().chars();
    inside.next();
    inside.next_back();
    let current = inside.as_str();
    let steps = depth(current);
    let parent = parent_path(current);
    let new_path = match parent.as_str() {
        "" => String::new(),
        parent => format!("'{parent}', "),
    };
    let new_from = if steps == 0 { "__FILE__" } else { "__dir__" };
    let message = format!(
        "Use `expand_path({new_path}{new_from})` instead of `expand_path('{current}', __FILE__)`."
    );
    cx.offense_with_fix(selector, message, |fixer, _| {
        if steps < 2 {
            return fixer.replace(both, new_from);
        }
        fixer.replace(path, format!("'{parent}'"));
        fixer.replace(from, new_from);
    });
}

fn parts(path: &str) -> impl Iterator<Item = &str> {
    let path = path.trim_end_matches('/');
    path.split('/')
        .filter(move |part| !path.is_empty() && *part != ".")
}

fn depth(path: &str) -> usize {
    parts(path).count()
}

/// Without the first `..`.
fn parent_path(path: &str) -> String {
    let mut parts: Vec<&str> = parts(path).collect();
    if let Some(up) = parts.iter().position(|part| *part == "..") {
        parts.remove(up);
    }
    parts.join("/")
}

/// `Pathname(__FILE__).parent.expand_path`
fn check_pathname<'a>(node: Node<'a>, parent: Node<'a>, cx: &mut Cx<'a>) {
    let is_parent =
        parent.kind() == Kind::Send && parent.is_method("parent") && !parent.has_arguments();
    let Some(pathname) = parent
        .receiver()
        .filter(|it| is_parent && it.kind() == Kind::Send)
    else {
        return;
    };
    let call = match pathname.receiver() {
        None if pathname.is_method("Pathname") => "Pathname",
        Some(class) if pathname.is_method("new") && class.is_global_const("Pathname") => {
            "Pathname.new"
        }
        _ => return,
    };
    let only = pathname
        .first_argument()
        .filter(|it| it.right_sibling().is_none());
    let Some(file) = only.filter(|it| it.source() == "__FILE__") else {
        return;
    };
    let message = format!(
        "Use `{call}(__dir__).expand_path` instead of `{call}(__FILE__).parent.expand_path`."
    );
    cx.offense_with_fix(node, message, |fixer, _| {
        fixer.replace(file, "__dir__");
        for part in [Part::Dot, Part::Selector] {
            if let Some(at) = parent.loc(part) {
                fixer.remove(at);
            }
        }
    });
}
