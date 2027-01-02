//! Adapted from RuboCop's `style/redundant_file_extension_in_require.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::offset_by;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantFileExtensionInRequire", |_config| {
        Ok(RedundantFileExtensionInRequire)
    })
}

struct RedundantFileExtensionInRequire;

impl Cop for RedundantFileExtensionInRequire {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["require", "require_relative"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let path = node.first_argument().filter(|path| {
            node.receiver().is_none()
                && node.arguments().count() == 1
                && path.kind() == Kind::Str
                && path.str_value().is_some_and(|path| path.ends_with(".rb"))
        });
        let Some(path) = path else {
            return;
        };
        let end = path.span().end;
        let extension = Span::new(offset_by(cx, end, -4), offset_by(cx, end, -1));
        let before = cx.text(Span::new(path.span().start, extension.start));
        if !before.ends_with('\\') {
            let message = "Redundant `.rb` file extension detected.";
            cx.offense_with_fix(extension, message, |fixer, _| fixer.remove(extension));
        }
    }
}
