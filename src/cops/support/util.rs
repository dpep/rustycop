//! RuboCop's `Util`, and what Ruby's regexps mean by their letters.

use super::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Children, Cx, Fixer, Kind, Literal, Node, Part, RubyRegex, Slot, Span};
use std::sync::LazyLock;

/// What `\s` matches. Rust's `is_ascii_whitespace` leaves out the vertical tab.
pub fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r')
}

/// The byte at an offset, which rules out most nodes more cheaply than their source.
#[inline]
pub fn byte_at(cx: &Cx<'_>, offset: u32) -> Option<u8> {
    cx.source().text().as_bytes().get(offset as usize).copied()
}

/// Whether the text has this word, which is in lower case, in any case.
pub fn has_word(text: &str, word: &str) -> bool {
    let mut windows = text.as_bytes().windows(word.len());
    windows.any(|window| window.eq_ignore_ascii_case(word.as_bytes()))
}

/// Nothing but whitespace precedes it on its line: `begins_its_line?`. An
/// empty line, or the end of the file, begins with nothing.
pub fn begins_its_line(cx: &Cx<'_>, at: impl Into<Span>) -> bool {
    let (before, after) = cx
        .source()
        .text()
        .as_bytes()
        .split_at(at.into().start as usize);
    let code = before
        .iter()
        .rev()
        .find(|&&byte| byte == b'\n' || !is_space(byte.into()));
    code.is_none_or(|&byte| byte == b'\n')
        && after.first().is_some_and(|&byte| !is_space(byte.into()))
}

/// Whether the file has a call like this that is all on one line. A cop that is called for
/// `multiline` nodes alone may have to note the style of the others.
pub fn has_call_on_one_line<'a>(cx: &Cx<'a>, is_one: impl Fn(Node<'a>) -> bool) -> bool {
    let mut nodes = cx.root().into_iter().flat_map(Node::each_node);
    nodes.any(|node| node.kind().is_call() && is_one(node) && node.is_single_line())
}

/// Both start on the same line.
pub fn same_line(cx: &Cx<'_>, a: impl Into<Span>, b: impl Into<Span>) -> bool {
    let (a, b) = (a.into().start, b.into().start);
    let line = cx.source().line_span(cx.line(a));
    line.start <= b && b <= line.end
}

/// Puts parentheses around what a node is given, or around the node if it isn't of a
/// kind that is given anything.
pub fn add_parentheses(fixer: &mut Fixer, node: Node<'_>, cx: &Cx<'_>) {
    use Kind::*;
    let kind = node.kind();
    let takes_arguments = kind.is_call()
        || kind.is_any_block()
        || kind.is_any_def()
        || matches!(
            kind,
            Super | Zsuper | Yield | Defined | Return | Break | Next
        );
    if kind == Args {
        let left = Space {
            side: Side::Left,
            ..Space::default()
        };
        let space = with_surrounding_space(cx, node, left);
        fixer.replace(Span::new(space.start, node.span().start), "(");
        fixer.insert_after(node, ")");
    } else if !takes_arguments {
        fixer.wrap(node, "(", ")");
    } else if !node.has_arguments() {
        fixer.insert_after(node, "()");
    } else if let Some(begin) = args_begin(node, cx) {
        fixer.remove(begin);
        fixer.insert_before(begin, "(");
        fixer.insert_after(node.span().at_end(), ")");
    }
}

/// `argument_list`: each parameter, with those in `(a, b)`. `args` is that of a method or block.
pub fn argument_list(args: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    use Kind::*;
    let parameters = [
        Arg, Optarg, Restarg, Kwarg, Kwoptarg, Kwrestarg, Blockarg, ForwardArg, Shadowarg,
    ];
    args.descendants().filter(move |it| it.is_any(&parameters))
}

/// The corrector's `swap`, for two places that don't overlap.
pub fn swap(fixer: &mut Fixer, a: Span, b: Span, cx: &Cx<'_>) {
    let (first, second) = if a.start < b.start { (a, b) } else { (b, a) };
    if first.end == second.start {
        fixer.insert_before(first, cx.text(second));
        fixer.remove(second);
    } else {
        fixer.replace(a, cx.text(b));
        fixer.replace(b, cx.text(a));
    }
}

