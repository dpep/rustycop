use crate::cops::support::alignment::Alignment;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::{column_offset_between, offset_beyond};
use crate::cops::support::util::{begins_its_line, is_space, same_line};
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/IndentationWidth", |config| {
        let block_styles = [("start_of_line", false), ("relative_to_receiver", true)];
        let consistency = option(config, "Layout/IndentationConsistency", "EnforcedStyle");
        let modifiers = option(config, "Layout/AccessModifierIndentation", "EnforcedStyle");
        let align_end = option(config, "Layout/EndAlignment", "EnforcedStyleAlignWith");
        let align_def = option(config, "Layout/DefEndAlignment", "EnforcedStyleAlignWith");
        let block_style = EnforcedStyle::of(config, "EnforcedStyleAlignWith", &block_styles)?;
        Ok(IndentationWidth {
            alignment: Alignment::new(config),
            allowed: AllowedPatterns::new(config)?,
            relative_to_receiver: block_style.chosen(),
            indents_internal_methods: consistency.as_deref() == Some("indented_internal_methods"),
            outdents_modifiers: modifiers.as_deref() == Some("outdent"),
            aligns_with_assignment: align_end.is_some_and(|style| style != "keyword"),
            aligns_with_def: align_def.as_deref() == Some("def"),
        })
    })
}

fn option(config: &CopConfig, cop: &str, option: &str) -> Option<String> {
    let value = config.for_cop(cop);
    value.get(option).and_then(Value::as_str).map(str::to_owned)
}

struct IndentationWidth {
    alignment: Alignment,
    allowed: AllowedPatterns,
    relative_to_receiver: bool,
    indents_internal_methods: bool,
    outdents_modifiers: bool,
    aligns_with_assignment: bool,
    aligns_with_def: bool,
}

/// What the fixes so far move.
#[derive(Default)]
struct Moved(Vec<Span>);

impl Cop for IndentationWidth {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new().multiline().kinds(&[
            Rescue, Resbody, For, Ensure, Kwbegin, Begin, Block, Numblock, Itblock, Class, Sclass,
            Module, Def, Defs, While, Until, Case, CaseMatch, If,
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        let keyword = node.loc(Part::Keyword);
        match node.kind() {
            Rescue => self.check(node.loc(Part::Else), node.else_branch(), cx),
            Resbody | For => self.check(keyword, node.body(), cx),
            Ensure => self.check(keyword, node.ensure_branch(), cx),
            Kwbegin => {
                let end = node.loc(Part::End).filter(|&end| begins_its_line(cx, end));
                self.check(end, node.first_child(), cx);
            }
            Begin => {
                if let Some(begin) = node.loc(Part::Begin)
                    && let Some(end) = node.loc(Part::End)
                    && cx.text(end) == ")"
                    && begins_its_line(cx, end)
                {
                    self.check(Some(start_of_line(begin, cx)), node.first_child(), cx);
                }
            }
            Block | Numblock | Itblock => self.check_block(node, cx),
            Class | Sclass | Module => self.check_class(node, cx),
            Def | Defs => self.check(Some(self.base_of_def(node)), node.body(), cx),
            While | Until => {
                if let (Some(keyword), Some(condition)) = (keyword, node.condition())
                    && same_line(cx, keyword, condition)
                {
                    self.check(Some(self.base_of_expression(node)), node.body(), cx);
                }
            }
            Case => {
                self.check_branches(node.when_branches(), node.else_branch(), cx);
            }
            CaseMatch => {
                let otherwise = node.else_branch().filter(|e| e.kind() != EmptyElse);
                self.check_branches(node.in_pattern_branches(), otherwise, cx);
            }
            If if !node.is_ternary() && !node.is_modifier_form() => {
                self.check(Some(self.base_of_expression(node)), node.body(), cx);
                let otherwise = node.else_branch().filter(|e| !e.is_elsif());
                self.check(node.loc(Part::Else), otherwise, cx);
            }
            _ => {}
        }
    }
}

/// What to check, and against what.
impl IndentationWidth {
    fn check_branches<'a>(
        &self,
        branches: impl Iterator<Item = Node<'a>>,
        otherwise: Option<Node<'a>>,
        cx: &mut Cx<'a>,
    ) {
        let mut last = None;
        for branch in branches {
            last = branch.loc(Part::Keyword);
            self.check(last, branch.body(), cx);
        }
        self.check(last, otherwise, cx);
    }

