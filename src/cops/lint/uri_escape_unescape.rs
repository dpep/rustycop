//! Adapted from RuboCop's `lint/uri_escape_unescape.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UriEscapeUnescape", |_config| Ok(UriEscapeUnescape))
}

struct UriEscapeUnescape;

impl Cop for UriEscapeUnescape {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["escape", "encode", "unescape", "decode"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(uri) = node.receiver().filter(|it| it.is_global_const("URI")) else {
            return;
        };
        let method = node.method_name().unwrap_or_default();
        let (cgi, form) = match method {
            "escape" | "encode" => ("CGI.escape", "encode"),
            _ => ("CGI.unescape", "decode"),
        };
        let scope = if uri.namespace().is_some() { "::" } else { "" };
        let message = format!(
            "`{scope}URI.{method}` method is obsolete and should not be used. Instead, use \
             `{cgi}`, `URI.{form}_www_form` or `URI.{form}_www_form_component` depending on \
             your specific use case."
        );
        cx.offense(node, message);
    }
}
