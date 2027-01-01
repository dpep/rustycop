//! What cops ask of nodes, their `loc`, ranges, and the file. Follows
//! rubocop-ast 1.54 and parser 3.3.

use super::facts::{Kinds, locations_with, nodes_of_type, nodes_with};
use super::methods::{Args, Method};
use super::offsets::Offsets;
use super::run::{Flow, Run, in_order};
use super::value::{Dict, List, Value};
use crate::source::Span;
use crate::tree::{Kind, Node, Part};

type Found<'r> = Flow<'r, Option<Value<'r>>>;

impl<'r> Run<'r, '_, '_> {
    pub(super) fn node(&self, method: Method, node: Node<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        let kind = node.kind();
        let kinds = nodes_with(method.name());
        if method == Method::RespondsTo {
            return self.node_with_args(method, node, x);
        }
        if !kinds.contains(kind) {
            return Ok(None);
        }
        // `args` passes what an Array has on to its children.
        if kinds == Kinds::of(&[Kind::Args]) {
            let children = List::frozen(node.slots().map(Value::from).collect());
            return self.array(method, &children, x);
        }
        if let Some(value) = self.walk(method, node, x)? {
            return Ok(Some(value));
        }
        if !x.is_bare() {
            return self.node_with_args(method, node, x);
        }
        if has_no_loc(node) {
            match method {
                Method::Loc | Method::Location => return Ok(Some(Value::Nil)),
                Method::Source | Method::SourceRange | Method::LineCount => return Ok(None),
                _ => {}
            }
        }
        let slots = || Value::Array(List::frozen(node.slots().map(Value::from).collect()));
        let slot = |n: usize| node.slots().nth(n).map_or(Value::Nil, Value::from);
        let lines = |line: fn(Node<'r>) -> u32| {
            let value = || Value::Int(i64::from(line(node)));
            node.has_span().then(value)
        };
        Ok(Some(match method {
            Method::Type => Value::sym(kind.name()),
            // Of no types.
            Method::IsType => Value::Bool(false),
            Method::Parent => Value::node(node.parent()),
            Method::Children | Method::ToA => {
                self.charge(node.children().count(), x.call.at)?;
                slots()
            }
            Method::ChildNodes => Value::array(node.children().map(Value::Node)),
            Method::Source if node.has_span() => Value::str(node.source()),
            Method::Source => Value::Nil,
            Method::SourceRange => Value::range(node.has_span().then(|| node.span())),
            Method::Loc | Method::Location => Value::Location(node),
            Method::FirstLine => return Ok(lines(Node::first_line)),
            Method::LastLine => return Ok(lines(Node::last_line)),
            Method::LineCount if node.has_span() => Value::Int(i64::from(node.line_count())),
            Method::LineCount => Value::Int(0),
            Method::Receiver => Value::node(node.receiver()),
            Method::CalledName => node.method_name().map_or(Value::Nil, Value::sym),
            Method::Arguments => match kind {
                Kind::Def | Kind::Defs | Kind::Block => Value::node(node.args()),
                _ => Value::nodes(node.arguments()),
            },
            Method::FirstArgument => Value::node(node.first_argument()),
            Method::LastArgument => Value::node(node.last_argument()),
            Method::Body => match kind {
                Kind::Case | Kind::CaseMatch | Kind::Ensure | Kind::Kwbegin => return Ok(None),
                _ => Value::node(node.body()),
            },
            Method::Selector => Value::range(node.selector()),
            Method::BlockNode => Value::node(node.block_node()),
            Method::SendNode => Value::node(node.send_node()),
            Method::DefModifier => Value::node(node.def_modifier()),
            Method::Condition => Value::node(node.condition()),
            Method::Branches => Value::array(node.branches().into_iter().map(Value::node)),
            Method::Branch if kind == Kind::Ensure => slot(1),
            Method::IfBranch => Value::node(node.if_branch()),
            Method::ElseBranch => Value::node(node.else_branch()),
            Method::Keyword => match (kind, node.keyword()) {
                (Kind::If, None) => Value::str(""),
                (_, Some(word)) => Value::str(word),
                _ => return Ok(None),
            },
            Method::Conditions if kind == Kind::When => Value::nodes(node.conditions()),
            Method::Operator => match (kind, node.operator()) {
                (Kind::OpAsgn | Kind::OrAsgn | Kind::AndAsgn, Some(name)) => Value::sym(name),
                (_, Some(text)) => Value::str(text),
                _ => return Ok(None),
            },
            Method::Lhs => match kind {
                Kind::Lvasgn | Kind::Ivasgn | Kind::Cvasgn | Kind::Gvasgn => slot(0),
                Kind::Casgn => slot(1),
                _ => Value::node(node.lhs()),
            },
            Method::Rhs | Method::Expression => Value::node(node.rhs()),
            Method::Name => match kind {
                Kind::Casgn => slot(1),
                Kind::OpAsgn | Kind::OrAsgn | Kind::AndAsgn => {
                    let target = node.lhs().filter(|target| {
                        target.kind().is_call() || nodes_with("name").contains(target.kind())
                    });
                    match target.and_then(Node::name) {
                        Some(name) => Value::sym(name),
                        None => return Ok(None),
                    }
                }
                _ => slot(0),
            },
            Method::ShortName => slot(1),
            Method::Namespace => slot(0),
            Method::ArgumentList if matches!(kind, Kind::Args | Kind::Block) => {
                let list = match kind {
                    Kind::Block => node.args(),
                    _ => Some(node),
                };
                let all = list.into_iter().flat_map(Node::descendants);
                Value::nodes(all.filter(|node| Kind::ARGUMENT.contains(&node.kind())))
            }
            Method::EachPair if kind == Kind::Hash => {
                Value::Each(node.pairs().map(Value::Node).collect())
            }
            Method::ConstName => node.const_name().map_or(Value::Nil, Value::string),
            Method::Identifier => Value::node(node.identifier()),
            Method::ParentClass => Value::node(node.parent_class()),
            // `**a` is its own key and value.
            Method::Key | Method::Value
                if matches!(kind, Kind::Kwsplat | Kind::ForwardedKwrestarg) =>
            {
                Value::Node(node)
            }
            Method::Value if kind == Kind::Pair => slot(1),
            Method::Value if kind == Kind::Dstr => match dstr_value(node) {
                Some(text) => {
                    self.allow_size(text.len(), x.call.at)?;
                    Value::string(text)
                }
                None => return Ok(None),
            },
            Method::Key | Method::Value => slot(0),
            Method::StrContent if kind == Kind::Str => slot(0),
            Method::StrContent => Value::Nil,
            Method::Pairs => Value::array(node.pairs().map(Value::Node)),
            Method::Keys => Value::array(node.pairs().filter_map(Node::key).map(Value::Node)),
            Method::Values if kind == Kind::Hash => {
                Value::array(node.pairs().filter_map(Node::pair_value).map(Value::Node))
            }
            Method::Values if kind == Kind::Array => slots(),
            Method::Begin => slot(0),
            Method::End => slot(1),
            Method::IsEmpty => Value::Bool(node.first_child().is_none()),
            Method::IsDot => Value::Bool(node.loc_is(Part::Dot, ".")),
            Method::Ancestors => Value::array(node.ancestors().map(Value::Node)),
            Method::Descendants => {
                self.charge(node.descendants().count(), x.call.at)?;
                Value::array(node.descendants().map(Value::Node))
            }
            Method::SiblingIndex
            | Method::LeftSibling
            | Method::RightSibling
            | Method::LeftSiblings
            | Method::RightSiblings => self.siblings(method, node, x)?,
            Method::WhenBranches => Value::nodes(node.when_branches()),
            _ => return Ok(None),
        }))
    }

