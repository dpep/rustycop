use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/GlobalStdStream", |_config| Ok(GlobalStdStream))
}

struct GlobalStdStream;

impl Cop for GlobalStdStream {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["STDIN", "STDOUT", "STDERR"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let namespace = node.namespace();
        if namespace.is_some_and(|namespace| namespace.kind() != Kind::Cbase) {
            return;
        }
        let Some(constant) = node.name() else {
            return;
        };
        let variable = format!("${}", constant.to_lowercase());
        // `$stdout = STDOUT` takes back a redirection.
        let is_reset = namespace.is_none()
            && node.parent().is_some_and(|parent| {
                parent.kind() == Kind::Gvasgn && parent.name() == Some(&variable)
            });
        if !is_reset {
            let message = format!("Use `{variable}` instead of `{constant}`.");
            cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, variable));
        }
    }
}