/// The character after the method's name or the keyword.
pub fn args_begin(node: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let name = match node.kind() {
        kind if kind.is_any_def() => node.loc(Part::Name),
        _ => node.selector(),
    };
    let start = name?.end;
    let next = cx.source().text()[start as usize..].chars().next();
    Some(Span::new(
        start,
        start + next.map_or(0, char::len_utf8) as u32,
    ))
}

/// What `a` is in `a.b { }.c`. `None` if the first call has no receiver.
pub fn first_part_of_call_chain(mut node: Node<'_>) -> Option<Node<'_>> {
    loop {
        node = match node.kind() {
            kind if kind.is_call() => node.receiver()?,
            kind if kind.is_any_block() => node.send_node()?,
            _ => return Some(node),
        };
    }
}

/// Whether a string would change, or need escaping, between single quotes.
/// Takes the source of the literal: it has a `'`, or a backslash that escapes
/// something other than a backslash or `"`.
pub fn double_quotes_required(source: &str) -> bool {
    let bytes = source.as_bytes();
    let Some(first) = memchr::memchr2(b'\'', b'\\', bytes) else {
        return false;
    };
    let mut at = first;
    while at < bytes.len() {
        match bytes[at] {
            b'\'' => return true,
            b'\\' => {
                let run = bytes[at..].iter().take_while(|&&b| b == b'\\').count();
                at += run;
                if run % 2 == 1 && bytes.get(at) != Some(&b'"') {
                    return true;
                }
            }
            _ => at += 1,
        }
    }
    false
}

/// What Oniguruma's Unicode 16.0 has, and the 15.0 of Ruby 3.4 has not.
#[rustfmt::skip]
const SINCE_RUBY_3_4: [(u32, u32); 50] = [
    (0x897, 0x897), (0x1b4e, 0x1b4f), (0x1b7f, 0x1b7f), (0x1c89, 0x1c8a),
    (0x2427, 0x2429), (0x2ffc, 0x2fff), (0x31e4, 0x31e5), (0x31ef, 0x31ef),
    (0xa7cb, 0xa7cd), (0xa7da, 0xa7dc), (0x105c0, 0x105f3), (0x10d40, 0x10d65),
    (0x10d69, 0x10d85), (0x10d8e, 0x10d8f), (0x10ec2, 0x10ec4), (0x10efc, 0x10efc),
    (0x11380, 0x11389), (0x1138b, 0x1138b), (0x1138e, 0x1138e), (0x11390, 0x113b5),
    (0x113b7, 0x113c0), (0x113c2, 0x113c2), (0x113c5, 0x113c5), (0x113c7, 0x113ca),
    (0x113cc, 0x113d5), (0x113d7, 0x113d8), (0x113e1, 0x113e2), (0x116d0, 0x116e3),
    (0x11bc0, 0x11be1), (0x11bf0, 0x11bf9), (0x11f5a, 0x11f5a), (0x13460, 0x143fa),
    (0x16100, 0x16139), (0x16d40, 0x16d79), (0x18cff, 0x18cff), (0x1cc00, 0x1ccf9),
    (0x1cd00, 0x1ceb3), (0x1e5d0, 0x1e5fa), (0x1e5ff, 0x1e5ff), (0x1f8b2, 0x1f8bb),
    (0x1f8c0, 0x1f8c1), (0x1fa89, 0x1fa89), (0x1fa8f, 0x1fa8f), (0x1fabe, 0x1fabe),
    (0x1fac6, 0x1fac6), (0x1fadc, 0x1fadc), (0x1fadf, 0x1fadf), (0x1fae9, 0x1fae9),
    (0x1fbcb, 0x1fbef), (0x2ebf0, 0x2ee5d),
];

/// Ruby's `String#inspect`. It escapes characters its Unicode version doesn't
/// have, which for Ruby 3.4 is 15.0. Another Ruby may print more of them.
pub fn inspect(text: &str) -> String {
    static PRINTABLE: LazyLock<RubyRegex> =
        LazyLock::new(|| RubyRegex::new(r"\A[[:print:]]\z").expect("the pattern is fixed"));
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let escape = match c {
            '"' => "\\\"",
            '\\' => "\\\\",
            '#' if chars.peek().is_some_and(|next| "{$@".contains(*next)) => "\\#",
            ' '..='~' => {
                out.push(c);
                continue;
            }
            '\n' => "\\n",
            '\t' => "\\t",
            '\r' => "\\r",
            '\x1b' => "\\e",
            '\x07' => "\\a",
            '\x08' => "\\b",
            '\x0b' => "\\v",
            '\x0c' => "\\f",
            _ if !is_since_ruby_3_4(c) && PRINTABLE.is_match(c.encode_utf8(&mut [0; 4])) => {
                out.push(c);
                continue;
            }
            _ => {
                out.push_str(&match u32::from(c) {
                    code @ ..=0xffff => format!("\\u{code:04X}"),
                    code => format!("\\u{{{code:X}}}"),
                });
                continue;
            }
        };
        out.push_str(escape);
    }
    out.push('"');
    out
}

