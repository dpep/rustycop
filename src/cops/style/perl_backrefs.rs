//! Adapted from RuboCop's `style/perl_backrefs.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/PerlBackrefs", |_config| Ok(PerlBackrefs))
}

struct PerlBackrefs;

impl Cop for PerlBackrefs {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::BackRef, Kind::Gvar, Kind::NthRef])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        let better = match source {
            _ if node.kind() == Kind::NthRef => {
                format!("Regexp.last_match({})", source.trim_start_matches('$'))
            }
            "$&" | "$MATCH" => "Regexp.last_match(0)".to_owned(),
            "$`" | "$PREMATCH" => "Regexp.last_match.pre_match".to_owned(),
            "$'" | "$POSTMATCH" => "Regexp.last_match.post_match".to_owned(),
            _ => return,
        };
        let parent = node.parent().map(Node::kind);
        if parent == Some(Kind::Alias) {
            return;
        }
        let is_in_module = node
            .ancestors()
            .any(|it| it.is_any(&[Kind::Class, Kind::Module]));
        let scope = if is_in_module { "::" } else { "" };
        let message = format!("Prefer `{scope}{better}` over `{source}`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.replace(
                node,
                match parent {
                    Some(Kind::Dstr | Kind::Regexp | Kind::Xstr) => format!("{{{scope}{better}}}"),
                    _ => format!("{scope}{better}"),
                },
            );
        });
    }
}
