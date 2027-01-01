#!/usr/bin/env python3
"""Writes src/tree/prism/syntax.rs from Prism's own description of its tree.

    script/tree/generate_syntax.py path/to/ruby-prism-VERSION/vendor/prism-VERSION/config.json

Run it after moving the ruby-prism-sys pin, on the config.json in the ruby-prism
crate of the same version.
"""
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "src/tree/prism/syntax.rs"


def snake(name):
    return re.sub(r"(?<!^)([A-Z])", r"_\1", name).lower()


CONFIG = json.loads(pathlib.Path(sys.argv[1]).read_text())
NODES = {n["name"]: n for n in CONFIG["nodes"]}


# What each Prism token means to a cop. Names missing here are operators.
TOKENS = {
    "Comment": "COMMENT EMBDOC_BEGIN EMBDOC_LINE EMBDOC_END",
    "Newline": "NEWLINE NEWLINE_TERMINATOR",
    "Semicolon": "SEMICOLON",
    "Comma": "COMMA",
    "Dot": "DOT",
    "SafeNavigation": "AMPERSAND_DOT",
    "ColonColon": "COLON_COLON UCOLON_COLON",
    "Colon": "COLON",
    "Question": "QUESTION_MARK",
    "LeftParen": "PARENTHESIS_LEFT PARENTHESIS_LEFT_GROUPING",
    "LeftArgParen": "PARENTHESIS_LEFT_PARENTHESES",
    "RightParen": "PARENTHESIS_RIGHT",
    "LeftArrayBracket": "BRACKET_LEFT_ARRAY",
    "LeftIndexBracket": "BRACKET_LEFT",
    "RightBracket": "BRACKET_RIGHT",
    "LeftHashBrace": "BRACE_LEFT_HASH",
    "LeftBlockBrace": "BRACE_LEFT LAMBDA_BEGIN",
    "LeftArgBrace": "BRACE_LEFT_ARGUMENT",
    "RightBrace": "BRACE_RIGHT",
    "Pipe": "PIPE",
    "HashRocket": "EQUAL_GREATER",
    "Equal": "EQUAL",
    "Range": "DOT_DOT DOT_DOT_DOT",
    "BeginlessRange": "UDOT_DOT UDOT_DOT_DOT",
    "Lambda": "MINUS_GREATER",
    "PrefixOperator": "UAMPERSAND UMINUS UMINUS_NUM UPLUS USTAR USTAR_STAR",
    "ModifierKeyword": "KEYWORD_IF_MODIFIER KEYWORD_UNLESS_MODIFIER KEYWORD_WHILE_MODIFIER "
                       "KEYWORD_UNTIL_MODIFIER KEYWORD_RESCUE_MODIFIER",
    "Identifier": "IDENTIFIER METHOD_NAME",
    "Constant": "CONSTANT",
    "Variable": "INSTANCE_VARIABLE CLASS_VARIABLE GLOBAL_VARIABLE BACK_REFERENCE NUMBERED_REFERENCE",
    "Label": "LABEL",
    "Number": "INTEGER INTEGER_IMAGINARY INTEGER_RATIONAL INTEGER_RATIONAL_IMAGINARY "
              "FLOAT FLOAT_IMAGINARY FLOAT_RATIONAL FLOAT_RATIONAL_IMAGINARY",
    "Character": "CHARACTER_LITERAL",
    "StringBegin": "STRING_BEGIN",
    "StringContent": "STRING_CONTENT",
    "StringEnd": "STRING_END",
    "LabelEnd": "LABEL_END",
    "HeredocBegin": "HEREDOC_START",
    "HeredocEnd": "HEREDOC_END",
    "RegexpBegin": "REGEXP_BEGIN",
    "RegexpEnd": "REGEXP_END",
    "CommandBegin": "XSTRING_BEGIN PERCENT_LOWER_X",
    "SymbolBegin": "SYMBOL_BEGIN",
    "PercentArrayBegin": "PERCENT_LOWER_I PERCENT_LOWER_W PERCENT_UPPER_I PERCENT_UPPER_W",
    "WordSeparator": "WORDS_SEP WORDS_SEP_IMPLICIT",
    "InterpolationBegin": "EMBEXPR_BEGIN EMBVAR",
    "InterpolationEnd": "EMBEXPR_END",
}
SKIPPED = {"EOF", "IGNORED_NEWLINE", "__END__"}


def token_kind(name):
    for kind, names in TOKENS.items():
        if name in names.split():
            return kind
    if name.startswith("KEYWORD_"):
        return "Keyword"
    return "OpAssign" if name.endswith("_EQUAL") and name not in COMPARISONS else "Operator"


# `*_EQUAL` tokens that assign nothing. BRACKET_LEFT_RIGHT_EQUAL is the `[]=` of a `def`.
COMPARISONS = {"EQUAL_EQUAL", "EQUAL_EQUAL_EQUAL", "BANG_EQUAL", "LESS_EQUAL", "GREATER_EQUAL",
               "BRACKET_LEFT_RIGHT_EQUAL"}


