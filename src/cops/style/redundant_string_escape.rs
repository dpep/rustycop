use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantStringEscape", |config| {
        Ok(RedundantStringEscape {
            old_parser: config.target_ruby() < (3, 3),
        })
    })
}

struct RedundantStringEscape {
    old_parser: bool,
}

impl Cop for RedundantStringEscape {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let contents = node.loc(Part::HeredocBody).unwrap_or(node.span());
        let code = cx.text(contents);
        if !code.contains('\\') || node.is_character_literal() {
            return;
        }
        if self.old_parser && is_after_interpolation(node, contents) {
            return cx.hand_over("a heredoc that ends after the interpolation it is in");
        }
        let in_regexp = |parent: Node<'_>| matches!(parent.kind(), Kind::Regexp | Kind::Xstr);
        if node.parent().is_some_and(in_regexp) || has_no_escapes(node) {
            return;
        }
        let mut chars = code.char_indices();
        while let Some((at, c)) = chars.next() {
            if c != '\\' {
                continue;
            }
            let start = contents.start + at as u32;
            // A newline isn't a part of the match, and nor is it an escape of its own.
            let Some((_, escaped)) = chars.next().filter(|(_, escaped)| *escaped != '\n') else {
                continue;
            };
            if is_allowed(node, escaped, start, cx) {
                continue;
            }
            let range = Span::new(start, start + 1 + escaped.len_utf8() as u32);
            let message = format!("Redundant escape of {escaped} inside string literal.");
            cx.offense_with_fix(range, message, |fixer, _| fixer.remove_leading(range, 1));
        }
    }
}

/// The parser gem takes the text of a heredoc in `#{}` for text of the heredoc around it as
/// well, if it comes after the `}`.
fn is_after_interpolation(node: Node<'_>, contents: Span) -> bool {
    let in_heredoc = |above: &Node<'_>| above.parent().is_some_and(|parent| parent.is_heredoc());
    let mut interpolations = node.ancestors().filter(in_heredoc);
    interpolations.any(|above| above.kind() == Kind::Begin && contents.start >= above.span().end)
}

/// `interpolation_not_enabled?`
fn has_no_escapes(node: Node<'_>) -> bool {
    let strings = node
        .ancestors()
        .take_while(|above| above.kind() == Kind::Dstr);
    is_delimiter(node, '\'')
        || is_in_array(node, "%w")
        || whole_literal(node).source().starts_with("%q")
        || std::iter::once(node)
            .chain(strings)
            .find(|node| node.is_heredoc())
            .is_some_and(|heredoc| heredoc.source().ends_with('\''))
}

fn is_allowed(node: Node<'_>, escaped: char, start: u32, cx: &Cx<'_>) -> bool {
    let in_words = || is_in_array(node, "%w") || is_in_array(node, "%W");
    escaped == '\\'
        || escaped.is_alphanumeric()
        || escaped == ' ' && (node.is_heredoc() || in_words())
        || disables_interpolation(start, cx)
        || is_delimiter(node, escaped)
}

/// `#{`, `#$` and `#@` can be escaped at either character, or at both.
fn disables_interpolation(start: u32, cx: &Cx<'_>) -> bool {
    let (before, at) = cx.source().text().split_at(start as usize);
    let opens = |code: &str| code.starts_with(['{', '$', '@']);
    at.strip_prefix("\\#").is_some_and(opens)
        || at.starts_with("\\#\\{")
        || opens(&at[1..])
            && before
                .strip_suffix('#')
                .is_some_and(|before| !before.is_empty() && !before.ends_with('\\'))
}

/// `delimiter?`
fn is_delimiter(node: Node<'_>, c: char) -> bool {
    if node.is_heredoc() {
        return false;
    }
    if is_part(node) || is_in_array(node, "%w") || is_in_array(node, "%W") {
        return node.parent().is_some_and(|parent| is_delimiter(parent, c));
    }
    let Some(begin) = node.loc(Part::Begin) else {
        return true;
    };
    let size = begin.len() as usize;
    let end = node.loc(Part::End).map(|end| end.start - node.span().start);
    let source = node.source();
    source[..size].ends_with(c) || end.is_some_and(|end| source[end as usize..].starts_with(c))
}

/// It has no quotes of its own, as the string is in several parts.
fn is_part(node: Node<'_>) -> bool {
    node.kind() == Kind::Str
        && node.loc(Part::Begin).is_none()
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == Kind::Dstr)
}

fn whole_literal(node: Node<'_>) -> Node<'_> {
    match node.parent() {
        Some(parent) if is_part(node) => parent,
        _ => node,
    }
}

fn is_in_array(node: Node<'_>, prefix: &str) -> bool {
    let array = whole_literal(node).parent();
    array.is_some_and(|array| array.kind() == Kind::Array && array.source().starts_with(prefix))
}
