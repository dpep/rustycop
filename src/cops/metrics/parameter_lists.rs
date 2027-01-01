use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/ParameterLists", |config| {
        let number = |option: &str| {
            let value = config.get(option).and_then(Value::as_int);
            value.ok_or_else(|| ConfigError(format!("{option} is not a number")))
        };
        Ok(ParameterLists {
            max: number("Max")?,
            max_optional: number("MaxOptionalParameters")?,
            counts_keywords: config.get("CountKeywordArgs").is_some_and(Value::is_truthy),
        })
    })
}

struct ParameterLists {
    max: i64,
    max_optional: i64,
    counts_keywords: bool,
}

impl Cop for ParameterLists {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Args])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.parent() else {
            return;
        };
        if parent.kind().is_any_def() {
            self.check_optional(parent, node, cx);
        }
        let counts = |parameter: &Node<'_>| match parameter.kind() {
            Kind::Blockarg => false,
            Kind::Kwarg | Kind::Kwoptarg => self.counts_keywords,
            _ => true,
        };
        let count = node.children().filter(counts).count() as i64;
        if count <= self.max
            || parent.is_lambda()
            || parent.is_proc()
            || is_initializer_of_struct(parent)
        {
            return;
        }
        let max = self.max;
        let message =
            format!("Avoid parameter lists longer than {max} parameters. [{count}/{max}]");
        cx.offense_with_fix(node, message, |_, cx| cx.exclude_limit("Max", count));
    }
}

impl ParameterLists {
    fn check_optional<'a>(&self, method: Node<'a>, parameters: Node<'a>, cx: &mut Cx<'a>) {
        let optional = parameters.children().filter(|p| p.kind() == Kind::Optarg);
        let (count, max) = (optional.count() as i64, self.max_optional);
        if count <= max {
            return;
        }
        let message = format!("Method has too many optional parameters. [{count}/{max}]");
        cx.offense_with_fix(method, message, |_, cx| {
            cx.exclude_limit("MaxOptionalParameters", count);
        });
    }
}

/// An `initialize` alone in the block of `Struct.new` or `Data.define` has the parameters
/// of the members.
fn is_initializer_of_struct(method: Node<'_>) -> bool {
    let block = method.parent().filter(|_| method.is_method("initialize"));
    block.is_some_and(|block| {
        let Some(call) = block.send_node() else {
            return false;
        };
        let constant = match call.method_name() {
            Some("new") => "Struct",
            Some("define") => "Data",
            _ => return false,
        };
        call.kind() == Kind::Send
            && call
                .receiver()
                .is_some_and(|on| on.is_global_const(constant))
            && !block.has_arguments()
    })
}