    fn check_block<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some(end) = block.loc(Part::End).filter(|&end| begins_its_line(cx, end)) else {
            return;
        };
        let on_new_line = |call: Node<'a>| {
            let receiver = call.receiver().filter(|_| self.relative_to_receiver)?;
            let starts_line = |at: &Span| receiver.last_line() < cx.line(at.start);
            let dot = call.loc(Part::Dot)?;
            Some(dot)
                .filter(starts_line)
                .or(call.loc(Part::Selector).filter(starts_line))
        };
        let base = block.send_node().and_then(on_new_line).unwrap_or(end);
        self.check(Some(base), block.body(), cx);

        let is_modifier = |child: Node<'_>| child.is_bare_access_modifier();
        if self.indents_internal_methods
            && let Some(body) = block.body().filter(|body| body.kind() == Kind::Begin)
            && body.children().any(is_modifier)
        {
            self.check_members(end, body, cx);
        }
    }

    fn check_class<'a>(&self, class: Node<'a>, cx: &mut Cx<'a>) {
        if let (Some(keyword), Some(body)) = (class.loc(Part::Keyword), class.body())
            && !same_line(cx, keyword, body)
        {
            self.check_members(keyword, body, cx);
        }
    }

    fn check_members<'a>(&self, base: Span, body: Node<'a>, cx: &mut Cx<'a>) {
        let modifier = body
            .first_child()
            .filter(|first| first.is_bare_access_modifier());
        match modifier {
            Some(_) if self.outdents_modifiers => {}
            first => self.check(Some(base), first.or(Some(body)), cx),
        }
        if body.kind() != Kind::Begin {
            return;
        }
        if !self.indents_internal_methods {
            for member in body.children().filter(|m| !m.is_bare_access_modifier()) {
                self.check(Some(base), Some(member), cx);
            }
            return;
        }
        let mut modifier = None;
        for member in body.children() {
            if member.is_bare_access_modifier()
                && matches!(member.source(), "private" | "protected")
            {
                modifier = Some(member.span());
            } else if let Some(modifier) = modifier.take() {
                self.check_as(
                    " indented_internal_methods",
                    Some(modifier),
                    Some(member),
                    cx,
                );
            }
        }
    }

    /// The `def`, or the first modifier in `private memoize def a`.
    fn base_of_def(&self, def: Node<'_>) -> Span {
        let is_modifier = |call: &Node<'_>| {
            call.kind() == Kind::Send
                && call.receiver().is_none()
                && call.first_argument().is_some_and(|first| first.is(def))
                && call.last_argument().is_some_and(|last| last.is(def))
        };
        let Some(mut call) = def.parent().filter(is_modifier) else {
            return def.loc(Part::Keyword).unwrap_or(def.span());
        };
        if self.aligns_with_def {
            return def.span();
        }
        while let Some(parent) = call.parent().filter(|parent| parent.kind() == Kind::Send) {
            call = parent;
        }
        call.span()
    }

    /// Where an `if` or a loop starts, or the assignment of its value, which
    /// may be to an argument, and after other calls: `a = if b ... end.c`.
    fn base_of_expression(&self, node: Node<'_>) -> Span {
        if !self.aligns_with_assignment {
            return node.span();
        }
        let mut value = node;
        while let Some(parent) = value.parent() {
            let is_value = |part: Option<Node<'_>>| part.is_some_and(|part| part.is(value));
            let kind = parent.kind();
            let is_chained = kind.is_call() && is_value(parent.receiver())
                || kind.is_any_block() && is_value(parent.send_node());
            if !is_chained {
                let is_assigned = kind.is_call() && is_value(parent.last_argument())
                    || Kind::ASSIGNMENTS.contains(&kind) && is_value(parent.rhs());
                if is_assigned && node.first_line() == parent.first_line() {
                    return parent.span();
                }
                break;
            }
            value = parent;
        }
        node.span()
    }
}

