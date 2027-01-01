//! Adapted from RuboCop's `metrics/abc_size.rb`, `metrics/utils/abc_size_calculator.rb` and
//! `metrics/utils/repeated_attribute_discount.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::method_complexity::{
    MethodLimit, SafeNavigations, is_other_block, report,
};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/AbcSize", |config| {
        let counts = config.get("CountRepeatedAttributes");
        Ok(AbcSize {
            limit: MethodLimit::new(config)?,
            counts_repeated: counts.is_some_and(Value::is_truthy),
        })
    })
}

struct AbcSize {
    limit: MethodLimit,
    /// Whether `a.b` counts each time.
    counts_repeated: bool,
}

impl Cop for AbcSize {
    fn interests(&self) -> Interests {
        MethodLimit::interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let max = self.limit.max;
        let mut calculator = Calculator::default();
        let may_exceed = |body| {
            calculator = self.calculate(body);
            calculator.size() > max
        };
        let Some((name, _)) = self.limit.method(node, may_exceed) else {
            return;
        };
        let size = calculator.size();
        let Calculator {
            assignments,
            branches,
            conditions,
            ..
        } = calculator;
        let message = format!(
            "Assignment Branch Condition size for `{name}` is too high. \
             [<{assignments}, {branches}, {conditions}> {}/{}]",
            four_digits(size),
            four_digits(max)
        );
        report(node, size, message, cx);
    }
}

impl AbcSize {
    fn calculate<'a>(&self, body: Node<'a>) -> Calculator<'a> {
        if self.counts_repeated
            && let Some(calculator) = in_any_order(body)
        {
            return calculator;
        }
        let mut calculator = Calculator {
            attributes: (!self.counts_repeated).then(Attributes::new),
            ..Calculator::default()
        };
        calculator.visit(body);
        calculator
    }
}

/// The quick way, if there is nothing that counts less when it is repeated.
fn in_any_order(body: Node<'_>) -> Option<Calculator<'_>> {
    let mut calculator = Calculator::default();
    for node in body.each_node() {
        if node.kind() == Kind::Csend && node.receiver().is_some_and(|on| on.kind() == Kind::Lvar) {
            return None;
        }
        calculator.count(node);
    }
    Some(calculator)
}

/// Ruby's `%.4g`, for a value with two decimals. Ruby rounds a tie like 173.35 to the even
/// digit, whatever the float nearest to it is, and leaves a zero in some that it rounds
/// down.
fn four_digits(value: f64) -> String {
    let hundredths = (value * 100.0).round() as u64;
    if (10_000..100_000).contains(&hundredths) && hundredths % 10 == 5 {
        let tenths = (hundredths / 10).next_multiple_of(2);
        let keeps_zero = hundredths % 100 == 5 && (12_805..=51_105).contains(&hundredths);
        return match (tenths / 10, tenths % 10) {
            (whole, 0) if !keeps_zero => whole.to_string(),
            (whole, tenth) => format!("{whole}.{tenth}"),
        };
    }
    let exponent = format!("{value:.3e}");
    let (digits, exponent) = exponent.split_once('e').unwrap_or((&exponent, "0"));
    let exponent: i32 = exponent.parse().unwrap_or_default();
    let trimmed = |digits: &str| match digits.contains('.') {
        true => digits
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned(),
        false => digits.to_owned(),
    };
    if !(-4..4).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trimmed(digits), exponent.abs());
    }
    trimmed(&format!("{value:.*}", (3 - exponent) as usize))
}

#[derive(Default)]
struct Calculator<'a> {
    assignments: u32,
    branches: u32,
    conditions: u32,
    navigations: SafeNavigations<'a>,
    /// `None` if they count each time.
    attributes: Option<Attributes<'a>>,
}

impl<'a> Calculator<'a> {
    fn size(&self) -> f64 {
        let square = |count: u32| f64::from(count) * f64::from(count);
        let sum = square(self.assignments) + square(self.branches) + square(self.conditions);
        (sum.sqrt() * 100.0).round() / 100.0
    }

    /// Children first, which decides what comes first of two that are the same.
    fn visit(&mut self, node: Node<'a>) {
        for child in node.children() {
            self.visit(child);
        }
        if let Some(attributes) = &mut self.attributes {
            attributes.update(node);
        }
        self.count(node);
    }

    fn count(&mut self, node: Node<'a>) {
        use Kind::*;
        // In RuboCop's words, those that will be miscounted otherwise: an attribute, and
        // a value that is a call.
        let miscounted = |node: &Node<'_>| {
            matches!(node.kind(), Send | Csend | Super | Zsuper | Yield | Defined)
                && !node.is_setter_method()
        };
        let kind = node.kind();
        match kind {
            Send | Csend => {
                self.assignments += u32::from(node.is_setter_method());
                return self.count_call(node);
            }
            Yield => return self.count_call(node),
            Masgn => {
                let targets = node.assignments();
                self.assignments += targets.iter().filter(|n| miscounted(n)).count() as u32;
            }
            OpAsgn | OrAsgn | AndAsgn => {
                self.assignments += node.children().filter(miscounted).count() as u32;
            }
            For | Ivasgn | Cvasgn | Gvasgn | Casgn => self.assignments += 1,
            Lvasgn => {
                self.navigations.forget(node);
                self.assignments += u32::from(is_capturing(node));
            }
            Arg | Optarg | Restarg | Kwarg | Kwoptarg | Kwrestarg | Blockarg | Shadowarg => {
                self.assignments += u32::from(is_capturing(node));
            }
            _ => {}
        }
        if is_condition(kind) && !is_other_block(node) {
            let has_else = kind == If && node.loc_is(Part::Else, "else");
            self.conditions += 1 + u32::from(has_else);
        }
    }

    fn count_call(&mut self, node: Node<'a>) {
        let attributes = self.attributes.as_mut();
        if attributes.is_some_and(|attributes| attributes.is_repeated(node)) {
            return;
        }
        if node.is_comparison_method() {
            self.conditions += 1;
            return;
        }
        self.branches += 1;
        if node.kind() == Kind::Csend && !self.navigations.is_repeated(node) {
            self.conditions += 1;
        }
    }
}

