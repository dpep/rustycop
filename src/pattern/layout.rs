//! Reading a node by what its type says is in each place, instead of walking
//! its children by position. What is cheapest to refuse a node for comes first.

use super::compile::{Item, Step, Test};
use super::kinds::KindSet;
use super::parse::Literal;
use crate::tree::{Node, Shape};

/// What a glance at a node, its first child, that one's first child and so on
/// says against a match. Most nodes that are tried fail here, so this looks at
/// what is cheapest to find and leaves the rest to the matcher.
#[derive(Clone, Debug, Default)]
pub(super) struct Gate {
    kinds: KindSet,
    /// Presence bits that decide something, and what they have to be.
    decisive: u8,
    present: u8,
    /// What the name has to be, if only symbols will do. Empty if not.
    names: Vec<Box<str>>,
    /// For the first child, where there has to be one.
    first: Option<Box<Gate>>,
    /// For the first argument or element, where there has to be one.
    argument: Option<Box<Gate>>,
}

impl Gate {
    fn of_kinds(kinds: KindSet) -> Self {
        Self {
            kinds,
            ..Self::default()
        }
    }

    pub(super) fn admits(&self, mut node: Node<'_>) -> bool {
        let mut gate = self;
        loop {
            if !gate.kinds.contains(node.kind())
                || node.optionals() & gate.decisive != gate.present
                || !gate.names.is_empty() && !gate.names.iter().any(|name| node.is_named(name))
            {
                return false;
            }
            if let Some(argument) = &gate.argument {
                let before = node.optionals().count_ones() as usize;
                match node.children().nth(before) {
                    Some(child) if argument.admits(child) => {}
                    _ => return false,
                }
            }
            let Some(next) = &gate.first else {
                return true;
            };
            let Some(child) = node.first_child() else {
                return false;
            };
            (gate, node) = (next, child);
        }
    }
}

/// How a sequence reads the types its gate admits, which have one shape.
#[derive(Debug)]
pub(super) struct Layout {
    gate: Gate,
    /// The item that the gate's names are from.
    pub(super) name: Option<usize>,
    pub(super) then: Then,
}

#[derive(Debug)]
pub(super) enum Then {
    /// Each item matches what is in one place.
    Places {
        places: Vec<(Place, usize)>,
        /// Whether children may be left over.
        open: bool,
    },
    /// Repetitions and the like: the items go through the children.
    Items,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Place {
    /// The next child node.
    Child,
    /// The next child node if this presence bit is on, and `nil` if not.
    Optional(u8),
    /// The name or value.
    Data,
}

impl Layout {
    /// One for each shape, and together for all of `kinds`.
    pub(super) fn of(kinds: KindSet, items: &[Item], is_linear: bool) -> Vec<Self> {
        let mut shapes: Vec<(&[Shape], KindSet)> = Vec::new();
        for kind in kinds.iter() {
            let kinds = KindSet::of(&[kind]);
            match shapes.iter_mut().find(|(shape, _)| *shape == kind.shape()) {
                Some((_, known)) => *known = known.or(kinds),
                None => shapes.push((kind.shape(), kinds)),
            }
        }
        let layout = |(shape, kinds)| Self::for_shape(shape, kinds, items, is_linear);
        shapes.into_iter().map(layout).collect()
    }

    /// The layout for a node that may match.
    pub(super) fn admitting<'l>(layouts: &'l [Self], node: Node<'_>) -> Option<&'l Self> {
        layouts.iter().find(|layout| layout.gate.admits(node))
    }

