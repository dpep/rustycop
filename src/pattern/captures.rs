//! What a pattern captured, as the types a cop asks for.

use crate::tree::{Literal, Node, Slot};

#[derive(Clone, Debug)]
pub enum Capture<'a> {
    One(Slot<'a>),
    /// Of `$...`, `$<...>`, or something repeated.
    Many(Vec<Capture<'a>>),
}

/// One capture.
pub trait FromCapture<'a>: Sized {
    /// What it is called in an error.
    const WHAT: &'static str;

    /// `None` when something else was captured.
    fn from_capture(capture: Capture<'a>) -> Option<Self>;
}

impl<'a> FromCapture<'a> for Node<'a> {
    const WHAT: &'static str = "a Node";

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::One(Slot::Node(node)) => Some(node),
            _ => None,
        }
    }
}

/// A symbol's name or a string's contents.
impl<'a> FromCapture<'a> for &'a str {
    const WHAT: &'static str = "a &str";

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::One(Slot::Name(text) | Slot::Value(Literal::Str(text))) => Some(text),
            _ => None,
        }
    }
}

impl<'a> FromCapture<'a> for i64 {
    const WHAT: &'static str = "an i64";

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::One(Slot::Value(Literal::Int(number))) => Some(number),
            _ => None,
        }
    }
}

impl<'a> FromCapture<'a> for Literal<'a> {
    const WHAT: &'static str = "a Literal";

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::One(Slot::Value(value)) => Some(value),
            _ => None,
        }
    }
}

impl<'a> FromCapture<'a> for Slot<'a> {
    const WHAT: &'static str = "a Slot";

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::One(slot) => Some(slot),
            Capture::Many(_) => None,
        }
    }
}

/// `None` for a missing child.
impl<'a, T: FromCapture<'a>> FromCapture<'a> for Option<T> {
    const WHAT: &'static str = T::WHAT;

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::One(Slot::Nil) => Some(None),
            other => T::from_capture(other).map(Some),
        }
    }
}

impl<'a, T: FromCapture<'a>> FromCapture<'a> for Vec<T> {
    const WHAT: &'static str = "a Vec";

    fn from_capture(capture: Capture<'a>) -> Option<Self> {
        match capture {
            Capture::Many(captures) => captures.into_iter().map(T::from_capture).collect(),
            Capture::One(_) => None,
        }
    }
}

/// All captures of a pattern: one type, or a tuple of them.
pub trait FromCaptures<'a>: Sized {
    const COUNT: usize;

    /// # Errors
    /// When a capture is not what its type says.
    fn from_captures(captures: Vec<Capture<'a>>) -> Result<Self, String>;
}

fn convert<'a, T: FromCapture<'a>>(number: usize, capture: Capture<'a>) -> Result<T, String> {
    let what = match &capture {
        Capture::One(Slot::Nil) => "nil".to_owned(),
        Capture::One(Slot::Node(node)) => format!("a `{}` node", node.kind().name()),
        Capture::One(Slot::Name(name)) => format!("the symbol `{name}`"),
        Capture::One(Slot::Value(value)) => format!("{value:?}"),
        Capture::Many(_) => "a list".to_owned(),
    };
    let wrong = || format!("capture {number} is {what}, not {}", T::WHAT);
    T::from_capture(capture).ok_or_else(wrong)
}

impl<'a, T: FromCapture<'a>> FromCaptures<'a> for T {
    const COUNT: usize = 1;

    fn from_captures(mut captures: Vec<Capture<'a>>) -> Result<Self, String> {
        convert(1, captures.remove(0))
    }
}

macro_rules! tuples {
    ($($count:literal [$($type:ident)*])*) => {$(
        impl<'a, $($type: FromCapture<'a>),*> FromCaptures<'a> for ($($type,)*) {
            const COUNT: usize = $count;

            fn from_captures(captures: Vec<Capture<'a>>) -> Result<Self, String> {
                let mut captures = captures.into_iter().zip(1..);
                let mut next = || captures.next().expect("as many as the pattern has");
                Ok(($({
                    let (capture, number) = next();
                    convert::<$type>(number, capture)?
                },)*))
            }
        }
    )*};
}

tuples! {
    2 [A B]
    3 [A B C]
    4 [A B C D]
    5 [A B C D E]
    6 [A B C D E F]
}
