//! Adapted from RuboCop's `style/map_into_array.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value, Variable};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MapIntoArray", |config| {
        let methods = config.for_cop("Style/CollectionMethods");
        let methods = methods.get("PreferredMethods").and_then(Value::as_map);
        let map = methods.and_then(|methods| methods.get("map")?.as_str());
        Ok(MapIntoArray {
            map: map.unwrap_or("map").to_owned(),
        })
    })
}

struct MapIntoArray {
    /// What the project calls `map`.
    map: String,
}

/// A loop that only fills an array.
struct Loop<'a> {
    block: Node<'a>,
    /// The `array << element` in it.
    push: Node<'a>,
    array: Variable<'a>,
    /// The block of `[].tap { |array| ... }`, if the array is its parameter.
    tap: Option<Node<'a>>,
    /// What makes the array otherwise.
    assignment: Option<Node<'a>>,
}

impl Cop for MapIntoArray {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["each"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(found) = Loop::new(node, cx) else {
            return;
        };
        let map = &self.map;
        let message = format!("Use `{map}` instead of `each` to map elements into an array.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            if !is_value_used(node) {
                found.correct(map, fixer, cx);
            }
        });
    }
}

impl<'a> Loop<'a> {
    fn new(block: Node<'a>, cx: &Cx<'a>) -> Option<Self> {
        let push = push(block)?;
        let array = variable(push.receiver()?, cx)?;
        let tap = tap_of_empty_array(array.declaration());
        let body = tap.and_then(Node::body);
        let assignment = match body.is_some_and(|body| body.same_code(block)) {
            true => None,
            false => Some(assignment(block, array)?),
        };
        Some(Self {
            block,
            push,
            array,
            tap,
            assignment,
        })
    }

    fn correct(&self, map: &str, fixer: &mut Fixer, cx: &Cx<'a>) {
        let selector = self.block.send_node().and_then(Node::selector);
        let (Some(selector), Some(element)) = (selector, self.push.first_argument()) else {
            return;
        };
        let space = |side, newlines| Space {
            side,
            newlines,
            ..Space::default()
        };
        let before = |at: Span| with_surrounding_space(cx, at, space(Side::Left, true));
        let after = |at, newlines| with_surrounding_space(cx, at, space(Side::Right, newlines));
        fixer.replace(selector, map);
        if let Some(tap) = self.tap {
            fixer.remove(Span::new(tap.span().start, self.block.span().start));
            if let Some(end) = tap.loc(Part::End) {
                fixer.remove(before(end));
            }
        } else if let Some(assignment) = self.assignment {
            fixer.remove(after(after(assignment.span(), true), false));
        }

        let (push, name) = (self.push.span(), self.array.name());
        if element.kind() == Kind::Hash && !element.has_braces() {
            fixer.wrap(element, "{ ", " }");
        }
        fixer.remove(Span::new(push.start, element.span().start));
        fixer.remove(Span::new(element.span().end, push.end));

        let next = self.block.right_sibling();
        if let Some(next) = next.filter(|next| next.kind() == Kind::Lvar)
            && next.name() == Some(name)
        {
            fixer.remove(before(next.span()));
        }
        fixer.insert_before(self.block, format!("{name} = "));
    }
}

/// The `array << element` that is all of an `each` block.
fn push(block: Node<'_>) -> Option<Node<'_>> {
    let is_statement = |parent: Node<'_>| parent.is_any(&[Kind::Begin, Kind::Kwbegin, Kind::Block]);
    let each = block.send_node()?;
    let receiver = each.receiver()?;
    let push = block.body()?;
    let is_push = push.kind() == Kind::Send
        && matches!(push.method_name(), Some("<<" | "push" | "append"))
        && push.receiver()?.kind() == Kind::Lvar
        && block.parent().is_some_and(is_statement)
        && each.kind() == Kind::Send
        && !each.has_arguments()
        && receiver.kind() != Kind::SelfRef;
    let mut elements = push.arguments();
    let element = elements.next().filter(|_| is_push)?;
    let is_plain = match element.kind() {
        Kind::Splat | Kind::ForwardedRestarg | Kind::ForwardedArgs | Kind::BlockPass => false,
        Kind::Hash => {
            let mut pairs = element.children();
            let first = pairs.next();
            pairs.next().is_some() || first.is_none_or(|p| p.kind() != Kind::ForwardedKwrestarg)
        }
        _ => true,
    };
    (is_plain && elements.next().is_none()).then_some(push)
}

/// The variable that is read there.
fn variable<'a>(at: Node<'a>, cx: &Cx<'a>) -> Option<Variable<'a>> {
    let mut variables = cx.scopes().filter_map(|scope| scope.variable(at.name()?));
    variables.find(|variable| variable.references().any(|read| read.node().is(at)))
}

fn tap_of_empty_array(parameter: Node<'_>) -> Option<Node<'_>> {
    let arguments = parameter.parent()?;
    let block = arguments.parent()?;
    let tap = block.send_node().filter(|_| block.kind() == Kind::Block)?;
    let is_it = parameter.kind() == Kind::Arg
        && block.args()?.is(arguments)
        && arguments.children().count() == 1
        && tap.kind() == Kind::Send
        && tap.is_method("tap")
        && !tap.has_arguments()
        && is_empty_literal(tap.receiver()?);
    is_it.then_some(block)
}

/// Where the array is made, if all between that and the block is about something else.
fn assignment<'a>(block: Node<'a>, array: Variable<'a>) -> Option<Node<'a>> {
    let mut assigned = array
        .assignments()
        .rev()
        .map(|assignment| assignment.node());
    let assignment = assigned.find(|node| node.span().end < block.span().start)?;
    let makes_array = assignment.kind() == Kind::Lvasgn && is_empty_array(assignment.rhs()?);
    let is_beside = assignment.parent()?.is(block.parent()?);
    let all = assignment.span().to(block.span());
    let reads = array.references();
    let reads = reads.filter(|read| all.contains(read.node().span()));
    let writes = array.assignments();
    let writes = writes.filter(|write| all.contains(write.node().span()));
    (makes_array && is_beside && reads.count() == 1 && writes.count() == 1).then_some(assignment)
}

fn is_empty_literal(node: Node<'_>) -> bool {
    node.kind() == Kind::Array && node.first_child().is_none()
}

/// `[]`, `Array[]`, `Array.new`, `Array.new([])` and `Array([])`
fn is_empty_array(node: Node<'_>) -> bool {
    if node.kind() != Kind::Send {
        return is_empty_literal(node);
    }
    let on_array = node
        .receiver()
        .is_some_and(|on| on.is_global_const("Array"));
    let mut arguments = node.arguments();
    let first = arguments.next();
    let has_empty = first.is_some_and(is_empty_literal) && arguments.next().is_none();
    match node.method_name() {
        Some("[]") => on_array && first.is_none(),
        Some("new") => on_array && (first.is_none() || has_empty),
        Some("Array") => node.receiver().is_none() && has_empty,
        _ => false,
    }
}

/// `return_value_used?`, which takes the last statement of most code for its value.
fn is_value_used(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::Begin | Kind::Kwbegin => node.right_sibling().is_none() && is_value_used(parent),
        Kind::For | Kind::Ensure => false,
        Kind::Def | Kind::Defs => {
            let is_initialize = parent.kind() == Kind::Def && parent.name() == Some("initialize");
            !is_initialize && !parent.is_assignment_method()
        }
        kind if kind.is_any_block() => {
            let method = parent.send_node().and_then(Node::method_name);
            !matches!(method, Some("each" | "tap"))
        }
        _ => true,
    }
}
