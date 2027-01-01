use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CharacterLiteral", |_config| Ok(CharacterLiteral))
}

struct CharacterLiteral;

impl Cop for CharacterLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(character) = node.source().strip_prefix('?') else {
            return;
        };
        let size = character.chars().count();
        if !node.is_character_literal()
            || !(1..=2).contains(&size)
            || node
                .ancestors()
                .any(|ancestor| ancestor.kind() == Kind::Regexp)
        {
            return;
        }
        let message = "Do not use the character literal - use string literal instead.";
        cx.offense_with_fix(node, message, |fixer, _| {
            let quote = match size == 2 || character == "'" {
                true => '"',
                false => '\'',
            };
            fixer.replace(node, format!("{quote}{character}{quote}"));
        });
    }
}