/// Ruby's `Symbol#inspect`.
pub fn inspect_symbol(name: &str) -> String {
    let quoted = inspect(name);
    // What a symbol without quotes has in it must be printable.
    match is_plain_symbol(name) && (name.is_ascii() || quoted[1..quoted.len() - 1] == *name) {
        true => format!(":{name}"),
        false => format!(":{quoted}"),
    }
}

fn is_plain_symbol(name: &str) -> bool {
    const OPERATORS: [&str; 28] = [
        "!", "!=", "!~", "%", "&", "*", "**", "+", "+@", "-", "-@", "/", "<", "<<", "<=", "<=>",
        "==", "===", "=~", ">", ">=", ">>", "[]", "[]=", "^", "`", "|", "~",
    ];
    let is_start = |c: char| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii();
    let is_word = |word: &str| {
        word.starts_with(is_start) && word.chars().all(|c| is_start(c) || c.is_ascii_digit())
    };
    if let Some(global) = name.strip_prefix('$') {
        let is_digits = !global.is_empty() && global.bytes().all(|byte| byte.is_ascii_digit());
        let is_option = global.strip_prefix('-').is_some_and(|option| {
            let mut chars = option.chars();
            let is_letter = |c: char| is_start(c) || c.is_ascii_digit();
            chars.next().is_some_and(is_letter) && chars.next().is_none()
        });
        let is_special = global.len() == 1 && "~*$?!@/\\;,.=:<>\"&`'+".contains(global);
        return is_word(global) || is_digits || is_option || is_special;
    }
    if let Some(variable) = name.strip_prefix('@') {
        return is_word(variable.strip_prefix('@').unwrap_or(variable));
    }
    OPERATORS.contains(&name) || is_word(name.strip_suffix(['?', '!', '=']).unwrap_or(name))
}

fn is_since_ruby_3_4(c: char) -> bool {
    let c = u32::from(c);
    SINCE_RUBY_3_4
        .iter()
        .any(|&(first, last)| (first..=last).contains(&c))
}

/// A literal for the string: in single quotes unless it needs double ones.
pub fn to_string_literal(text: &str) -> String {
    let is_plain =
        |byte: u8| matches!(byte, b' '..=b'~') && !matches!(byte, b'"' | b'#' | b'\'' | b'\\');
    if text.bytes().all(is_plain) {
        let mut literal = String::with_capacity(text.len() + 2);
        literal.extend(["'", text, "'"]);
        return literal;
    }
    let inspected = inspect(text);
    let inside = inspected[1..inspected.len() - 1].replace("\\\"", "\"");
    if double_quotes_required(&inside) {
        return inspected;
    }
    // `\"` stays as it is: RuboCop doesn't double a backslash before a quote.
    let text = text.replace('\\', "\\\\").replace("\\\"", "\"");
    format!("'{text}'")
}