/// The check.
impl IndentationWidth {
    fn check<'a>(&self, base: Option<Span>, body: Option<Node<'a>>, cx: &mut Cx<'a>) {
        self.check_as("", base, body, cx);
    }

    fn check_as<'a>(
        &self,
        style: &str,
        base: Option<Span>,
        body: Option<Node<'a>>,
        cx: &mut Cx<'a>,
    ) {
        let (Some(base), Some(body)) = (base, body) else {
            return;
        };
        // Code after something else, such as `then`, has no indentation.
        if same_line(cx, base, body)
            || !begins_its_line(cx, body)
            || starts_without_code(body)
            || self.is_allowed(base, cx)
        {
            return;
        }
        let indentation = self.column_offset(body.span(), base, cx);
        let by = self.alignment.width - indentation;
        if by != 0 {
            self.report(body, indentation, by, style, cx);
        }
    }

    fn is_allowed(&self, base: Span, cx: &Cx<'_>) -> bool {
        !self.allowed.is_empty() && self.allowed.allow(cx.line_text(cx.line(base.start)))
    }

    fn report<'a>(&self, body: Node<'a>, indentation: i64, by: i64, style: &str, cx: &mut Cx<'a>) {
        let is_sequence = body.kind() == Kind::Begin && body.loc(Part::End).is_none();
        let first = body.first_child().filter(|_| is_sequence).unwrap_or(body);
        let Alignment {
            width, uses_tabs, ..
        } = self.alignment;
        let message = if uses_tabs {
            let tabs = indentation.div_euclid(width.max(1));
            format!("Use 1 (not {tabs}) tabs for{style} indentation.")
        } else {
            format!("Use {width} (not {indentation}) spaces for{style} indentation.")
        };
        let start = first.span().start;
        let from = if uses_tabs {
            before(first.span(), cx).start
        } else {
            offset_beyond(cx, start, -indentation)
        };
        let at = Span::new(from.min(start), from.max(start));

        // The fix of an offense around this one moves it too. RuboCop checks for
        // that only while it corrects, so a lint run prints both.
        let is_moved = cx.applies_fixes() && {
            let Moved(ranges) = cx.state();
            let is_moved = ranges.iter().any(|range| range.contains(first.span()));
            if !is_moved {
                ranges.push(first.span());
            }
            is_moved
        };
        cx.offense_with_fix(at, message, |fixer, cx| {
            if !is_moved {
                self.alignment.shift_levels(fixer, first, by, cx);
            }
        });
    }

    fn column_offset(&self, body: Span, base: Span, cx: &Cx<'_>) -> i64 {
        if self.alignment.uses_tabs {
            let [body, base] = [body, base].map(|at| cx.text(before(at, cx)));
            if body.contains('\t') || base.contains('\t') {
                return self.visual_column(body) - self.visual_column(base);
            }
        }
        column_offset_between(cx, body, base)
    }

    /// Counts nothing but spaces and tabs.
    fn visual_column(&self, before: &str) -> i64 {
        let blank: String = before.chars().filter(|c| matches!(c, ' ' | '\t')).collect();
        self.alignment.visual_width(&blank)
    }
}

/// What precedes it on its line.
fn before(at: Span, cx: &Cx<'_>) -> Span {
    Span::new(cx.source().line_span(cx.line(at.start)).start, at.start)
}

/// Where the first code of its line starts.
fn start_of_line(at: Span, cx: &Cx<'_>) -> Span {
    let line = cx.source().line_span(cx.line(at.start));
    let code = cx.text(line).trim_start_matches(is_space);
    Span::new(line.end - code.len() as u32, line.end).at_start()
}

/// An access modifier, or a `rescue` or `ensure` of nothing.
fn starts_without_code(body: Node<'_>) -> bool {
    let is_empty_rescue = |node: Node<'_>| node.kind() == Kind::Rescue && node.body().is_none();
    match body.kind() {
        Kind::Begin => body
            .first_child()
            .is_some_and(|f| f.is_bare_access_modifier()),
        Kind::Rescue => is_empty_rescue(body),
        Kind::Ensure => body.place(0).is_none_or(is_empty_rescue),
        _ => false,
    }
}
