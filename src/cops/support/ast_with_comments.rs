//! Which node a comment belongs to: RuboCop's `ast_with_comments`.
//!
//! Adapted from the parser gem's `source/comment/associator.rb` (MIT, Copyright (c)
//! whitequark and contributors).

use crate::plugin::{Comment, Cx, Kind, Node, NodeId, RubyRegex, Span};
use std::collections::HashMap;
use std::sync::LazyLock;

/// The comments before a node, inside it but before none of its children, or after it
/// on its last line. Each belongs to one node. Worked out for the whole file when a cop
/// first asks.
pub fn comments_of<'a>(cx: &mut Cx<'a>, node: Node<'a>) -> Vec<Comment> {
    if cx.comments().is_empty() {
        return Vec::new();
    }
    if cx.state::<Option<Owned>>().is_none() {
        *cx.state() = Some(Associator::associate(cx));
    }
    let owned = cx.state::<Option<Owned>>().as_ref();
    let owned = owned.and_then(|owned| owned.0.get(&node.id()));
    owned.cloned().unwrap_or_default()
}

/// `range_with_comments`: from the first of a node and its comments to the last.
pub fn range_with_comments<'a>(cx: &mut Cx<'a>, node: Node<'a>) -> Span {
    let comments = comments_of(cx, node).into_iter();
    comments.fold(node.span(), |at, comment| at.join(comment.span))
}

struct Owned(HashMap<NodeId, Vec<Comment>>);

struct Associator<'c, 'a> {
    cx: &'c Cx<'a>,
    owned: Owned,
    next: usize,
}

impl<'a> Associator<'_, 'a> {
    fn associate(cx: &Cx<'a>) -> Owned {
        let mut associator = Associator {
            cx,
            owned: Owned(HashMap::new()),
            next: 0,
        };
        associator.skip_directives();
        if let Some(root) = cx.root() {
            associator.visit(root);
        }
        associator.owned
    }

    fn comment(&self) -> Option<&'a Comment> {
        self.cx.comments().get(self.next)
    }

    /// A shebang and magic comments belong to the file.
    fn skip_directives(&mut self) {
        static MAGIC: LazyLock<RubyRegex> = LazyLock::new(|| {
            let magic = r"^#\s*(-\*-|)\s*(frozen_string_literal|warn_indent|warn_past_scope):.*\1$";
            RubyRegex::new(magic).expect("the pattern is fixed")
        });
        static ENCODING: LazyLock<RubyRegex> = LazyLock::new(|| {
            let encoding = r"[\s#](en)?coding\s*[:=]\s*[A-Za-z0-9_-]";
            RubyRegex::new(encoding).expect("the pattern is fixed")
        });
        let is_shebang = |text: &str| text.starts_with("#!");
        let is_magic = |text: &str| MAGIC.is_match(text);
        let is_encoding = |text: &str| ENCODING.is_match(text);
        for skips in [
            &is_shebang as &dyn Fn(&str) -> bool,
            &is_magic,
            &is_encoding,
        ] {
            if self.comment().is_some_and(|c| skips(self.cx.text(*c))) {
                self.next += 1;
            }
        }
    }

    fn visit(&mut self, node: Node<'a>) {
        let span = node.span();
        if node.kind() != Kind::Begin {
            self.take_while(node, |comment| comment.span.end <= span.start);
        }
        let Some(comment) = self.comment() else {
            return;
        };
        let last_line = self.cx.line(span.end);
        if comment.line > last_line && !node.is_heredoc() {
            return;
        }
        for child in children_in_source_order(node) {
            self.visit(child);
        }
        self.take_while(node, |comment| comment.span.end <= span.end);
        self.take_while(node, |comment| comment.line == last_line);
    }

    fn take_while(&mut self, node: Node<'a>, belongs: impl Fn(&Comment) -> bool) {
        while let Some(comment) = self.comment().filter(|comment| belongs(comment)) {
            self.owned.0.entry(node.id()).or_default().push(*comment);
            self.next += 1;
        }
    }
}

fn children_in_source_order(node: Node<'_>) -> Vec<Node<'_>> {
    use Kind::*;
    let children = node.children();
    if matches!(
        node.kind(),
        If | While | WhilePost | Until | UntilPost | Masgn
    ) {
        let mut children: Vec<Node<'_>> = children.collect();
        children.sort_by_key(|child| child.span().start);
        return children;
    }
    children.filter(|child| child.has_span()).collect()
}
