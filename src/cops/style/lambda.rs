//! Adapted from RuboCop's `style/lambda.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::lambda_literal_to_method::{self, parameters, replaces_delimiters};
use crate::cops::support::pattern_matching_help::is_in_pattern;
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Lambda", |config| {
        let styles = [
            ("line_count_dependent", Style::ByLineCount),
            ("lambda", Style::Method),
            ("literal", Style::Literal),
        ];
        let style_of = |cop: &str| {
            let options = config.is_enabled(cop).then(|| config.for_cop(cop));
            let style = options
                .as_ref()
                .and_then(|options| options.get("EnforcedStyle"));
            style.and_then(Value::as_str).map(str::to_owned)
        };
        let in_parens = style_of("Layout/SpaceInsideParens");
        let before_parens = style_of("Layout/SpaceInLambdaLiteral");
        Ok(Lambda {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            pads_parens: matches!(in_parens.as_deref(), Some("space" | "compact")),
            spaces_parens: before_parens.as_deref() == Some("require_space"),
        })
    })
}

struct Lambda {
    style: Style,
    /// `->( a )`
    pads_parens: bool,
    /// `-> (a)`
    spaces_parens: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    ByLineCount,
    Method,
    Literal,
}

impl Cop for Lambda {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["lambda"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node() else {
            return;
        };
        let wants_method = match self.style {
            Style::Method => true,
            Style::Literal => false,
            Style::ByLineCount => node.is_multiline(),
        };
        if call.source() != if wants_method { "->" } else { "lambda" } {
            return;
        }
        if wants_method
            && (is_in_pattern(node) || has_rescue(node, cx) && replaces_delimiters(node))
        {
            return;
        }
        let which = match self.style {
            Style::ByLineCount if wants_method => "multiline",
            Style::ByLineCount => "single line",
            _ => "all",
        };
        let message = if wants_method {
            format!("Use the `lambda` method for {which} lambdas.")
        } else {
            format!("Use the `-> {{ ... }}` lambda literal syntax for {which} lambdas.")
        };
        cx.offense_with_fix(call, message, |fixer, cx| {
            if node.ancestors().any(|around| is_ignored_node(cx, around)) {
                return;
            }
            let args = node.args().filter(|args| args.first_child().is_some());
            if wants_method {
                lambda_literal_to_method::correct(fixer, node, cx);
            } else {
                self.correct_to_literal(fixer, node, call, args);
            }
            if let Some(args) = args {
                ignore_node(cx, args);
            }
        });
    }
}

impl Lambda {
    fn correct_to_literal(
        &self,
        fixer: &mut Fixer,
        node: Node<'_>,
        call: Node<'_>,
        args: Option<Node<'_>>,
    ) {
        fixer.replace(call, "->");
        let Some(args) = args else {
            return;
        };
        let mut text = parameters(args, |it| it.source().to_owned());
        if self.pads_parens {
            text = format!(" {text} ");
        }
        let space = if self.spaces_parens { " " } else { "" };
        fixer.insert_after(call, format!("{space}({text})"));
        if let (Some(begin), Some(end)) = (node.loc(Part::Begin), args.loc(Part::End)) {
            fixer.remove(Span::new(begin.end, end.end));
        }
    }
}

/// `rescue_or_ensure_clause?`
fn has_rescue(node: Node<'_>, cx: &Cx<'_>) -> bool {
    node.body().is_some_and(|body| match body.kind() {
        Kind::Ensure => true,
        Kind::Rescue => {
            let first = body.resbody_branches().next();
            !first.is_some_and(|first| is_rescue_modifier(cx, first))
        }
        _ => false,
    })
}
