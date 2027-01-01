use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAroundMethodCallOperator", |_config| {
        Ok(SpaceAroundMethodCallOperator)
    })
}

struct SpaceAroundMethodCallOperator;

impl Cop for SpaceAroundMethodCallOperator {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let spaced = spaced_operators(cx);
        if spaced.is_empty() {
            return;
        }
        let is_spaced = |operator: &Span| spaced.contains(&operator.start);
        for node in cx.root().into_iter().flat_map(Node::each_node) {
            match node.kind() {
                Kind::Send | Kind::Csend => {
                    if let Some(dot) = node.loc(Part::Dot).filter(is_spaced)
                        && (node.is_dot() || node.is_safe_navigation())
                        && let Some(receiver) = node.receiver()
                    {
                        check(Span::new(receiver.span().end, dot.start), cx);
                        // `a.()` has no name.
                        let name = node.loc(Part::Selector).or(node.loc(Part::Begin));
                        check(
                            Span::new(dot.end, name.map_or(dot.end, |name| name.start)),
                            cx,
                        );
                    }
                }
                Kind::Const => {
                    if let Some(colons) = node.loc(Part::DoubleColon).filter(is_spaced)
                        && let Some(name) = node.loc(Part::Name)
                    {
                        check(Span::new(colons.end, name.start), cx);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Where the operators with a space on either side start. There are few of them.
fn spaced_operators(cx: &Cx<'_>) -> Vec<u32> {
    let text = cx.source().text().as_bytes();
    let tokens = cx.tokens();
    let dots = [TokenKind::Dot, TokenKind::SafeNavigation];
    let dots = dots.into_iter().flat_map(|kind| cx.token_places(kind));
    let dots = dots.map(|place| tokens[place].span).filter(|dot| {
        let before = &text[..dot.start as usize];
        let is_spaced = before.last().is_some_and(is_blank);
        is_spaced && starts_with_code(before.iter().rev()) || is_space_after(text, *dot)
    });
    let colons = cx.token_places(TokenKind::ColonColon);
    let colons = colons.map(|place| tokens[place].span);
    let spaced = dots.chain(colons.filter(|colons| is_space_after(text, *colons)));
    spaced.map(|operator| operator.start).collect()
}

fn is_space_after(text: &[u8], operator: Span) -> bool {
    let after = &text[operator.end as usize..];
    after.first().is_some_and(is_blank) && starts_with_code(after.iter())
}

/// There is something before the line ends.
fn starts_with_code<'t>(mut text: impl Iterator<Item = &'t u8>) -> bool {
    let code = text.find(|byte| !is_blank(byte));
    code.is_some_and(|&byte| byte != b'\n')
}

fn is_blank(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

fn check(space: Span, cx: &mut Cx<'_>) {
    if space.start < space.end && cx.text(space).bytes().all(|byte| is_blank(&byte)) {
        let message = "Avoid using spaces around a method call operator.";
        cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
    }
}