    fn siblings(&self, method: Method, node: Node<'r>, x: &Args<'_, 'r>) -> Flow<'r> {
        let (Some(parent), Some(index)) = (node.parent(), node.sibling_index()) else {
            return Ok(match method {
                Method::LeftSiblings | Method::RightSiblings => Value::nodes([]),
                _ => Value::Nil,
            });
        };
        self.charge(index, x.call.at)?;
        let slots = || parent.slots().map(Value::from);
        Ok(match method {
            Method::SiblingIndex => Value::Int(index as i64),
            Method::LeftSibling if index == 0 => Value::Nil,
            Method::LeftSibling => slots().nth(index - 1).unwrap_or(Value::Nil),
            Method::RightSibling => slots().nth(index + 1).unwrap_or(Value::Nil),
            Method::LeftSiblings => Value::Array(List::frozen(slots().take(index).collect())),
            _ => Value::Array(List::frozen(slots().skip(index + 1).collect())),
        })
    }

    fn node_with_args(&self, method: Method, node: Node<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        if !x.keywords.is_empty() || x.call.given.is_some() {
            return Ok(None);
        }
        Ok(Some(match (method, x.args) {
            (Method::RespondsTo, [Value::Sym(name)]) => {
                // Objects have more, which nobody noted.
                let kinds = nodes_with(name);
                if kinds == Kinds::default() {
                    return Ok(None);
                }
                Value::Bool(kinds.contains(node.kind()))
            }
            (Method::IsCalled, [Value::Sym(name) | Value::Str(name)]) => {
                Value::Bool(node.is_method(name))
            }
            (Method::IsCommand, [Value::Sym(name) | Value::Str(name)]) => {
                Value::Bool(node.receiver().is_none() && node.is_method(name))
            }
            (Method::IsType, types) => match types_of(types) {
                Some(types) => Value::Bool(types.contains(node.kind())),
                None => return Ok(None),
            },
            (Method::HasLoc, [Value::Sym(part)]) => match part_named(part) {
                Some(part) => Value::Bool(node.loc(part).is_some()),
                None => return Ok(None),
            },
            (Method::LocIs, [Value::Sym(part), Value::Str(text)]) => match part_named(part) {
                Some(part) => Value::Bool(node.loc_is(part, text)),
                None => return Ok(None),
            },
            _ => return Ok(None),
        }))
    }

    /// `each_ancestor` and its relatives, with the types they are to look for.
    fn walk(&self, method: Method, node: Node<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        if !x.keywords.is_empty() {
            return Ok(None);
        }
        if let Method::EachKey | Method::EachValue | Method::EachPair = method {
            let (Some(given), []) = (&x.call.given, x.args) else {
                return Ok(None);
            };
            let parts = |part: Node<'r>| match (node.kind(), method) {
                (Kind::Array, _) => vec![Value::Node(part)],
                (_, Method::EachKey) => vec![Value::node(part.key())],
                (_, Method::EachValue) => vec![Value::node(part.pair_value())],
                _ => vec![Value::node(part.key()), Value::node(part.pair_value())],
            };
            let is_pair = |part: &Node<'r>| node.kind() == Kind::Array || part.kind() == Kind::Pair;
            for part in node.children().filter(is_pair) {
                self.run_given(given, &parts(part), x.call.at, x.base)?;
            }
            return Ok(Some(Value::Node(node)));
        }
        let nodes: Box<dyn Iterator<Item = Node<'r>> + 'r> = match method {
            Method::EachAncestor => Box::new(node.ancestors()),
            Method::EachNode => Box::new(node.each_node()),
            Method::EachDescendant => Box::new(node.descendants()),
            Method::EachChildNode => Box::new(node.children()),
            _ => return Ok(None),
        };
        let Some(types) = types_of(x.args) else {
            return Ok(None);
        };
        let wants = |node: &Node<'r>| x.args.is_empty() || types.contains(node.kind());
        let mut found = Vec::new();
        for other in nodes {
            self.charge(1, x.call.at)?;
            if !wants(&other) {
                continue;
            }
            match &x.call.given {
                Some(given) => {
                    self.run_given(given, &[Value::Node(other)], x.call.at, x.base)?;
                }
                None => found.push(Value::Node(other)),
            }
        }
        Ok(Some(match &x.call.given {
            Some(_) => Value::Node(node),
            None => Value::Each(found.into()),
        }))
    }

