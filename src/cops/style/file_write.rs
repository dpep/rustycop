//! Adapted from RuboCop's `style/file_write.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::file_open::{called_on_opened, file_open, passes_method};
use crate::cops::support::heredoc;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FileWrite", |_| Ok(FileWrite))
}

struct FileWrite;

impl Cop for FileWrite {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["File"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(write) = Write::of(node) else {
            return;
        };
        let message = format!("Use `File.{}`.", write.method);
        cx.offense_with_fix(write.whole, message, |fixer, cx| {
            if let Some((at, replacement)) = write.correction(cx) {
                fixer.replace(at, replacement);
            }
        });
    }
}

/// `File.open(path, 'w').write(content)`, or the same with a block
struct Write<'a> {
    whole: Node<'a>,
    /// From `open` to the end
    span: Span,
    path: Node<'a>,
    content: Node<'a>,
    method: &'static str,
}

impl<'a> Write<'a> {
    fn of(file: Node<'a>) -> Option<Self> {
        let open = file_open(file)?;
        let mut arguments = open.arguments();
        let (path, mode) = (arguments.next()?, arguments.next()?.str_value()?);
        let modes = ["w", "wt", "wb", "w+", "w+t", "w+b"];
        let block = arguments.next();
        let is_write = |it: Node<'_>| passes_method(it, "write");
        if !modes.contains(&mode) || !block.is_none_or(is_write) || !arguments.is_empty() {
            return None;
        }
        let (whole, call) = called_on_opened(open, "write")?;
        let content = only(call.arguments()).filter(|it| it.kind() != Kind::Splat)?;
        Some(Self {
            whole,
            span: open.selector()?.to(whole.span()),
            path,
            content,
            method: if mode.ends_with('b') {
                "binwrite"
            } else {
                "write"
            },
        })
    }

    fn correction(&self, cx: &Cx<'a>) -> Option<(Span, String)> {
        let Self { path, content, .. } = *self;
        let end = self.whole.span().end;
        let mut inside: Vec<Span> = [path, content]
            .into_iter()
            .flat_map(Node::each_node)
            .filter_map(heredoc_span)
            .filter(|heredoc| heredoc.end <= end)
            .collect();
        inside.sort_by_key(|heredoc| heredoc.start);
        let is_foreign = |heredoc: Span| self.span.contains(heredoc) && !inside.contains(&heredoc);
        if heredoc::all(cx).filter_map(heredoc_span).any(is_foreign) {
            return None;
        }
        // The text of these is in what replaces the call already.
        let is_kept = |body: &Span| {
            let sources = [path.span(), content.span()].into_iter();
            let mut around = sources.chain(inside.iter().copied());
            around.any(|it| it != *body && it.contains(*body))
        };
        let lost: Vec<Span> = inside.iter().filter(|it| !is_kept(it)).copied().collect();
        let replacement = format!("{}({}, {})", self.method, path.source(), content.source());
        if lost.is_empty() {
            return (!self.overlaps_later(self.span, cx)).then_some((self.span, replacement));
        }
        let line_end = cx.source().line_span(cx.line(end)).end;
        let rest = Span::new(end, line_end);
        let at = self.span.to(rest);
        if ends_inside_literal(line_end, cx) || self.overlaps_later(at, cx) {
            return None;
        }
        let bodies = lost.iter().map(|it| format!("\n{}", cx.text(*it)));
        let bodies: String = bodies.collect();
        Some((at, format!("{replacement}{}{bodies}", cx.text(rest))))
    }

    /// `overlaps_later_replacement?`: whether another such call starts inside
    fn overlaps_later(&self, corrected: Span, cx: &Cx<'a>) -> bool {
        let mut nodes = cx.root().into_iter().flat_map(Node::each_node);
        nodes.any(|node| {
            Self::of(node).is_some_and(|other| {
                !other.whole.is(self.whole)
                    && corrected.start < other.span.start
                    && other.span.start < corrected.end
            })
        })
    }
}

/// From the first line of a heredoc's text to its terminator
fn heredoc_span(node: Node<'_>) -> Option<Span> {
    Some(node.loc(Part::HeredocBody)?.to(node.loc(Part::HeredocEnd)?))
}

fn ends_inside_literal(line_end: u32, cx: &Cx<'_>) -> bool {
    let nodes = cx.root().into_iter().flat_map(Node::each_node);
    let innermost = nodes
        .filter(|node| {
            let span = node.span();
            node.has_span() && span.start < line_end && line_end < span.end
        })
        .last();
    innermost.is_some_and(|node| match node.kind() {
        Kind::Array => node.is_percent_literal(),
        kind => matches!(
            kind,
            Kind::Str | Kind::Dstr | Kind::Xstr | Kind::Regexp | Kind::Sym | Kind::Dsym
        ),
    })
}