fn is_capturing(node: Node<'_>) -> bool {
    node.name().is_some_and(|name| !name.starts_with('_'))
}

fn is_condition(kind: Kind) -> bool {
    use Kind::*;
    matches!(
        kind,
        If | While
            | Until
            | For
            | Block
            | BlockPass
            | Rescue
            | When
            | InPattern
            | And
            | Or
            | OrAsgn
            | AndAsgn
    )
}

/// What an attribute is called on, or its name.
#[derive(Clone, Copy)]
enum Key<'a> {
    Variable(Kind, Option<&'a str>),
    Constant(Node<'a>),
    Method(&'a str),
}

impl Key<'_> {
    fn is_same(self, other: Key<'_>) -> bool {
        match (self, other) {
            (Key::Variable(kind, name), Key::Variable(other_kind, other_name)) => {
                (kind, name) == (other_kind, other_name)
            }
            (Key::Constant(one), Key::Constant(other)) => one.same_code(other),
            (Key::Method(one), Key::Method(other)) => one == other,
            _ => false,
        }
    }
}

/// The calls of `a.b.c` seen so far, as a tree: what each is called on comes above it.
struct Attributes<'a>(Vec<Vec<(Key<'a>, usize)>>);

/// Those of constants and variables.
const ROOTS: usize = 0;
/// Those called on `self`, written or not.
const ON_SELF: usize = 1;

impl<'a> Attributes<'a> {
    fn new() -> Self {
        Self(vec![Vec::new(), Vec::new()])
    }

    fn get(&self, calls: usize, key: Key<'a>) -> Option<usize> {
        let known = self.0[calls].iter().find(|(known, _)| known.is_same(key));
        known.map(|(_, calls)| *calls)
    }

    /// The calls known to be made on a node, which is `None` for an implicit `self`.
    /// Adds what is missing if `adds`, and says so in the second value.
    fn find(&mut self, node: Option<Node<'a>>, adds: bool) -> Option<(usize, bool)> {
        use Kind::*;
        let Some(node) = node else {
            return Some((ON_SELF, false));
        };
        let (calls, key, mut is_new) = match node.kind() {
            Send | Csend if !node.has_arguments() => {
                let (calls, is_new) = self.find(node.receiver(), adds)?;
                (calls, Key::Method(node.method_name()?), is_new)
            }
            SelfRef => return Some((ON_SELF, false)),
            Lvar | Ivar | Cvar | Gvar => (ROOTS, Key::Variable(node.kind(), node.name()), false),
            Const => (ROOTS, Key::Constant(node), false),
            _ => return None,
        };
        let found = match self.get(calls, key) {
            Some(found) => found,
            None if adds => {
                is_new = true;
                self.0.push(Vec::new());
                let added = self.0.len() - 1;
                self.0[calls].push((key, added));
                added
            }
            None => return None,
        };
        Some((found, is_new))
    }

    /// `discount_repeated_attribute?`
    fn is_repeated(&mut self, call: Node<'a>) -> bool {
        call.kind().is_call()
            && !call.has_arguments()
            && self
                .find(Some(call), true)
                .is_some_and(|(_, is_new)| !is_new)
    }

    /// An assignment means that a call may give something else from now on.
    fn update(&mut self, node: Node<'a>) {
        use Kind::*;
        let variable = match node.kind() {
            Lvasgn => Some(Lvar),
            Ivasgn => Some(Ivar),
            Cvasgn => Some(Cvar),
            Gvasgn => Some(Gvar),
            _ => None,
        };
        if let Some(kind) = variable {
            if let Some(calls) = self.get(ROOTS, Key::Variable(kind, node.name())) {
                self.0[calls].clear();
            }
            return;
        }
        let (receiver, method) = match node.kind() {
            OpAsgn | OrAsgn | AndAsgn => match node.lhs() {
                Some(target) if target.kind().is_call() => {
                    (target.receiver(), target.method_name())
                }
                // RuboCop takes the constant for a method.
                Some(target) if target.kind() == Casgn => (target.namespace(), target.name()),
                _ => return,
            },
            Send | Csend if node.is_setter_method() => {
                let name = node.method_name();
                (node.receiver(), name.map(|name| &name[..name.len() - 1]))
            }
            _ => return,
        };
        let (Some((calls, _)), Some(method)) = (self.find(receiver, false), method) else {
            return;
        };
        self.0[calls].retain(|(key, _)| !key.is_same(Key::Method(method)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from Ruby 3.4.
    #[test]
    fn numbers_have_four_digits() {
        for (value, expected) in [
            (17.0, "17"),
            (17.03, "17.03"),
            (117.26, "117.3"),
            (173.35, "173.4"),
            (104.45, "104.4"),
            (127.05, "127"),
            (128.05, "128.0"),
            (191.95, "192"),
            (511.05, "511.0"),
            (512.05, "512"),
            (999.95, "1000"),
            (0.5, "0.5"),
            (1000.0, "1000"),
            (9999.9, "1e+04"),
            (12345.0, "1.234e+04"),
            (0.0, "0"),
        ] {
            assert_eq!(four_digits(value), expected);
        }
    }
}
