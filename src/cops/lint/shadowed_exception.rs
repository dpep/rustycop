//! Adapted from RuboCop's `lint/shadowed_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::cmp::Ordering;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ShadowedException", |_| Ok(ShadowedException))
}

struct ShadowedException;

/// Ruby's own exceptions since 2.5, and what each derives from.
const CLASSES: [(&str, &str); 39] = [
    ("ArgumentError", "StandardError"),
    ("ClosedQueueError", "StopIteration"),
    ("EOFError", "IOError"),
    ("EncodingError", "StandardError"),
    ("Encoding::CompatibilityError", "EncodingError"),
    ("Encoding::ConverterNotFoundError", "EncodingError"),
    ("Encoding::InvalidByteSequenceError", "EncodingError"),
    ("Encoding::UndefinedConversionError", "EncodingError"),
    ("Exception", ""),
    ("FiberError", "StandardError"),
    ("FloatDomainError", "RangeError"),
    ("FrozenError", "RuntimeError"),
    ("IOError", "StandardError"),
    ("IndexError", "StandardError"),
    ("Interrupt", "SignalException"),
    ("KeyError", "IndexError"),
    ("LoadError", "ScriptError"),
    ("LocalJumpError", "StandardError"),
    ("Math::DomainError", "StandardError"),
    ("NameError", "StandardError"),
    ("NoMemoryError", "Exception"),
    ("NoMethodError", "NameError"),
    ("NotImplementedError", "ScriptError"),
    ("RangeError", "StandardError"),
    ("RegexpError", "StandardError"),
    ("RuntimeError", "StandardError"),
    ("ScriptError", "Exception"),
    ("SecurityError", "Exception"),
    ("SignalException", "Exception"),
    ("StandardError", "Exception"),
    ("StopIteration", "IndexError"),
    ("SyntaxError", "ScriptError"),
    ("SystemCallError", "StandardError"),
    ("SystemExit", "Exception"),
    ("SystemStackError", "Exception"),
    ("ThreadError", "StandardError"),
    ("TypeError", "StandardError"),
    ("UncaughtThrowError", "ArgumentError"),
    ("ZeroDivisionError", "StandardError"),
];

/// Those of `Errno` that every platform has. None shadows another.
const ERRNOS: [&str; 30] = [
    "EACCES",
    "EADDRINUSE",
    "EADDRNOTAVAIL",
    "EAGAIN",
    "EBADF",
    "EBUSY",
    "ECHILD",
    "ECONNABORTED",
    "ECONNREFUSED",
    "ECONNRESET",
    "EEXIST",
    "EHOSTUNREACH",
    "EINTR",
    "EINVAL",
    "EIO",
    "EISDIR",
    "ENAMETOOLONG",
    "ENETUNREACH",
    "ENOENT",
    "ENOEXEC",
    "ENOSPC",
    "ENOTCONN",
    "ENOTDIR",
    "ENOTEMPTY",
    "EPERM",
    "EPIPE",
    "EROFS",
    "ESRCH",
    "ETIMEDOUT",
    "EXDEV",
];

#[derive(Clone, Copy, PartialEq)]
enum Exception<'a> {
    /// No constant.
    Nil,
    Known(&'a str),
    /// RuboCop has it only if something loaded it.
    Unknown,
}
use Exception::{Known, Nil, Unknown};

/// The answer depends on what RuboCop has loaded.
struct Unsure;

impl Cop for ShadowedException {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Rescue])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut rescues = node.resbody_branches();
        if rescues
            .next()
            .is_none_or(|first| is_rescue_modifier(cx, first))
        {
            return;
        }
        let groups: Vec<Vec<_>> = node.resbody_branches().map(exceptions).collect();
        match shadowing(&groups) {
            Ok(None) => {}
            Ok(Some(index)) => {
                if let Some(rescue) = node.resbody_branches().nth(index) {
                    cx.offense(rescue, "Do not shadow rescued Exceptions.");
                }
            }
            Err(Unsure) => cx.hand_over("an exception that isn't Ruby's own"),
        }
    }
}

