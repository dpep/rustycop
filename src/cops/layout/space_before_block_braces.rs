use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::{byte_at, is_space};
use crate::plugin::{
    ConfigError, Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value,
};

const MISSING: &str = "Space missing to the left of {.";
const DETECTED: &str = "Space detected to the left of {.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeBlockBraces", |config| {
        let style = EnforcedStyle::new(config, &[("space", true), ("no_space", false)])?;
        let empty = config.get("EnforcedStyleForEmptyBraces");
        let space_in_empty = match empty {
            Some(Value::Str(empty)) if empty == "space" => true,
            Some(Value::Str(empty)) if empty == "no_space" => false,
            None | Some(Value::Null) => style.chosen(),
            _ => {
                let error = "Unknown EnforcedStyleForEmptyBraces selected!";
                return Err(ConfigError(error.into()));
            }
        };
        let delimiters = config.for_cop("Style/BlockDelimiters");
        let delimiters = delimiters.get("EnforcedStyle").and_then(Value::as_str);
        Ok(SpaceBeforeBlockBraces {
            leaves_multiline: delimiters == Some("line_count_based") && !style.chosen(),
            space_in_empty,
            style,
        })
    })
}

struct SpaceBeforeBlockBraces {
    /// Whether there should be a space.
    style: EnforcedStyle<bool>,
    space_in_empty: bool,
    /// Multiline blocks become `do` and `end`, which need the space.
    leaves_multiline: bool,
}

impl Cop for SpaceBeforeBlockBraces {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(left), Some(right)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        if byte_at(cx, left.start) != Some(b'{')
            || self.leaves_multiline && !node.is_single_line_block()
        {
            return;
        }
        let before = byte_at(cx, left.start.saturating_sub(1));
        let has_space = matches!(before, Some(b' ' | b'\t' | b'\n'));
        let is_empty = left.end == right.start;
        let wants_space = if is_empty {
            let used = if has_space { "space" } else { "no_space" };
            cx.empty_braces_detected(used, has_space == self.space_in_empty);
            self.space_in_empty
        } else {
            self.style.chosen()
        };
        if has_space == wants_space {
            if !is_empty {
                self.style.correct_style_detected(cx);
            }
            return;
        }
        let (at, message) = if wants_space {
            (left, MISSING)
        } else {
            let side = Space {
                side: Side::Left,
                ..Space::default()
            };
            let start = with_surrounding_space(cx, left, side).start;
            (Span::new(start, left.start), DETECTED)
        };
        cx.offense_with_fix(at, message, |fixer, cx| {
            correct(fixer, at, cx);
            if !is_empty {
                self.style.opposite_style_detected(cx);
            }
        });
    }
}

fn correct(fixer: &mut Fixer, at: Span, cx: &Cx<'_>) {
    let code = cx.text(at);
    if code.contains('\n') {
        // The brace can only be on the next line after a backslash.
        let before = &cx.source().text()[..at.start as usize];
        if before.ends_with('\\') {
            let start = before.trim_end_matches([' ', '\t', '\\']).len();
            fixer.remove(Span::new(start as u32, at.end));
        }
    } else if code.contains(is_space) {
        fixer.remove(at);
    } else {
        fixer.insert_before(at, " ");
    }
}
