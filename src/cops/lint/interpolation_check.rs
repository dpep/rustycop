use crate::cops::support::util::byte_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex};
use std::sync::LazyLock;

const MESSAGE: &str = "Interpolation in single quoted string detected. \
                       Use double quoted strings if you need interpolation.";

static INTERPOLATION: LazyLock<RubyRegex> =
    LazyLock::new(|| RubyRegex::new(r"(?<!\\)#\{.*\}").expect("the pattern is fixed"));

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/InterpolationCheck", |_config| Ok(InterpolationCheck))
}

struct InterpolationCheck;

impl Cop for InterpolationCheck {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str, Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if byte_at(cx, node.span().start) != Some(b'\'') {
            return;
        }
        let code = node.source();
        if memchr::memchr(b'#', code.as_bytes()).is_none()
            || !code.contains("#{")
            || !node.loc_is(Part::Begin, "'")
        {
            return;
        }
        if node.loc(Part::End).is_none()
            || !INTERPOLATION.is_match(code)
            || node.ancestors().any(Node::is_heredoc)
        {
            return;
        }
        let interpolated = interpolated(node, code);
        if is_valid(node, &interpolated, cx) {
            cx.offense_with_fix(node, MESSAGE, |fixer, _| fixer.replace(node, interpolated));
        }
    }
}

fn interpolated(node: Node<'_>, code: &str) -> String {
    let content = &code[1..code.len() - 1];
    if !content.contains('"') {
        return format!("\"{content}\"");
    }
    // `'a' %{b}` would be a format call, so a later part needs quotes.
    let is_later_part = node
        .parent()
        .is_some_and(|parent| parent.kind() == Kind::Dstr)
        && node.left_sibling().is_some();
    if !is_later_part {
        return format!("%{{{content}}}");
    }
    let mut escaped = String::from("\"");
    let mut chars = content.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            escaped.push('\\');
        }
        escaped.push(c);
        if c == '\\' {
            escaped.extend(chars.next_if(|&next| next != '\n'));
        }
    }
    escaped + "\""
}

fn is_valid<'a>(node: Node<'a>, interpolated: &str, cx: &Cx<'a>) -> bool {
    let Some(ast) = cx.parse(interpolated) else {
        return false;
    };
    let Some(root) = ast.root().filter(|root| root.kind() == Kind::Dstr) else {
        return false;
    };
    let has_yield = root.each_node().any(|part| part.kind() == Kind::Yield);
    !has_yield || node.ancestors().any(|outer| outer.kind().is_any_def())
}