/// The first `rescue` that shadows one.
fn shadowing(groups: &[Vec<Exception<'_>>]) -> Result<Option<usize>, Unsure> {
    let mut found = None;
    for (index, group) in groups.iter().enumerate() {
        if has_several_levels(group)? {
            found = found.or(Some(index));
        }
    }
    for (index, pair) in groups.windows(2).enumerate() {
        if !is_sorted(&pair[0], &pair[1])? {
            found = found.or(Some(index));
        }
    }
    Ok(found)
}

/// `contains_multiple_levels_of_exceptions?`
fn has_several_levels(group: &[Exception<'_>]) -> Result<bool, Unsure> {
    if group.len() > 1 && group.contains(&Known("Exception")) {
        return Ok(true);
    }
    for (index, one) in group.iter().enumerate() {
        for other in &group[index + 1..] {
            let is_errno =
                |one: &Exception<'_>| matches!(one, Known(name) if name.starts_with("Errno::"));
            if !(is_errno(one) && is_errno(other)) && compare(*one, *other)?.is_some() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the second comes after the first, or has nothing to do with it.
fn is_sorted(first: &[Exception<'_>], second: &[Exception<'_>]) -> Result<bool, Unsure> {
    let all = Known("Exception");
    let is_none = |group: &[Exception<'_>]| group.iter().all(|one| *one == Nil);
    if first.contains(&all) {
        return Ok(false);
    }
    if second.contains(&all) || is_none(first) || is_none(second) {
        return Ok(true);
    }
    for (one, other) in first.iter().zip(second) {
        // Whatever it is, it isn't above Ruby's `StandardError`.
        if let (Unknown, Known("StandardError")) = (one, other) {
            return Ok(true);
        }
        match (one, other) {
            (Nil, Nil) => {}
            _ => match compare(*one, *other)? {
                Some(Ordering::Equal) => {}
                order => return Ok(order != Some(Ordering::Greater)),
            },
        }
    }
    Ok(first.len() <= second.len())
}

/// Ruby's `<=>` of two classes.
fn compare(one: Exception<'_>, other: Exception<'_>) -> Result<Option<Ordering>, Unsure> {
    match (one, other) {
        (Nil, _) | (_, Nil) => Ok(None),
        (Known(one), Known(other)) => Ok(if one == other {
            Some(Ordering::Equal)
        } else if derives(one, other) {
            Some(Ordering::Less)
        } else if derives(other, one) {
            Some(Ordering::Greater)
        } else {
            None
        }),
        _ => Err(Unsure),
    }
}

fn derives(mut name: &str, from: &str) -> bool {
    while let Some(parent) = parent(name) {
        if parent == from {
            return true;
        }
        name = parent;
    }
    false
}

fn parent(name: &str) -> Option<&'static str> {
    if name.starts_with("Errno::") {
        return Some("SystemCallError");
    }
    let class = CLASSES.iter().find(|(known, _)| *known == name);
    class.map(|(_, parent)| *parent)
}

fn exceptions(rescue: Node<'_>) -> Vec<Exception<'_>> {
    let named: Vec<_> = rescue.exceptions().map(exception).collect();
    match named.is_empty() {
        true => vec![Known("StandardError")],
        false => named,
    }
}

fn exception(node: Node<'_>) -> Exception<'_> {
    let name = node.source();
    let name = name.strip_prefix("::").unwrap_or(name);
    let is_const = |part: &str| part.starts_with(char::is_uppercase);
    if node.kind() != Kind::Const || !name.split("::").all(is_const) {
        return Nil;
    }
    let errno = name.strip_prefix("Errno::");
    match errno.is_some_and(|name| ERRNOS.contains(&name))
        || parent(name).is_some() && errno.is_none()
    {
        true => Known(name),
        false => Unknown,
    }
}
