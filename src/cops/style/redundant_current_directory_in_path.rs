//! Adapted from RuboCop's `style/redundant_current_directory_in_path.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantCurrentDirectoryInPath", |_| {
        Ok(RedundantCurrentDirectoryInPath)
    })
}

struct RedundantCurrentDirectoryInPath;

impl Cop for RedundantCurrentDirectoryInPath {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["require_relative"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(path) = node.first_argument() else {
            return;
        };
        let (Some(at), Some(start)) = (path.source().find("./"), start_of(path)) else {
            return;
        };
        let Literal::Str(start) = start else {
            return cx.hand_over("a path that isn't valid UTF-8");
        };
        let Some(rest) = start.strip_prefix('.').filter(|it| it.starts_with('/')) else {
            return;
        };
        let size = start.len() - rest.trim_start_matches('/').len();
        let at = path.span().start + at as u32;
        let redundant = Span::new(at, at + size as u32);
        let message = "Remove the redundant current directory path.";
        cx.offense_with_fix(redundant, message, |fixer, _| fixer.remove(redundant));
    }
}

/// `leading_path_content`: the text before any interpolation
fn start_of(path: Node<'_>) -> Option<Literal<'_>> {
    match path.kind() {
        Kind::Str => path.value(),
        Kind::Dstr => path
            .first_child()
            .filter(|it| it.kind() == Kind::Str)?
            .value(),
        _ => None,
    }
}