/// The `send` that has this as its receiver.
pub fn sent_to(receiver: Node<'_>) -> Option<Node<'_>> {
    let call = receiver.parent().filter(|it| it.kind() == Kind::Send)?;
    call.receiver()?.is(receiver).then_some(call)
}

/// The name of a block's only parameter: `a`, `_1` or `it`.
pub fn only_parameter(block: Node<'_>) -> Option<&str> {
    match block.kind() {
        Kind::Block => {
            let mut parameters = block.arguments();
            let only = parameters.next().filter(|_| parameters.is_empty())?;
            only.name().filter(|_| only.kind() == Kind::Arg)
        }
        Kind::Numblock => {
            let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
            block.slots().any(is_one).then_some("_1")
        }
        _ => Some("it"),
    }
}

/// The names of a block's two parameters, if it has no other: `a, b` or `_1, _2`.
pub fn two_parameters(block: Node<'_>) -> Option<(&str, &str)> {
    if block.kind() == Kind::Numblock {
        let is_two = |slot| matches!(slot, Slot::Value(Literal::Int(2)));
        return block.slots().any(is_two).then_some(("_1", "_2"));
    }
    let args = block.args().filter(|_| block.kind() == Kind::Block)?;
    let mut names = args.children().map(|it| match it.kind() {
        Kind::Arg => it.name(),
        _ => None,
    });
    let both = (names.next()??, names.next()??);
    names.next().is_none().then_some(both)
}

/// rubocop-ast's `pure?`: whether the code does nothing but have a value, as far as that is certain.
pub fn is_pure(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        Const | Cvar | Defined | False | Float | Gvar | Int | Ivar | Lvar | Nil | Str | Sym
        | True | Regopt => true,
        And | Array | Begin | Case | Dstr | Dsym | Eflipflop | Ensure | Erange | For | Hash
        | If | Iflipflop | Irange | Kwbegin | Or | Pair | Regexp | Until | UntilPost | When
        | While | WhilePost => node.children().all(is_pure),
        _ => false,
    }
}

/// `Enumerable.instance_methods`, the same in Ruby 3.1 to 4.0, and `each`.
pub const ENUMERABLE: [&str; 62] = [
    "all?",
    "any?",
    "chain",
    "chunk",
    "chunk_while",
    "collect",
    "collect_concat",
    "compact",
    "count",
    "cycle",
    "detect",
    "drop",
    "drop_while",
    "each",
    "each_cons",
    "each_entry",
    "each_slice",
    "each_with_index",
    "each_with_object",
    "entries",
    "filter",
    "filter_map",
    "find",
    "find_all",
    "find_index",
    "first",
    "flat_map",
    "grep",
    "grep_v",
    "group_by",
    "include?",
    "inject",
    "lazy",
    "map",
    "max",
    "max_by",
    "member?",
    "min",
    "min_by",
    "minmax",
    "minmax_by",
    "none?",
    "one?",
    "partition",
    "reduce",
    "reject",
    "reverse_each",
    "select",
    "slice_after",
    "slice_before",
    "slice_when",
    "sort",
    "sort_by",
    "sum",
    "take",
    "take_while",
    "tally",
    "to_a",
    "to_h",
    "to_set",
    "uniq",
    "zip",
];

/// The only one of these nodes
pub fn only<'a>(mut nodes: Children<'a>) -> Option<Node<'a>> {
    nodes.next().filter(|_| nodes.is_empty())
}

