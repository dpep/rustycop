//! Methods of `File` and other classes that a cop calls by name.

use super::ir::{Place, Static};
use super::regex::Regex;
use super::run::{Flow, Run, in_order};
use super::value::{List, RegexRef, Value};
use crate::source::TokenKind;
use crate::tree::Ast;
use std::rc::Rc;

impl<'r> Run<'r, '_, '_> {
    pub(super) fn on_class(&self, what: Static, args: &[Value<'r>], at: Place) -> Flow<'r> {
        Ok(match (what, args) {
            (Static::NewRange, [Value::Buffer, Value::Int(from), Value::Int(to)]) => {
                let ends = (self.byte_at(*from), self.byte_at(*to));
                let span = match ends {
                    (Some(from), Some(to)) => in_order(from, to),
                    _ => None,
                };
                match span {
                    Some(span) => Value::Range(span),
                    None => return self.escape(at, "a range that isn't in the file"),
                }
            }
            (Static::BeginsLine, [Value::Range(span)]) => {
                let source = self.source();
                let line = source.line_span(source.line(span.start)).start;
                let before = &source.text()[line as usize..span.start as usize];
                let is_first = source.text()[span.start as usize..]
                    .starts_with(|c: char| !matches!(c, ' ' | '\t'..='\r' | '\0'));
                Value::Bool(is_first && before.chars().all(|c| matches!(c, ' ' | '\t'..='\r')))
            }
            (Static::LeadingLines, []) => {
                let tokens = self.ast.map_or(&[][..], Ast::tokens);
                let code = tokens.iter().find(|token| token.kind != TokenKind::Comment);
                let count = code.map_or(usize::MAX, |code| {
                    self.source().line(code.span.start) as usize - 1
                });
                self.charge(tokens.len(), at)?;
                Value::array(self.lines().take(count).map(Value::str))
            }
            (Static::LastMatch, []) => match &*self.last_match.borrow() {
                Some(found) => Value::Match(Rc::clone(found)),
                None => return self.escape(at, "`Regexp.last_match`"),
            },
            (Static::EnumerableMethods, []) => {
                let names = ENUMERABLE.iter().map(|name| Value::sym(name));
                Value::Partly(List::new(names.collect()))
            }
            (Static::NewLvar, [Value::Sym(name)]) => Value::Lvar(name.clone()),
            (Static::ReadMagic, [Value::Str(line)]) => Value::Magic(line.clone()),
            (Static::ToArray, [Value::Nil]) => Value::list(Vec::new()),
            (Static::ToArray, [list @ Value::Array(_)]) => list.clone(),
            (Static::ToArray, [Value::Set(list)]) => Value::list(list.to_vec()),
            (
                Static::ToArray,
                [
                    one @ (Value::Str(_)
                    | Value::Sym(_)
                    | Value::Int(_)
                    | Value::Bool(_)
                    | Value::Regex(_)),
                ],
            ) => Value::list(vec![one.clone()]),
            (Static::ToInteger, [Value::Int(value)]) => Value::Int(*value),
            (Static::Basename, [Value::Str(path)]) => Value::string(basename(path)),
            (Static::Basename, [Value::Str(path), Value::Str(suffix)]) => {
                let name = basename(path);
                let cut = match &**suffix {
                    ".*" => name.strip_suffix(extname(name)),
                    suffix => name.strip_suffix(suffix),
                };
                Value::string(cut.filter(|cut| !cut.is_empty()).unwrap_or(name))
            }
            (Static::Extname, [Value::Str(path)]) => Value::string(extname(basename(path))),
            (Static::Dirname, [Value::Str(path)]) => {
                let trimmed = path.trim_end_matches('/');
                Value::string(match trimmed.rsplit_once('/') {
                    _ if trimmed.is_empty() => {
                        if path.is_empty() {
                            "."
                        } else {
                            "/"
                        }
                    }
                    None => ".",
                    Some((dir, _)) => match dir.trim_end_matches('/') {
                        "" => "/",
                        dir => dir,
                    },
                })
            }
            (Static::JoinPath, parts) => {
                let list = match parts {
                    [Value::Array(list)] => Some(list.to_vec()),
                    _ => None,
                };
                let parts = list.as_deref().unwrap_or(parts);
                let mut path = String::new();
                for (n, part) in parts.iter().enumerate() {
                    let Value::Str(part) = part else {
                        return self.escape(at, format!("`File.join` of {}", part.class_name()));
                    };
                    if n > 0 {
                        if part.starts_with('/') {
                            path.truncate(path.trim_end_matches('/').len());
                        } else if !path.ends_with('/') {
                            path.push('/');
                        }
                    }
                    path.push_str(part);
                }
                Value::string(path)
            }
            (Static::EscapeRegexp, [Value::Str(text)]) => {
                let mut out = String::new();
                for c in text.chars() {
                    let letter = match c {
                        '\n' => 'n',
                        '\t' => 't',
                        '\r' => 'r',
                        '\u{b}' => 'v',
                        '\u{c}' => 'f',
                        c if " #$()*+-.?[\\]^{|}".contains(c) => c,
                        c => {
                            out.push(c);
                            continue;
                        }
                    };
                    out.extend(['\\', letter]);
                }
                Value::string(out)
            }
            (Static::NewRegexp, [regex @ Value::Regex(_)]) => regex.clone(),
            (Static::NewRegexp, [Value::Str(source)]) => {
                self.charge(source.len() * 16, at)?;
                match Regex::new(source, "") {
                    Ok(regex) => Value::Regex(RegexRef::Own(Rc::new(regex))),
                    Err(what) => return self.escape(at, what),
                }
            }
            (Static::JoinRegexp, [Value::Str(flags), parts @ ..]) => {
                let mut source = String::new();
                for part in parts {
                    match part {
                        Value::Regex(regex) => source.push_str(&regex.to_s()),
                        part => source.push_str(&self.to_s(part, at)?),
                    }
                }
                self.charge(source.len() * 16, at)?;
                match Regex::new(&source, flags) {
                    Ok(regex) => Value::Regex(RegexRef::Own(Rc::new(regex))),
                    Err(what) => return self.escape(at, what),
                }
            }
            (Static::FullPath, [Value::Str(path)])
                if path.starts_with('/')
                    && !path
                        .split('/')
                        .skip(1)
                        .any(|name| matches!(name, "" | "." | "..")) =>
            {
                Value::Str(path.clone())
            }
            (Static::ExcludesFile, [Value::Str(path)]) if path.starts_with('/') => {
                Value::Bool(self.settings.excludes(path))
            }
            (_, args) => {
                let classes: Vec<_> = args.iter().map(Value::class_name).collect();
                return self.escape(at, format!("this with {}", classes.join(", ")));
            }
        })
    }
}

/// What `Enumerable` has in Ruby 2.7 with `set`. Later ones have more, and so may a
/// project's gems.
const ENUMERABLE: [&str; 60] = [
    "all?",
    "any?",
    "chain",
    "chunk",
    "chunk_while",
    "collect",
    "collect_concat",
    "count",
    "cycle",
    "detect",
    "drop",
    "drop_while",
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

fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rsplit_once('/') {
        _ if trimmed.is_empty() => {
            if path.is_empty() {
                ""
            } else {
                "/"
            }
        }
        Some((_, name)) => name,
        None => trimmed,
    }
}

/// Of a name without directories. A dot at the start isn't one.
fn extname(name: &str) -> &str {
    let after_dots = name.trim_start_matches('.');
    after_dots.rfind('.').map_or("", |at| &after_dots[at..])
}
