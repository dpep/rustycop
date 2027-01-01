//! Adapted from RuboCop's `style/class_and_module_children.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::ast_with_comments::comments_of;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::range_help::offset_by;
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

const NESTED: &str = "Use nested module/class definitions instead of compact style.";
const COMPACT: &str = "Use compact module/class definition instead of nested style.";

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Nested,
    Compact,
    /// One that only an option for one kind can name: it is neither.
    Other,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ClassAndModuleChildren", |config| {
        let styles = [("nested", Style::Nested), ("compact", Style::Compact)];
        let style = EnforcedStyle::new(config, &styles)?.chosen();
        let style_of = |option| match config.get(option).filter(|own| own.is_truthy()) {
            None => style,
            Some(own) => match own.to_string().as_str() {
                "nested" => Style::Nested,
                "compact" => Style::Compact,
                _ => Style::Other,
            },
        };
        Ok(ClassAndModuleChildren {
            classes: style_of("EnforcedStyleForClasses"),
            modules: style_of("EnforcedStyleForModules"),
            alignment: Alignment::new(config),
        })
    })
}

struct ClassAndModuleChildren {
    classes: Style,
    modules: Style,
    alignment: Alignment,
}

impl Cop for ClassAndModuleChildren {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let wants_nested = self.style_of(node) == Style::Nested;
        if node.parent_class().is_some() && !wants_nested {
            return;
        }
        let (Some(constant), Some(name)) = (node.identifier(), node.loc(Part::Name)) else {
            return;
        };
        let may_report = match wants_nested {
            true => constant.source().contains("::"),
            false => node.body().is_some_and(is_class_or_module),
        };
        if !may_report || !has_fixed_path(constant) || node.parent().is_some_and(is_class_or_module)
        {
            return;
        }
        if wants_nested {
            cx.offense_with_fix(name, NESTED, |fixer, cx| {
                self.nest(fixer, node, constant, cx)
            });
        } else {
            cx.offense_with_fix(name, COMPACT, |fixer, cx| self.compact(fixer, node, cx));
        }
    }
}

impl ClassAndModuleChildren {
    fn style_of(&self, node: Node<'_>) -> Style {
        match node.kind() {
            Kind::Class => self.classes,
            _ => self.modules,
        }
    }

    /// `nest_definition`
    fn nest<'a>(&self, fixer: &mut Fixer, node: Node<'a>, constant: Node<'a>, cx: &mut Cx<'a>) {
        let (style, around) = match is_class_known_before(node, constant) {
            true => (self.classes, "class"),
            false => (self.modules, "module"),
        };
        let (Some(keyword), Some(colon), Some(end)) = (
            node.loc(Part::Keyword),
            constant.loc(Part::DoubleColon),
            node.loc(Part::End),
        ) else {
            return;
        };
        // The one around would have to be compacted again.
        if style == Style::Compact {
            return;
        }
        let leading = leading_spaces(node, cx);
        let indentation = cx.column(node.span().start) as usize + self.width();
        let padding = format!("{}{leading}", " ".repeat(indentation));
        let end_padding = padding.replacen(&" ".repeat(cx.column(end.start) as usize), "", 1);
        fixer.replace(keyword, around);
        fixer.replace(colon, format!("\n{padding}{} ", cx.text(keyword)));
        fixer.replace(end, format!("{end_padding}end\n{leading}end"));
    }

    /// `compact_definition`
    fn compact<'a>(&self, fixer: &mut Fixer, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body() else {
            return;
        };
        // It would have to be nested again.
        if self.style_of(body) == Style::Nested {
            return;
        }
        for around in node
            .ancestors()
            .filter(|around| is_class_or_module(*around))
        {
            if is_ignored_node(cx, around) {
                return;
            }
        }
        ignore_node(cx, node);
        let (Some(outer), Some(inner)) = (node.identifier(), body.identifier()) else {
            return;
        };
        let (Some(name), Some(end)) = (body.loc(Part::Name), body.loc(Part::End)) else {
            return;
        };
        let comments = comments_of(cx, body);
        let mut lines: Vec<String> = comments
            .iter()
            .map(|it| cx.text(it.span).to_owned())
            .collect();
        let const_name = |node: Node<'_>| node.const_name().unwrap_or_default();
        let keyword = body.kind().name();
        lines.push(format!(
            "{keyword} {}::{}",
            const_name(outer),
            const_name(inner)
        ));
        fixer.replace(Span::new(node.span().start, name.end), lines.join("\n"));
        fixer.remove(around_end(end, cx));
        self.unindent(fixer, node, body, cx);
    }

    fn unindent<'a>(&self, fixer: &mut Fixer, node: Node<'a>, body: Node<'a>, cx: &mut Cx<'a>) {
        // The last child: a class without a body has nothing in its place.
        let (Some(inside), Some(name), Some(end)) =
            (body.body(), body.loc(Part::Name), body.loc(Part::End))
        else {
            return;
        };
        let size = |node| {
            let spaces = leading_spaces(node, cx);
            let tabs = spaces.matches('\t').count();
            spaces.len() - tabs + tabs * self.width()
        };
        let by = (size(node) + self.width()) as i64 - size(inside) as i64;
        let (first, last) = (cx.line(name.start) + 1, cx.line(end.start) - 1);
        if by < 0 && first <= last {
            let lines = cx.source().line_span(first).to(cx.source().line_span(last));
            self.alignment.shift_span_levels(fixer, lines, by, cx);
        }
    }

    fn width(&self) -> usize {
        self.alignment.width.max(0) as usize
    }
}