def short_name(name):
    """`Self` is taken in Rust."""
    return {"SelfNode": "SelfRef"}.get(name, name.removesuffix("Node"))


def accessor(field):
    name, kind = field["name"], field.get("kind")
    raw = f"self.0.{name}"
    typed = kind if isinstance(kind, str) and kind in NODES else None
    short = short_name(typed) if typed else None
    match field["type"]:
        case "node":
            made = f"unsafe {{ syn({raw}.cast()) }}"
            if typed:
                return f"{short}<'p>", f"unsafe {{ {short}(&*{raw}) }}"
            return "Syn<'p>", made
        case "node?":
            if typed:
                return f"Option<{short}<'p>>", f"unsafe {{ {raw}.as_ref() }}.map({short})"
            return "Option<Syn<'p>>", f"unsafe {{ opt({raw}.cast()) }}"
        case "node[]":
            return "List<'p>", f"List(&self.0.{name})"
        case "constant":
            return "u32", raw
        case "location":
            return "Span", f"span({raw})"
        case "location?":
            return "Option<Span>", f"opt_span({raw})"
        case "string":
            return "&'p [u8]", f"unsafe {{ bytes(&self.0.{name}) }}"
        case "integer":
            return "Digits<'p>", f"Digits(&self.0.{name})"
        case "double":
            return "f64", raw
        case "uint8":
            return "u8", raw
        case "uint32":
            return "u32", raw
        case "constant?":
            return "Option<u32>", f"opt_id({raw})"
        case "constant[]":
            return None
        case other:
            raise ValueError(f"{name}: {other}")


def main():
    lines = [
        "// Generated by script/tree/generate_syntax.py from Prism's config.json. Do not edit.",
        "//",
        "// SAFETY, for every block below: a wrapper holds a reference into a live",
        "// Prism arena, and Prism fills each pointer field as its config.json says:",
        "// required nodes are never null, and typed fields point at that struct.",
        "#![allow(clippy::undocumented_unsafe_blocks, clippy::unnecessary_cast)]",
        "",
        "use super::{Digits, List, Span, Syn, bytes, opt, opt_id, opt_span, span, syn};",
        "use crate::source::TokenKind;",
        "use ruby_prism_sys::*;",
        "",
        "/// Every Prism node, so that a `match` over it can't forget one.",
        "#[derive(Clone, Copy)]",
        "pub(in crate::tree) enum Any<'p> {",
    ]
    names = [short_name(n) for n in NODES]
    lines += [f"    {n}({n}<'p>)," for n in names]
    lines += [
        "}",
        "",
        "impl<'p> Syn<'p> {",
        "    pub(in crate::tree) fn any(self) -> Any<'p> {",
        "        let raw: *const pm_node_t = self.0;",
        "        unsafe {",
        "            match self.0.type_ {",
    ]
    for number, name in enumerate(NODES, 1):
        short = short_name(name)
        lines.append(f"                {number} => Any::{short}({short}(&*raw.cast())),")
    lines += [
        '                other => unreachable!("Prism node type {other}"),',
        "            }",
        "        }",
        "    }",
        "}",
    ]
    for name, node in NODES.items():
        short = short_name(name)
        struct = f"pm_{snake(name)}"
        # Structs with no fields of their own are still distinct C types.
        lines += ["", "#[derive(Clone, Copy)]",
                  f"pub(in crate::tree) struct {short}<'p>(pub(super) &'p {struct});", "",
                  f"impl<'p> From<{short}<'p>> for Syn<'p> {{",
                  f"    fn from(node: {short}<'p>) -> Syn<'p> {{", "        Syn(&node.0.base)", "    }", "}"]
        methods = [(f["name"], accessor(f)) for f in node.get("fields", [])]
        methods = [(n, a) for n, a in methods if a]
        lines += ["", "#[allow(dead_code)]", f"impl<'p> {short}<'p> {{",
                  "    pub(in crate::tree) fn span(self) -> Span {", "        span(self.0.base.location)", "    }",
                  "    pub(in crate::tree) fn flags(self) -> u16 {", "        self.0.base.flags", "    }"]
        for field, (kind, body) in methods:
            lines += [f"    pub(in crate::tree) fn {field}(self) -> {kind} {{", f"        {body}", "    }"]
        lines.append("}")
    kinds = [None if t["name"] in SKIPPED else token_kind(t["name"]) for t in CONFIG["tokens"]]
    lines += ["", "/// By Prism token number; `None` is a token no cop wants.",
              f"pub(super) const TOKEN_KINDS: [Option<TokenKind>; {len(kinds) + 1}] = [", "    None,"]
    lines += [f"    {f'Some(TokenKind::{k})' if k else 'None'}," for k in kinds]
    lines.append("];")
    OUT.write_text("\n".join(lines) + "\n")
    subprocess.check_call(["rustfmt", "--edition", "2024", OUT])


main()
