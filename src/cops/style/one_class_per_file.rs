use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

const MESSAGE: &str = "Do not define multiple classes/modules at the top level in a single file.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OneClassPerFile", |config| {
        let allowed = config.get("AllowedClasses").and_then(Value::as_list);
        let allowed = allowed.unwrap_or_default().iter();
        Ok(OneClassPerFile {
            allowed: allowed
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        })
    })
}

struct OneClassPerFile {
    allowed: Vec<String>,
}

#[derive(Default)]
struct HasOne(bool);

impl Cop for OneClassPerFile {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_at_top = node
            .parent()
            .is_none_or(|parent| parent.kind() == Kind::Begin && parent.parent().is_none());
        let name = node.identifier().and_then(Node::name);
        if !is_at_top || name.is_some_and(|name| self.allowed.iter().any(|other| other == name)) {
            return;
        }
        let has_one = std::mem::replace(&mut cx.state::<HasOne>().0, true);
        if let Some(name) = node.loc(Part::Name).filter(|_| has_one) {
            cx.offense(Span::new(node.span().start, name.end), MESSAGE);
        }
    }
}
