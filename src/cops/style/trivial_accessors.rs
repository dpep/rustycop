use crate::cops::support::allowed_methods::AllowedMethods;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrivialAccessors", |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        Ok(TrivialAccessors {
            allowed: AllowedMethods::new(config),
            exact_name: is_on("ExactNameMatch"),
            allows_predicates: is_on("AllowPredicates"),
            allows_dsl_writers: is_on("AllowDSLWriters"),
            ignores_class_methods: is_on("IgnoreClassMethods"),
        })
    })
}

struct TrivialAccessors {
    allowed: AllowedMethods,
    /// The method has to be named like the variable.
    exact_name: bool,
    allows_predicates: bool,
    allows_dsl_writers: bool,
    ignores_class_methods: bool,
}

impl Cop for TrivialAccessors {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(variable) = node
            .body()
            .filter(|b| b.is_any(&[Kind::Ivar, Kind::Ivasgn]))
        else {
            return;
        };
        let is_reader = variable.kind() == Kind::Ivar && !node.has_arguments();
        let is_writer = !is_reader && is_writer(node, variable);
        let has_same_name = has_same_name(node, variable);
        let name = node.method_name().unwrap_or_default();
        if !is_reader && !is_writer
            || node.parent().is_none()
            || self.ignores_class_methods && node.kind() == Kind::Defs
            || name == "initialize"
            || self.allowed.allow(name)
            || self.exact_name && !has_same_name
            || is_reader && self.allows_predicates && node.is_predicate_method()
            || is_writer && self.allows_dsl_writers && !node.is_assignment_method()
            || is_in_module_or_instance_eval(node)
        {
            return;
        }
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let kind = if is_reader { "reader" } else { "writer" };
        let message = format!("Use `attr_{kind}` to define trivial {kind} methods.");
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            if node.parent().is_some_and(|p| p.kind() == Kind::Send)
                || !has_same_name
                || node.is_predicate_method()
                || is_writer && !node.is_assignment_method()
            {
                return;
            }
            let accessor = format!("attr_{kind} :{}", name.strip_suffix('=').unwrap_or(name));
            if node.kind() == Kind::Def {
                fixer.replace(node, accessor);
            } else if node.receiver().is_some_and(|on| on.kind() == Kind::SelfRef) {
                let indent = " ".repeat(cx.column(node.span().start) as usize);
                let code = format!("class << self\n{indent}  {accessor}\n{indent}end");
                fixer.replace(node, code);
            }
        });
    }
}

/// `def a=(b) @a = b end`
fn is_writer(node: Node<'_>, assignment: Node<'_>) -> bool {
    let mut parameters = node.arguments();
    parameters
        .next()
        .is_some_and(|first| first.kind() == Kind::Arg)
        && parameters.next().is_none()
        && assignment.kind() == Kind::Ivasgn
        && assignment
            .rhs()
            .is_some_and(|value| value.kind() == Kind::Lvar)
}

fn has_same_name(node: Node<'_>, variable: Node<'_>) -> bool {
    let name = node.method_name().unwrap_or_default();
    let name = name.strip_suffix(['=', '?']).unwrap_or(name);
    variable
        .name()
        .and_then(|variable| variable.strip_prefix('@'))
        == Some(name)
}

/// Neither has `attr_reader`.
fn is_in_module_or_instance_eval(node: Node<'_>) -> bool {
    node.ancestors()
        .find_map(|around| match around.kind() {
            Kind::Class | Kind::Sclass => Some(false),
            Kind::Module => Some(true),
            kind if kind.is_any_block() => around.is_method("instance_eval").then_some(true),
            _ => None,
        })
        .unwrap_or(false)
}