fn is_class_or_module(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Class, Kind::Module])
}

/// Whether the path to a constant has only constants in it, and doesn't start with `::`.
fn has_fixed_path(constant: Node<'_>) -> bool {
    match constant.namespace() {
        None => true,
        Some(scope) if scope.kind() == Kind::Cbase => false,
        Some(mut scope) => loop {
            match (scope.kind(), scope.namespace()) {
                (Kind::Const, Some(next)) => scope = next,
                (kind, _) => return matches!(kind, Kind::Const | Kind::Cbase),
            }
        },
    }
}

/// `heuristic_namespace_keyword`: whether the code before it defines a class of that name.
fn is_class_known_before(node: Node<'_>, constant: Node<'_>) -> bool {
    let before = node.left_sibling().filter(|before| {
        // Something missing between the two is what RuboCop looks at.
        before.sibling_index().map(|index| index + 1) == node.sibling_index()
    });
    let (Some(before), Some(scope)) = (before, constant.namespace()) else {
        return false;
    };
    let mut classes = before.each_node().filter(|it| it.kind() == Kind::Class);
    classes.any(|class| class.identifier().is_some_and(|name| name.same_code(scope)))
}

/// What the line starts with on which the node does.
fn leading_spaces<'a>(node: Node<'a>, cx: &Cx<'a>) -> &'a str {
    let line = cx.text(cx.source().line_span(node.first_line()));
    &line[..line.len() - line.trim_start_matches(is_space).len()]
}

/// `remove_end`
fn around_end(end: Span, cx: &Cx<'_>) -> Span {
    if begins_its_line(cx, end) {
        let line = cx.source().line_span(cx.line(end.start));
        return Span::new(line.start, offset_by(cx, end.end, 1));
    }
    // RuboCop looks for the same place in the file on disk, which is another one if
    // that has carriage returns.
    let source = cx.source();
    let place = source.text()[..end.start as usize].chars().count();
    let text = match source.has_crlf() {
        true => String::from_utf8_lossy(source.raw()),
        false => source.text().into(),
    };
    let before: Vec<char> = text.chars().take(place).collect();
    let spaces = before.iter().rev().take_while(|&&c| c == ' ').count();
    let semicolon = before.iter().rev().nth(spaces) == Some(&';');
    let length = spaces + usize::from(semicolon);
    Span::new(offset_by(cx, end.start, -(length as i64)), end.end)
}
