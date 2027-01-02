//! Adapted from RuboCop's `lint/uri_regexp.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UriRegexp", |config| {
        let has_new_parser = config.target_ruby() >= (3, 4);
        let parser = if has_new_parser {
            "RFC2396_PARSER"
        } else {
            "DEFAULT_PARSER"
        };
        Ok(UriRegexp { parser })
    })
}

struct UriRegexp {
    parser: &'static str,
}

impl Cop for UriRegexp {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["regexp"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let uri = node.receiver().filter(|it| it.is_global_const("URI"));
        let (Some(uri), Some(selector)) = (uri, node.selector()) else {
            return;
        };
        let argument = node.first_argument();
        let argument = argument.map_or(String::new(), |it| format!("({})", it.source()));
        let preferred = format!("{}::{}.make_regexp{argument}", uri.source(), self.parser);
        let message = format!(
            "`{}` is obsolete and should not be used. Instead, use `{preferred}`.",
            node.source()
        );
        cx.offense_with_fix(selector, message, |fixer, _| fixer.replace(node, preferred));
    }
}
