use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, TokenKind, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAroundKeyword", |config| {
        let braces = config.for_cop("Layout/SpaceBeforeBlockBraces");
        let style = braces.get("EnforcedStyle").and_then(Value::as_str);
        Ok(SpaceAroundKeyword {
            allows_block_brace: braces.get("Enabled").is_none_or(Value::is_truthy)
                && style == Some("no_space"),
            has_one_line_in: config.target_ruby() < (3, 0),
        })
    })
}

struct SpaceAroundKeyword {
    /// The style has no space before the brace of a block.
    allows_block_brace: bool,
    /// The parser has `a in b` as another kind of node.
    has_one_line_in: bool,
}

impl Cop for SpaceAroundKeyword {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let crowded = crowded_keywords(cx);
        if crowded.is_empty() {
            return;
        }
        for node in cx.root().into_iter().flat_map(Node::each_node) {
            for &part in self.parts(node) {
                let Some(keyword) = node.loc(part).filter(|at| crowded.contains(&at.start)) else {
                    continue;
                };
                match (part, node.kind()) {
                    (Part::Begin, Kind::If) if cx.text(keyword) != "then" => {}
                    (Part::Begin, Kind::If | Kind::Kwbegin) => self.check(node, keyword, cx),
                    (Part::Begin, _) if cx.text(keyword) != "do" => {}
                    (Part::End, Kind::If | Kind::Kwbegin) => check_before(keyword, cx),
                    (Part::End, _) => {
                        if node.loc_is(Part::Begin, "do") {
                            check_before(keyword, cx);
                        }
                    }
                    _ => self.check(node, keyword, cx),
                }
            }
        }
    }
}

impl SpaceAroundKeyword {
    /// Where a node has keywords.
    fn parts(&self, node: Node<'_>) -> &'static [Part] {
        match node.kind() {
            Kind::And | Kind::Or if node.is_semantic_operator() => &[Part::Operator],
            Kind::Block | Kind::Numblock | Kind::Itblock | Kind::For | Kind::Kwbegin => {
                &[Part::Begin, Part::End]
            }
            Kind::Case | Kind::CaseMatch => &[Part::Keyword, Part::Else],
            Kind::If => &[Part::Keyword, Part::Else, Part::Begin, Part::End],
            Kind::MatchPattern if self.has_one_line_in => &[Part::Operator],
            Kind::MatchPatternP => &[Part::Operator],
            Kind::Rescue => &[Part::Else],
            Kind::Send if node.is_prefix_not() => &[Part::Selector],
            Kind::Until | Kind::While => &[Part::Begin, Part::End, Part::Keyword],
            Kind::Break
            | Kind::Ensure
            | Kind::IfGuard
            | Kind::InPattern
            | Kind::Next
            | Kind::Postexe
            | Kind::Preexe
            | Kind::Resbody
            | Kind::Return
            | Kind::Super
            | Kind::Zsuper
            | Kind::UnlessGuard
            | Kind::When
            | Kind::Yield
            | Kind::Defined => &[Part::Keyword],
            _ => &[],
        }
    }

    fn check<'a>(&self, node: Node<'a>, keyword: Span, cx: &mut Cx<'a>) {
        if is_crowded_before(keyword, cx) && !is_preceded_by_operator(node) {
            check_before(keyword, cx);
        }
        if is_crowded_after(keyword, cx) && !self.is_before_allowed_brace(node, keyword) {
            let message = format!("Space after keyword `{}` is missing.", cx.text(keyword));
            cx.offense_with_fix(keyword, message, |fixer, _| {
                fixer.insert_after(keyword, " ")
            });
        }
    }

    fn is_before_allowed_brace(&self, node: Node<'_>, keyword: Span) -> bool {
        let block = node.parent().filter(|parent| parent.kind().is_any_block());
        let brace = block.and_then(|block| block.loc(Part::Begin));
        self.allows_block_brace && brace.is_some_and(|brace| brace.start == keyword.end)
    }
}

fn check_before(keyword: Span, cx: &mut Cx<'_>) {
    if is_crowded_before(keyword, cx) {
        let message = format!("Space before keyword `{}` is missing.", cx.text(keyword));
        cx.offense_with_fix(keyword, message, |fixer, _| {
            fixer.insert_before(keyword, " ")
        });
    }
}

/// Where the keywords without a space on either side start. There are few of them.
fn crowded_keywords(cx: &Cx<'_>) -> Vec<u32> {
    let tokens = cx.tokens();
    let kinds = [TokenKind::Keyword, TokenKind::ModifierKeyword];
    let keywords = kinds.into_iter().flat_map(|kind| cx.token_places(kind));
    let keywords = keywords.map(|place| tokens[place].span);
    let crowded = keywords.filter(|&at| is_crowded_before(at, cx) || is_crowded_after(at, cx));
    crowded.map(|at| at.start).collect()
}

/// `space_before_missing?`
fn is_crowded_before(keyword: Span, cx: &Cx<'_>) -> bool {
    let before = &cx.source().text().as_bytes()[..keyword.start as usize];
    before
        .last()
        .is_some_and(|byte| !is_space(*byte) && !b"(|{[;,*=".contains(byte))
}

/// `space_after_missing?`
fn is_crowded_after(keyword: Span, cx: &Cx<'_>) -> bool {
    let after = &cx.source().text().as_bytes()[keyword.end as usize..];
    let Some(&next) = after.first() else {
        return false;
    };
    if is_space(next) || b";,#\\)}].".contains(&next) || after.starts_with(b"&.") {
        return false;
    }
    let name = cx.text(keyword);
    let takes_paren = [
        "break", "defined?", "next", "not", "rescue", "super", "yield",
    ];
    match next {
        b'(' => !takes_paren.contains(&name),
        b'[' => !matches!(name, "super" | "yield"),
        b':' => !(name == "super" && after.starts_with(b"::")),
        _ => true,
    }
}

fn is_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == b'\x0b'
}

fn is_preceded_by_operator(node: Node<'_>) -> bool {
    for ancestor in node.ancestors() {
        match ancestor.kind() {
            Kind::And | Kind::Or | Kind::Irange | Kind::Erange => return true,
            Kind::Send if ancestor.is_operator_method() => return true,
            Kind::Send => {}
            _ => return false,
        }
    }
    false
}
