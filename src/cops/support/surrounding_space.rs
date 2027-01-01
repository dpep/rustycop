//! Space inside brackets and the like: RuboCop's `SurroundingSpace` and its
//! `SpaceCorrector`.

use super::ignored_node::{ignore_node, is_ignored_node};
use super::util::is_space;
use crate::plugin::{Cx, Fixer, Node, Span};

const BLANK: [char; 2] = [' ', '\t'];

/// What a cop says about the space inside two delimiters.
#[derive(Clone, Copy)]
pub struct SurroundingSpace {
    /// The end of each message, such as `inside array brackets`.
    pub place: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct Delimiters {
    pub left: Span,
    pub right: Span,
}

impl SurroundingSpace {
    /// `no_space_offenses`. A side that is `ok` may have space.
    pub fn no_space_offenses<'a>(
        self,
        node: Node<'a>,
        at: Delimiters,
        (start_ok, end_ok): (bool, bool),
        cx: &mut Cx<'a>,
    ) {
        if !start_ok && has_blank_after(cx, at.left) {
            let space = blank_after(cx, at.left);
            self.avoid_space(node, space, |fixer, cx| remove_space(fixer, at, cx), cx);
        }
        if !end_ok && has_blank_before(cx, at.right) {
            let space = blank_before(cx, at.right);
            self.avoid_space(node, space, |fixer, cx| remove_space(fixer, at, cx), cx);
        }
    }

    /// `space_offenses`. A side that is `ok` needs no space.
    pub fn space_offenses<'a>(
        self,
        node: Node<'a>,
        at: Delimiters,
        (start_ok, end_ok): (bool, bool),
        cx: &mut Cx<'a>,
    ) {
        if !start_ok && !has_blank_after(cx, at.left) {
            self.want_space(node, at.left, |fixer, cx| add_space(fixer, at, cx), cx);
        }
        if !end_ok && !has_blank_before(cx, at.right) {
            self.want_space(node, at.right, |fixer, cx| add_space(fixer, at, cx), cx);
        }
    }

    /// `empty_offenses`, for delimiters with nothing but space between them.
    pub fn empty_offenses(self, wants_space: bool, at: Delimiters, cx: &mut Cx<'_>) {
        let between = Span::new(at.left.end, at.right.start);
        let wanted = if wants_space { " " } else { "" };
        if cx.text(between) == wanted {
            return;
        }
        let place = self.place.replacen("inside", "inside empty", 1);
        let message = match wants_space {
            true => format!("Use one space {place}."),
            false => format!("Do not use space {place}."),
        };
        cx.offense_with_fix(at.left.to(at.right), message, |fixer, _| {
            fixer.remove(between);
            if wants_space {
                fixer.insert_after(at.left, " ");
            }
        });
    }

    pub fn avoid_space<'a>(
        self,
        node: Node<'a>,
        space: Span,
        fix: impl FnOnce(&mut Fixer, &Cx<'a>),
        cx: &mut Cx<'a>,
    ) {
        report(
            node,
            space,
            format!("Do not use space {}.", self.place),
            fix,
            cx,
        );
    }

    pub fn want_space<'a>(
        self,
        node: Node<'a>,
        delimiter: Span,
        fix: impl FnOnce(&mut Fixer, &Cx<'a>),
        cx: &mut Cx<'a>,
    ) {
        report(
            node,
            delimiter,
            format!("Use space {}.", self.place),
            fix,
            cx,
        );
    }
}

/// The first offense of a node has the fix for both of its sides.
fn report<'a>(
    node: Node<'a>,
    at: Span,
    message: String,
    fix: impl FnOnce(&mut Fixer, &Cx<'a>),
    cx: &mut Cx<'a>,
) {
    cx.offense_with_fix(at, message, |fixer, cx| {
        if !is_ignored_node(cx, node) {
            fix(fixer, cx);
            ignore_node(cx, node);
        }
    });
}

fn remove_space(fixer: &mut Fixer, at: Delimiters, cx: &Cx<'_>) {
    if has_space_after(cx, at.left) {
        fixer.remove(blank_after(cx, at.left));
    }
    if has_space_before(cx, at.right) {
        fixer.remove(blank_before(cx, at.right));
    }
}

fn add_space(fixer: &mut Fixer, at: Delimiters, cx: &Cx<'_>) {
    if !has_space_after(cx, at.left) {
        fixer.insert_after(at.left, " ");
    }
    if !has_space_before(cx, at.right) {
        fixer.insert_before(at.right, " ");
    }
}

fn after<'a>(cx: &Cx<'a>, at: Span) -> &'a str {
    &cx.source().text()[at.end as usize..]
}

fn before<'a>(cx: &Cx<'a>, at: Span) -> &'a str {
    &cx.source().text()[..at.start as usize]
}

/// `space_after?`, which a newline is as well.
pub fn has_space_after(cx: &Cx<'_>, at: Span) -> bool {
    after(cx, at).starts_with(is_space)
}

/// `space_before?`
pub fn has_space_before(cx: &Cx<'_>, at: Span) -> bool {
    before(cx, at).ends_with(is_space)
}

fn has_blank_after(cx: &Cx<'_>, at: Span) -> bool {
    after(cx, at).starts_with(BLANK)
}

fn has_blank_before(cx: &Cx<'_>, at: Span) -> bool {
    before(cx, at).ends_with(BLANK)
}

/// `side_space_range`: the spaces and tabs that follow, which may be none.
pub fn blank_after(cx: &Cx<'_>, at: Span) -> Span {
    let text = after(cx, at);
    let size = text.len() - text.trim_start_matches(BLANK).len();
    Span::new(at.end, at.end + size as u32)
}

/// The same for what comes before.
pub fn blank_before(cx: &Cx<'_>, at: Span) -> Span {
    let text = before(cx, at);
    Span::new(text.trim_end_matches(BLANK).len() as u32, at.start)
}