/// `value` of a `dstr`, which has its interpolations as written.
pub fn interpolated_text(string: Node<'_>) -> Option<String> {
    let part = |it: Node<'_>| match it.kind() {
        Kind::Str => it.str_value().map(str::to_owned),
        Kind::Dstr => interpolated_text(it),
        _ => Some(it.source().to_owned()),
    };
    let parts = string.children().filter(|_| string.kind() == Kind::Dstr);
    let parts: Vec<String> = parts.map(part).collect::<Option<_>>()?;
    (!parts.is_empty()).then(|| parts.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from Ruby 3.4.
    #[test]
    fn inspects_as_ruby_does() {
        for (text, expected) in [
            (
                "\x01\x7f\x1b\x07\x08\x0b\x0c\0",
                r#""\u0001\u007F\e\a\b\v\f\u0000""#,
            ),
            ("\u{e9}\u{1f600}\u{e000}", "\"\u{e9}\u{1f600}\u{e000}\""),
            ("\u{2028}\u{378}\u{10ffff}", r#""\u2028\u0378\u{10FFFF}""#),
            ("\u{1fae9}", r#""\u{1FAE9}""#),
            (r##"#{a} #$a #a \ ""##, r##""\#{a} \#$a #a \\ \"""##),
        ] {
            assert_eq!(inspect(text), expected);
        }
    }

    /// Recorded from Ruby 3.4.
    #[test]
    #[rustfmt::skip]
    fn inspects_symbols_as_ruby_does() {
        for (name, expected) in [
            ("a", ":a"),
            ("aB1", ":aB1"),
            ("é", ":é"),
            ("日本", ":日本"),
            ("a?", ":a?"),
            ("a!", ":a!"),
            ("a=", ":a="),
            ("a?=", ":\"a?=\""),
            ("a==", ":\"a==\""),
            ("?", ":\"?\""),
            ("=", ":\"=\""),
            ("", ":\"\""),
            ("1a", ":\"1a\""),
            ("_", ":_"),
            ("A=", ":A="),
            ("é?", ":é?"),
            ("a b", ":\"a b\""),
            ("a-b", ":\"a-b\""),
            ("@a", ":@a"),
            ("@1", ":\"@1\""),
            ("@", ":\"@\""),
            ("@@a", ":@@a"),
            ("@@", ":\"@@\""),
            ("@a=", ":\"@a=\""),
            ("@a?", ":\"@a?\""),
            ("$a", ":$a"),
            ("$a=", ":\"$a=\""),
            ("$1", ":$1"),
            ("$12", ":$12"),
            ("$1a", ":\"$1a\""),
            ("$-w", ":$-w"),
            ("$-", ":\"$-\""),
            ("$-ww", ":\"$-ww\""),
            ("$~", ":$~"),
            ("$;", ":$;"),
            ("$%", ":\"$%\""),
            ("$", ":\"$\""),
            ("$é", ":$é"),
            ("!", ":!"),
            ("!=", ":!="),
            ("!~", ":!~"),
            ("!@", ":\"!@\""),
            ("+@", ":+@"),
            ("-@", ":-@"),
            ("~@", ":\"~@\""),
            ("+", ":+"),
            ("**", ":**"),
            ("***", ":\"***\""),
            ("[]", ":[]"),
            ("[]=", ":[]="),
            ("[]?", ":\"[]?\""),
            ("`", ":`"),
            ("&&", ":\"&&\""),
            ("=~", ":=~"),
            ("=", ":\"=\""),
            ("==", ":=="),
            ("===", ":==="),
            ("<=>", ":<=>"),
            ("..", ":\"..\""),
            ("nil", ":nil"),
            ("class", ":class"),
            ("a\nb", ":\"a\\nb\""),
            ("#{a}", ":\"\\#{a}\""),
            ("\u{2028}", ":\"\\u2028\""),
            ("a\u{2028}", ":\"a\\u2028\""),
            ("😀", ":😀"),
            ("a\"b", ":\"a\\\"b\""),
            ("a'b", ":\"a'b\""),
            ("a\\b", ":\"a\\\\b\""),
            ("::", ":\"::\""),
            ("self", ":self"),
            ("A", ":A"),
            ("A?", ":A?"),
            ("$_", ":$_"),
            ("$\"", ":$\""),
            ("$\\", ":$\\"),
        ] {
            assert_eq!(inspect_symbol(name), expected);
        }
    }

    /// Recorded from RuboCop's `to_string_literal`.
    #[test]
    fn literals_have_single_quotes_if_they_can() {
        for (text, expected) in [
            ("a b", "'a b'"),
            ("", "''"),
            ("it's", r#""it's""#),
            ("a\nb", r#""a\nb""#),
            (r#"a"b"#, r#"'a"b'"#),
            ("#{a}", r##""\#{a}""##),
            ("a#b", "'a#b'"),
            (r"\", r"'\\'"),
        ] {
            assert_eq!(to_string_literal(text), expected);
        }
    }

    #[test]
    fn backslashes_count_by_twos() {
        for (source, required) in [
            (r#""a""#, false),
            (r#""it's""#, true),
            (r#""\n""#, true),
            (r#""\\n""#, false),
            (r#""\\\n""#, true),
            (r#""\"""#, false),
            (r"\", true),
        ] {
            assert_eq!(double_quotes_required(source), required, "{source}");
        }
    }
}
