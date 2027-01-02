//! Adapted from RuboCop's `style/sample.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Sample", |_config| Ok(Sample))
}

struct Sample;

/// How many elements are taken from the shuffled array.
enum Size {
    One,
    Many(i64),
    Unknown,
}

impl Cop for Sample {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["first", "last", "[]", "at", "slice"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let shuffle = node.receiver().filter(|it| it.kind().is_call());
        let Some(shuffle) = shuffle.filter(|it| it.is_method("shuffle")) else {
            return;
        };
        let size = match node.method_name() {
            Some("first" | "last") => node.first_argument().map(|it| it.source().to_owned()),
            method => match (size(node), method) {
                (Size::Unknown, _) => return,
                // RuboCop forgets the size that `at` is given.
                (Size::One, _) | (_, Some("at")) => None,
                (Size::Many(size), _) => Some(size.to_string()),
            },
        };
        let Some(selector) = shuffle.selector() else {
            return;
        };
        let generator = shuffle.first_argument().map(|it| it.source().to_owned());
        let has_generator = generator.is_some();
        let arguments: Vec<String> = size.into_iter().chain(generator).collect();
        let better = match arguments.is_empty() {
            true => "sample".to_owned(),
            false => format!("sample({})", arguments.join(", ")),
        };
        let at = selector.to(node.span());
        let message = format!("Use `{better}` instead of `{}`.", cx.text(at));
        match has_generator {
            true => cx.offense(at, message),
            false => cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, better)),
        }
    }
}

/// `sample_size`
fn size(node: Node<'_>) -> Size {
    let arguments: Vec<Node<'_>> = node.arguments().collect();
    match arguments[..] {
        [range] if range.is_any(&[Kind::Irange, Kind::Erange]) => {
            let starts_at_zero = range.range_begin().is_none_or(|it| int(it) == Some(0));
            let last = range.range_end().and_then(int);
            let Some(last) = last.filter(|last| starts_at_zero && *last >= 0) else {
                return Size::Unknown;
            };
            let is_inclusive = range.kind() == Kind::Irange;
            Size::Many(last.saturating_add(i64::from(is_inclusive)))
        }
        [index] if matches!(int(index), Some(0 | -1)) => Size::One,
        [_] => Size::Unknown,
        [first, count] if int(first) == Some(0) => int(count).map_or(Size::Unknown, Size::Many),
        [_, _] => Size::Unknown,
        _ => Size::One,
    }
}

fn int(node: Node<'_>) -> Option<i64> {
    match node.value() {
        Some(Literal::Int(number)) => Some(number),
        _ => None,
    }
}