    /// A method of `node.loc`.
    pub(super) fn location(&self, method: Method, node: Node<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        if let (Method::RespondsTo, [Value::Sym(name)], [], None) =
            (method, x.args, x.keywords, &x.call.given)
        {
            return Ok(has_location(node, name).map(Value::Bool));
        }
        if !x.is_bare() {
            return Ok(None);
        }
        let name = method.name();
        if let Some(part) = part_named(name) {
            if let Some(span) = node.loc(part) {
                return Ok(Some(Value::Range(span)));
            }
            // Ruby may have `nil` here, or no such method.
            let is_nil = has_location(node, name) == Some(true);
            return Ok(is_nil.then_some(Value::Nil));
        }
        if !node.has_span() {
            let is_nil = method == Method::Expression;
            return Ok(is_nil.then_some(Value::Nil));
        }
        match method {
            Method::Expression => Ok(Some(Value::Range(node.span()))),
            Method::Line
            | Method::FirstLine
            | Method::LastLine
            | Method::Column
            | Method::LastColumn => self.range(method, node.span(), x),
            _ => Ok(None),
        }
    }

    pub(super) fn range(&self, method: Method, span: Span, x: &Args<'_, 'r>) -> Found<'r> {
        let source = self.source();
        let int = |value: u32| Value::Int(i64::from(value));
        if x.call.given.is_some() {
            return Ok(None);
        }
        // Columns and offsets are counted in characters.
        self.charge(8, x.call.at)?;
        Ok(Some(match (method, x.args, x.keywords) {
            (Method::Source, [], []) => Value::str(source.slice(span)),
            (Method::Line | Method::FirstLine, [], []) => int(source.line(span.start)),
            (Method::LastLine, [], []) => int(source.line(span.end)),
            (Method::Column, [], []) => int(source.column(span.start)),
            (Method::LastColumn, [], []) => int(source.column(span.end)),
            (Method::BeginPos, [], []) => int(self.char_at(span.start)),
            (Method::EndPos, [], []) => int(self.char_at(span.end)),
            (Method::Size | Method::Length, [], []) => int(source.chars(span)),
            (Method::IsEmpty, [], []) => Value::Bool(span.is_empty()),
            (Method::Begin, [], []) => Value::Range(span.at_start()),
            (Method::End, [], []) => Value::Range(span.at_end()),
            (Method::SourceLine, [], []) => Value::str(source.line_text(source.line(span.start))),
            (Method::SourceBuffer, [], []) => Value::Buffer,
            (Method::Resize, [Value::Int(size)], []) => {
                let end = i64::from(self.char_at(span.start)).checked_add(*size);
                let end = end.and_then(|end| self.byte_at(end));
                match end.and_then(|end| in_order(span.start, end)) {
                    Some(span) => Value::Range(span),
                    None => return Ok(None),
                }
            }
            (Method::Intersect, [Value::Range(other)], []) => {
                let (start, end) = (span.start.max(other.start), span.end.min(other.end));
                match in_order(start, end) {
                    Some(span) => Value::Range(span),
                    None => return Ok(None),
                }
            }
            (Method::Contains, [Value::Range(other)], []) => {
                let (before, after) = (other.start.cmp(&span.start), span.end.cmp(&other.end));
                let least = if other.is_empty() { 2 } else { 1 };
                Value::Bool(before as i8 + after as i8 >= least)
            }
            (Method::Overlaps, [Value::Range(other)], []) => {
                let is_apart = if span.is_empty() && other.is_empty() {
                    span.start != other.start
                } else {
                    span.start >= other.end || other.start >= span.end
                };
                Value::Bool(!is_apart)
            }
            (Method::Join, [Value::Range(other)], []) => Value::Range(span.join(*other)),
            (Method::Is, texts, []) => {
                let mut is = false;
                for text in texts {
                    let Value::Str(text) = text else {
                        return Ok(None);
                    };
                    is |= **text == *source.slice(span);
                }
                Value::Bool(is)
            }
            (Method::With | Method::Adjust, [], keywords) => {
                let (mut start, mut end) = (span.start, span.end);
                for (name, value) in keywords {
                    let Value::Int(value) = value else {
                        return Ok(None);
                    };
                    let side = match *name {
                        "begin_pos" => &mut start,
                        "end_pos" => &mut end,
                        _ => return Ok(None),
                    };
                    let at = match method {
                        Method::With => Some(*value),
                        _ => value.checked_add(i64::from(self.char_at(*side))),
                    };
                    match at.and_then(|at| self.byte_at(at)) {
                        Some(at) => *side = at,
                        None => return Ok(None),
                    }
                }
                match in_order(start, end) {
                    Some(span) => Value::Range(span),
                    None => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }

    fn offsets(&self) -> &Offsets<'r> {
        self.offsets.get_or_init(|| Offsets::of(self.source()))
    }

    pub(super) fn char_at(&self, byte: u32) -> u32 {
        self.offsets().char_at(byte)
    }

    pub(super) fn byte_at(&self, char: i64) -> Option<u32> {
        self.offsets().byte_at(char)
    }

    /// A method of `processed_source` or its buffer.
    pub(super) fn file(&self, method: Method, of: &Value<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        if !x.keywords.is_empty() || x.call.given.is_some() {
            return Ok(None);
        }
        let source = self.source();
        // RuboCop has the whole path, whatever the command line says.
        let path = Some(source.path()).filter(|path| path.starts_with('/'));
        Ok(Some(match (of, method, x.args) {
            (Value::Source, Method::Buffer, []) => Value::Buffer,
            (Value::Source, Method::Ast, []) => Value::node(self.root),
            (Value::Source, Method::Path | Method::FilePath, []) => match path {
                Some(path) => Value::str(path),
                None => return Ok(None),
            },
            (Value::Source, Method::RubyVersion, []) => match self.settings.target_ruby() {
                Some(version) => Value::Float(version),
                None => return Ok(None),
            },
            // It has the line endings of the file on disk.
            (Value::Source, Method::RawSource, []) if source.raw() == source.text().as_bytes() => {
                Value::str(source.text())
            }
            // Without the word, there is no directive.
            (Value::Source, Method::DisabledLineRanges, [])
                if !source.text().contains("rubocop") =>
            {
                Value::Hash(Dict::new(Vec::new()))
            }
            (Value::Source, Method::Lines, []) => {
                self.charge(source.line_count() as usize, x.call.at)?;
                Value::Array(List::frozen(self.lines().map(Value::str).collect()))
            }
            (Value::Source, Method::At, [index @ Value::Int(_)]) => {
                self.charge(4, x.call.at)?;
                match self.index(index, source.code_line_count() as usize) {
                    Some(line) => Value::str(source.line_text(line as u32 + 1)),
                    None => Value::Nil,
                }
            }
            (Value::Source, Method::At, _) => {
                let lines = List::frozen(self.lines().map(Value::str).collect());
                self.charge(lines.len(), x.call.at)?;
                return self.array(Method::At, &lines, x);
            }
            (Value::Buffer, Method::Name, []) => match path {
                Some(path) => Value::str(path),
                None => return Ok(None),
            },
            (Value::Buffer, Method::SourceLine | Method::LineRange, [Value::Int(line)]) => {
                let line = u32::try_from(*line).ok();
                match line.filter(|line| (1..=source.line_count()).contains(line)) {
                    Some(line) if method == Method::SourceLine => {
                        Value::str(source.line_text(line))
                    }
                    Some(line) => Value::Range(source.line_span(line)),
                    None => return Ok(None),
                }
            }
            (Value::Buffer, Method::SourceRange, []) => {
                Value::Range(Span::new(0, source.text().len() as u32))
            }
            (Value::Buffer, Method::Source, []) => Value::str(source.text()),
            _ => return Ok(None),
        }))
    }

    /// RuboCop's `processed_source.lines`.
    pub(super) fn lines(&self) -> impl Iterator<Item = &'r str> + 'r {
        let source = self.source();
        source.code_lines().map(|(_, span)| source.slice(span))
    }

    /// A method of the corrector.
    pub(super) fn correct(&self, method: Method, x: &Args<'_, 'r>) -> Found<'r> {
        let [at, rest @ ..] = x.args else {
            return Ok(None);
        };
        if !x.keywords.is_empty() || x.call.given.is_some() {
            return Ok(None);
        }
        let span = match at {
            Value::Node(node) if node.has_span() => node.span(),
            Value::Range(span) => *span,
            // RuboCop asks it for its place.
            Value::Comment(comment) => comment.span,
            _ => return self.escape(x.call.at, format!("an edit of {}", at.class_name())),
        };
        let source = self.source();
        // A count of characters from one end.
        let part = |from: u32, chars: i64| self.byte_at(i64::from(self.char_at(from)) + chars);
        let mut fixer = self.fixer.borrow_mut();
        let Some(fixer) = fixer.as_mut() else {
            return self.escape(x.call.at, "an edit outside of its offense's block");
        };
        match (method, rest) {
            (Method::Replace, [Value::Str(text)]) => fixer.replace(span, &**text),
            (Method::Remove, []) => fixer.remove(span),
            (Method::InsertBefore, [Value::Str(text)]) => fixer.insert_before(span, &**text),
            (Method::InsertAfter, [Value::Str(text)]) => fixer.insert_after(span, &**text),
            (Method::Wrap, [Value::Str(before), Value::Str(after)]) => {
                fixer.wrap(span, &**before, &**after);
            }
            (
                Method::RemovePreceding | Method::RemoveLeading | Method::RemoveTrailing,
                [Value::Int(size)],
            ) if *size >= 0 => {
                let gone = match method {
                    Method::RemovePreceding => part(span.start, -size).map(|at| (at, span.start)),
                    Method::RemoveLeading => part(span.start, *size).map(|at| (span.start, at)),
                    _ => part(span.end, -size).map(|at| (at, span.end)),
                };
                match gone {
                    Some((start, end)) => fixer.remove(Span::new(start, end)),
                    None => return Ok(None),
                }
            }
            (Method::Swap, [other]) => {
                let other = match other {
                    Value::Node(node) if node.has_span() => node.span(),
                    Value::Range(span) => *span,
                    _ => return Ok(None),
                };
                fixer.replace(span, source.slice(other));
                fixer.replace(other, source.slice(span));
            }
            _ => return Ok(None),
        }
        Ok(Some(Value::Opaque("the result of an edit")))
    }
}

/// The `Encoding` in an `__ENCODING__` has no `loc` at all, so that everything
/// about its place raises. Other nodes without a place have an empty one.
pub(super) fn has_no_loc(node: Node<'_>) -> bool {
    node.kind() == Kind::Const && !node.has_span()
}

/// Whether `node.loc` has a method for a part, be it there or not. That depends
/// on the class of `Parser::Source::Map` that the parser chose for the node.
/// `None` if we don't know.
fn has_location(node: Node<'_>, name: &str) -> Option<bool> {
    let part = part_named(name)?;
    if node.loc(part).is_some() || locations_with(name).contains(node.kind()) {
        return Some(true);
    }
    match node.kind() {
        // Map::Heredoc, Map for `__FILE__`, or Map::Collection.
        Kind::Str | Kind::Dstr | Kind::Xstr => {
            let is_plain = node.is_heredoc() || node.source() == "__FILE__";
            Some(matches!(part, Part::Begin | Part::End) && !is_plain)
        }
        // Map::Ternary, Map::Keyword or Map::Condition.
        Kind::If if node.is_ternary() => Some(matches!(part, Part::Question | Part::Colon)),
        Kind::If => Some(match part {
            Part::Keyword | Part::Begin | Part::End => true,
            Part::Else => !node.is_modifier_form(),
            _ => false,
        }),
        _ => None,
    }
}

/// The types that symbols stand for. `None` if something isn't a symbol.
fn types_of(names: &[Value<'_>]) -> Option<Kinds> {
    names
        .iter()
        .try_fold(Kinds::default(), |types, name| match name {
            Value::Sym(name) => Some(types.or(nodes_of_type(name))),
            _ => None,
        })
}

fn part_named(name: &str) -> Option<Part> {
    Some(match name {
        "keyword" => Part::Keyword,
        "begin" => Part::Begin,
        "end" => Part::End,
        "else" => Part::Else,
        "selector" => Part::Selector,
        "dot" => Part::Dot,
        "operator" => Part::Operator,
        "name" => Part::Name,
        "heredoc_body" => Part::HeredocBody,
        "heredoc_end" => Part::HeredocEnd,
        "question" => Part::Question,
        "colon" => Part::Colon,
        "double_colon" => Part::DoubleColon,
        "in" => Part::In,
        "assoc" => Part::Assoc,
        "assignment" => Part::Assignment,
        _ => return None,
    })
}

/// RuboCop's text of a string in parts, with the source of what it interpolates.
fn dstr_value(node: Node<'_>) -> Option<String> {
    let has_value = super::facts::nodes_with("value");
    let part = |child: Node<'_>| match child.kind() {
        Kind::Str => child.str_value().map(str::to_owned),
        Kind::Dstr => dstr_value(child),
        kind if has_value.contains(kind) => None,
        _ => Some(child.source().to_owned()),
    };
    node.children().map(part).collect()
}