    fn for_shape(mut shape: &[Shape], kinds: KindSet, items: &[Item], is_linear: bool) -> Self {
        let mut layout = Self {
            gate: Gate::of_kinds(kinds),
            name: None,
            then: Then::Items,
        };
        let mut places = Vec::new();
        let mut optional = 0;
        let mut open = false;
        let mut is_first = true;
        // Found by counting what is present before it.
        let mut is_argument_next = !shape.contains(&Shape::One);
        for (i, item) in items.iter().enumerate() {
            let Step::One(test) = &item.step else {
                open = true;
                break;
            };
            let place = match shape.first() {
                Some(Shape::One) => Place::Child,
                Some(Shape::Opt) => {
                    let bit = 1 << optional;
                    optional += 1;
                    if let Some(present) = test.wants_node() {
                        layout.gate.decisive |= bit;
                        if present {
                            layout.gate.present |= bit;
                        }
                    }
                    Place::Optional(bit)
                }
                // Nothing follows it in the shape: each item takes a child.
                Some(Shape::Rest) if shape.len() == 1 => Place::Child,
                Some(Shape::Name) => {
                    if let Some(names) = test.names() {
                        layout.gate.names = names;
                        layout.name = Some(i);
                    }
                    Place::Data
                }
                Some(Shape::Value | Shape::Count | Shape::NameOrNil) => Place::Data,
                // What is in which place depends on the node.
                Some(Shape::Rest | Shape::NameIfAny | Shape::Letters) | None => return layout,
            };
            // Whether it takes a child, if that is certain.
            let takes = match place {
                Place::Child => Some(true),
                Place::Optional(bit) if layout.gate.decisive & bit != 0 => {
                    Some(layout.gate.present & bit != 0)
                }
                Place::Optional(_) => None,
                Place::Data => Some(false),
            };
            if is_first && takes == Some(true) {
                layout.gate.first = test.gate().map(Box::new);
            }
            if shape[0] == Shape::Rest && std::mem::take(&mut is_argument_next) && !is_first {
                layout.gate.argument = test.gate().map(Box::new);
            }
            is_first &= takes == Some(false);
            if shape[0] != Shape::Rest {
                shape = &shape[1..];
            }
            let is_settled = matches!((place, test), (Place::Optional(_), Test::Nil));
            if layout.name != Some(i) && !is_settled {
                places.push((place, i));
            }
        }
        // Without a `...`, the items have to cover the whole shape.
        let covers = shape.iter().all(|shape| *shape == Shape::Rest);
        if is_linear && (open || covers) {
            layout.then = Then::Places { places, open };
        }
        layout
    }
}

impl Test {
    /// Whether the place has to hold a node, or can't. `None` if it may.
    fn wants_node(&self) -> Option<bool> {
        match self {
            Test::Nil => Some(false),
            Test::Not(test) if matches!(**test, Test::Nil) => Some(true),
            Test::Capture(_, test) => test.wants_node(),
            test if test.needs_node() => Some(true),
            _ => None,
        }
    }

    /// What a node has to pass, if the test says.
    pub(super) fn gate(&self) -> Option<Gate> {
        match self {
            Test::Kinds(kinds) => Some(Gate::of_kinds(*kinds)),
            Test::Capture(_, test) => test.gate(),
            Test::Sequence(sequence) => match (&sequence.layouts[..], &sequence.head) {
                ([layout], _) => Some(layout.gate.clone()),
                (_, Some(Test::Kinds(kinds))) => Some(Gate::of_kinds(*kinds)),
                _ => None,
            },
            Test::All(tests) => tests.iter().find_map(Test::gate),
            Test::Any(tests) => {
                let kinds = tests.iter().map(|test| Some(test.gate()?.kinds));
                let kinds = kinds.reduce(|a, b| Some(a?.or(b?))).flatten();
                kinds.map(Gate::of_kinds)
            }
            _ => None,
        }
    }

    /// The symbols that match, if nothing else does.
    pub(super) fn names(&self) -> Option<Vec<Box<str>>> {
        let symbol = |literal: &Literal| match literal {
            Literal::Symbol(name) => Some(name.clone()),
            _ => None,
        };
        match self {
            Test::Literal(literal) => Some(vec![symbol(literal)?]),
            Test::OneOf(literals) => literals.iter().map(symbol).collect(),
            Test::Capture(_, test) => test.names(),
            _ => None,
        }
    }
}
