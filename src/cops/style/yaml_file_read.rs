//! Adapted from RuboCop's `style/yaml_file_read.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{only, sent_to};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/YAMLFileRead", |config| {
        Ok(YAMLFileRead {
            has_safe_load_file: config.target_ruby() > (2, 7),
        })
    })
}

struct YAMLFileRead {
    has_safe_load_file: bool,
}

impl Cop for YAMLFileRead {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["YAML"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("YAML"));
        let Some(call) = call.and_then(sent_to) else {
            return;
        };
        let method = match call.method_name() {
            Some("safe_load") if !self.has_safe_load_file => return,
            Some(method @ ("load" | "safe_load" | "parse")) => method,
            _ => return,
        };
        let mut arguments = call.arguments();
        let (Some(path), Some(name)) = (arguments.next().and_then(read_path), call.selector())
        else {
            return;
        };
        let arguments = [path].into_iter().chain(arguments);
        let arguments: Vec<&str> = arguments.map(Node::source).collect();
        let prefer = format!("{method}_file({})", arguments.join(", "));
        let at = name.to(call.span());
        cx.offense_with_fix(at, format!("Use `{prefer}` instead."), |fixer, _| {
            fixer.replace(at, prefer);
        });
    }
}

/// The path in `File.read(path)`
fn read_path(node: Node<'_>) -> Option<Node<'_>> {
    let is_file = |it: Node<'_>| it.is_global_const("File");
    let is_read =
        node.kind() == Kind::Send && node.is_method("read") && node.receiver().is_some_and(is_file);
    only(node.arguments()).filter(|_| is_read)
}
