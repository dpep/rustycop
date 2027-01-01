//! The methods of Ruby's own classes, and what every object can do.

use super::facts::{Kinds, nodes_with};
use super::ir::{Call, Callee, Class, Place};
use super::regex::{Group, Match, Regex};
use super::run::{Flow, Run, Stop};
use super::value::{ADDED, Dict, List, Text, Value};
use crate::cops::support::magic_comment::{Magic, MagicComment};
use crate::tree::Kind;
use std::rc::Rc;

macro_rules! methods {
    ($($method:ident $name:literal)*) => {
        /// Every method that is known, whatever it is called on.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Method { $($method,)* }

        impl Method {
            pub(super) fn named(name: &str) -> Option<Self> {
                let name = match name {
                    "collect" => "map",
                    "find_index" => "index",
                    "member?" => "include?",
                    "has_key?" => "key?",
                    "append" => "push",
                    "intern" => "to_sym",
                    "with_object" => "each_with_object",
                    "instance_of?" => return None,
                    name => name,
                };
                Some(match name { $($name => Method::$method,)* _ => return None })
            }

            pub(super) fn name(self) -> &'static str {
                match self { $(Method::$method => $name,)* }
            }
        }
    };
}

methods! {
    // Any object.
    IsNil "nil?" Eq "==" Ne "!=" Not "!" CaseEq "===" Equal "equal?" Eql "eql?" IsA "is_a?"
    KindOf "kind_of?" RespondsTo "respond_to?" Freeze "freeze" Itself "itself" ToS "to_s" ToSym "to_sym" ToA "to_a" Inspect "inspect"
    IsBlank "blank?" IsPresent "present?" Presence "presence" Excludes "exclude?" Then "then" Tap "tap"
    // Strings, symbols and numbers.
    Plus "+" Minus "-" Negative "-@" Times "*" Percent "%" Lt "<" Le "<=" Gt ">" Ge ">=" At "[]"
    Length "length" Size "size" IsEmpty "empty?" Zero "zero?" NonZero "nonzero?" Positive "positive?"
    StartsWith "start_with?" EndsWith "end_with?" Includes "include?" Matches "match?" Match "match"
    Search "=~" Sub "sub" Gsub "gsub" Split "split" Strip "strip" Lstrip "lstrip" Rstrip "rstrip"
    Chomp "chomp" Downcase "downcase" Upcase "upcase" Capitalize "capitalize"
    DeletePrefix "delete_prefix" DeleteSuffix "delete_suffix" ToI "to_i" Succ "succ" Abs "abs" Captures "captures"
    Bytesize "bytesize" IsValidEncoding "valid_encoding?" Chars "chars" Scan "scan" Tr "tr"
    EachLine "each_line" Squeeze "squeeze" Compare "casecmp" Encode "encode" IsNegative "negative?" IsSameLetters "casecmp?"
    // Arrays, sets and enumerators.
    Each "each" EachWithIndex "each_with_index" EachWithObject "each_with_object" Map "map"
    MapWithIndex "map.with_index" FlatMap "flat_map" FilterMap "filter_map" Select "select" Filter "filter" Reject "reject"
    Find "find" Detect "detect" Any "any?" All "all?" None "none?" One "one?" Count "count"
    First "first" Last "last" ToSet "to_set" Add "add" AddNew "add?" Uniq "uniq" Compact "compact"
    Flatten "flatten" Reverse "reverse" Push "<<" Take "take" Drop "drop" Index "index"
    Intersects "intersect?" Sum "sum" TakeWhile "take_while" Union "|" Intersection "&"
    MapInPlace "map!" Product "product" Difference "difference" Covers "cover?" WithIndex "with_index" SelectInPlace "select!" GrepV "grep_v" ValuesAt "values_at"
    Pop "pop" Shift "shift" PushAll "push" Unshift "unshift" Concat "concat" Dup "dup"
    ReverseEach "reverse_each" Grep "grep" EachSlice "each_slice" EachCons "each_cons" Zip "zip"
    DropWhile "drop_while" MinBy "min_by" MaxBy "max_by" GroupBy "group_by" Inject "inject" Reduce "reduce" Tally "tally"
    Partition "partition" SortBy "sort_by" Sort "sort" Min "min" Max "max"
    // Hashes.
    Fetch "fetch" Dig "dig" HasKey "key?" SetAt "[]=" Delete "delete" Merge "merge" ToH "to_h"
    ChunkWhile "chunk_while" Lazy "lazy"
    EachKey "each_key" EachValue "each_value" EachPair "each_pair"
    TransformValues "transform_values" TransformKeys "transform_keys" Invert "invert"
    HasValue "value?" FetchValues "fetch_values"
    // Nodes.
    Parent "parent" Receiver "receiver" CalledName "method_name" Arguments "arguments"
    ArgumentList "argument_list" FirstArgument "first_argument" LastArgument "last_argument" Children "children"
    ChildNodes "child_nodes" Body "body" Source "source" SourceRange "source_range" Loc "loc"
    Location "location" Type "type" Value "value" Name "name" ConstName "const_name"
    ShortName "short_name" Namespace "namespace" Identifier "identifier" ParentClass "parent_class"
    Condition "condition" IfBranch "if_branch" ElseBranch "else_branch" LeftSibling "left_sibling"
    RightSibling "right_sibling" LeftSiblings "left_siblings" RightSiblings "right_siblings"
    Branches "branches" Branch "branch" SendNode "send_node" BlockNode "block_node" Pairs "pairs" Keys "keys" Values "values" Key "key"
    EachAncestor "each_ancestor" Ancestors "ancestors" EachNode "each_node"
    EachDescendant "each_descendant" Descendants "descendants" EachChildNode "each_child_node"
    FirstLine "first_line" Join "join" LastLine "last_line" LineCount "line_count" Selector "selector"
    Operator "operator" Lhs "lhs" Rhs "rhs" Keyword "keyword" Conditions "conditions"
    DefModifier "def_modifier" SiblingIndex "sibling_index" StrContent "str_content"
    WhenBranches "when_branches" IsCalled "method?" IsCommand "command?" IsType "type?" HasLoc "loc?" LocIs "loc_is?"
    // Source ranges and locations.
    Expression "expression" Begin "begin" End "end" Dot "dot" Else "else" Question "question"
    Colon "colon" DoubleColon "double_colon" In "in" Assoc "assoc" Assignment "assignment"
    HeredocBody "heredoc_body" HeredocEnd "heredoc_end" Line "line" Column "column"
    LastColumn "last_column" BeginPos "begin_pos" EndPos "end_pos" With "with" Adjust "adjust"
    Is "is?" SourceLine "source_line" Resize "resize" Intersect "intersect" Contains "contains?"
    Overlaps "overlaps?"
    // The file.
    RubyVersion "ruby_version" RawSource "raw_source" Path "path" FilePath "file_path" Buffer "buffer" SourceBuffer "source_buffer" Ast "ast"
    Lines "lines" SourceLines "source_lines" LineRange "line_range"
    // Comments.
    Comments "comments" EachComment "each_comment" FindComment "find_comment"
    CommentAtLine "comment_at_line" LineWithComment "line_with_comment?"
    ContainsComment "contains_comment?" Commented "commented?"
    EachCommentInLines "each_comment_in_lines" CommentsBeforeLine "comments_before_line"
    DisabledLineRanges "disabled_line_ranges" FrozenStringLiteral "frozen_string_literal"
    IsFrozenStringLiteral "frozen_string_literal?" HasFrozenStringLiteral "frozen_string_literal_specified?"
    HasValidLiteral "valid_literal_value?" ShareableConstantValue "shareable_constant_value"
    HasValidShareableValue "valid_shareable_constant_value?"
    Text "text" IsInline "inline?" IsDocument "document?" AstWithComments "ast_with_comments"
    // Tokens.
    Tokens "tokens" SortedTokens "sorted_tokens" TokensWithin "tokens_within"
    FirstTokenOf "first_token_of" LastTokenOf "last_token_of" Pos "pos"
    IsSpaceAfter "space_after?" IsSpaceBefore "space_before?" IsComment "comment?"
    IsSemicolon "semicolon?" IsLeftArrayBracket "left_array_bracket?"
    IsLeftRefBracket "left_ref_bracket?" IsLeftBracket "left_bracket?"
    IsRightBracket "right_bracket?" IsLeftBrace "left_brace?"
    IsLeftCurlyBrace "left_curly_brace?" IsRightCurlyBrace "right_curly_brace?"
    IsLeftParens "left_parens?" IsRightParens "right_parens?" IsComma "comma?" IsDot "dot?"
    IsRegexpDots "regexp_dots?" IsRescueModifier "rescue_modifier?" IsEnd "end?"
    IsEqualSign "equal_sign?" IsNewLine "new_line?"
    // A local variable.
    ScopedNode "node" Variables "variables" DeclarationNode "declaration_node" Scope "scope"
    Assignments "assignments" References "references" Variable "variable" IsReferenced "referenced?"
    IsUsed "used?" IsCapturedByBlock "captured_by_block?" IsReassigned "reassigned?"
    IsExplicit "explicit?"
    // A block.
    CallIt "call"
    // The corrector.
    Replace "replace" InsertBefore "insert_before" InsertAfter "insert_after" Remove "remove"
    Wrap "wrap" RemovePreceding "remove_preceding" RemoveLeading "remove_leading"
    RemoveTrailing "remove_trailing" Swap "swap"
}

pub(super) struct Args<'x, 'r> {
    pub(super) call: &'r Call,
    pub(super) args: &'x [Value<'r>],
    pub(super) keywords: &'x [(&'r str, Value<'r>)],
    pub(super) base: usize,
}

impl<'r> Args<'_, 'r> {
    pub(super) fn is_bare(&self) -> bool {
        self.args.is_empty() && self.is_plain()
    }

    /// With neither keywords nor a block.
    fn is_plain(&self) -> bool {
        self.keywords.is_empty() && self.call.given.is_none()
    }
}

impl Method {
    pub(super) fn asks_for_comments(self) -> bool {
        matches!(
            self,
            Method::Comments
                | Method::EachComment
                | Method::FindComment
                | Method::CommentAtLine
                | Method::LineWithComment
                | Method::ContainsComment
                | Method::Commented
                | Method::EachCommentInLines
                | Method::CommentsBeforeLine
                | Method::AstWithComments
        )
    }

    pub(super) fn asks_for_tokens(self) -> bool {
        matches!(
            self,
            Method::Tokens
                | Method::SortedTokens
                | Method::TokensWithin
                | Method::FirstTokenOf
                | Method::LastTokenOf
        )
    }
}

impl<'r> Run<'r, '_, '_> {
    /// Calls a method by name. The receiver decides who knows it.
    pub(super) fn send(
        &self,
        receiver: Value<'r>,
        call: &'r Call,
        args: &[Value<'r>],
        keywords: &[(&'r str, Value<'r>)],
        base: usize,
    ) -> Flow<'r> {
        let super::ir::Name::Method(method) = call.name else {
            unreachable!("`invoke` has the rest");
        };
        let x = Args {
            call,
            args,
            keywords,
            base,
        };
        if let Value::Object(_) | Value::Class(Class::Module(_)) = receiver
            && let Some(value) = self.dispatch(&receiver, call, args, keywords, base)?
        {
            return Ok(value);
        }
        if let Value::Opaque(_) = receiver {
            return self.no_method(&receiver, call);
        }
        if let Some(value) = self.object(method, &receiver, &x)? {
            return Ok(value);
        }
        let result = match &receiver {
            Value::Node(node) => self.node(method, *node, &x)?,
            Value::Location(node) => self.location(method, *node, &x)?,
            Value::Range(span) => self.range(method, *span, &x)?,
            Value::Source if method.asks_for_comments() => self.comments_of(method, &x)?,
            Value::Source if method.asks_for_tokens() => self.tokens_of(method, &x)?,
            Value::Token(place) => self.token(method, *place, &x)?,
            Value::Associated => match (method, args) {
                (Method::At, [key @ (Value::Node(_) | Value::Nil)]) if x.is_plain() => {
                    Some(self.comments_at(key))
                }
                _ => None,
            },
            Value::Source | Value::Buffer => self.file(method, &receiver, &x)?,
            Value::Comment(comment) => self.comment(method, comment, &x)?,
            Value::Spot(span) => match method {
                Method::Expression if x.is_bare() => Some(Value::Range(*span)),
                Method::Line
                | Method::FirstLine
                | Method::LastLine
                | Method::Column
                | Method::LastColumn => self.range(method, *span, &x)?,
                _ => None,
            },
            Value::Block(block) => match method {
                Method::CallIt if keywords.is_empty() && call.given.is_none() => {
                    Some(self.call_block(*block, args, call.at)?)
                }
                _ => None,
            },
            Value::Hash(dict) => self.hash(method, dict, &x)?,
            Value::Corrector => self.correct(method, &x)?,
            Value::Part(part) => self.of_part(method, part, &x)?,
            Value::Str(text) => self.str(method, text, &x)?,
            Value::Sym(name) => self.sym(method, name, &x)?,
            Value::Int(value) => match args {
                [Value::Float(other)] => compare_floats(method, *value as f64, *other),
                _ => self.int(method, *value, &x)?,
            },
            Value::Float(value) => match args {
                [Value::Float(other)] => compare_floats(method, *value, *other),
                [Value::Int(other)] => compare_floats(method, *value, *other as f64),
                _ => None,
            },
            Value::Array(list) => self.array(method, list, &x)?,
            Value::Set(list) => self.set(method, list, &x)?,
            Value::Partly(list) => self.partly(method, list, &x)?,
            Value::Each(values) => self.each(method, values, &x)?,
            Value::Groups(values) => {
                let whole = Value::Opaque("what an enumerator goes through");
                if let (Method::WithIndex, Some(given), [] | [Value::Int(_)]) =
                    (method, &call.given, args)
                {
                    let first = match args {
                        [Value::Int(first)] => *first,
                        _ => 0,
                    };
                    for (group, n) in values.iter().zip(first..) {
                        self.run_given(given, &[group.clone(), Value::Int(n)], call.at, base)?;
                    }
                    return Ok(whole);
                }
                self.enumerable(method, &|n| values.get(n).cloned(), &x, whole)?
            }
            Value::Magic(line) => self.magic(method, line, &x)?,
            Value::Ints(from, to, exclusive) => match (method, args) {
                (Method::Size | Method::ToA, []) if x.is_bare() => match (from, to) {
                    (Some(from), Some(to)) => {
                        let end = if *exclusive {
                            *to
                        } else {
                            to.saturating_add(1)
                        };
                        let size = end.saturating_sub(*from).max(0);
                        if method == Method::Size {
                            return Ok(Value::Int(size));
                        }
                        self.allow_size((size as usize).saturating_mul(32), call.at)?;
                        Some(Value::array((*from..end).map(Value::Int)))
                    }
                    _ => None,
                },
                (Method::Includes | Method::Covers, [wanted @ Value::Int(_)])
                    if x.keywords.is_empty() =>
                {
                    Some(Value::Bool(self.includes(&receiver, wanted, call)?))
                }
                _ => None,
            },
            Value::Regex(regex) => match (method, args) {
                (Method::Matches, [Value::Str(text) | Value::Sym(text)])
                    if x.keywords.is_empty() =>
                {
                    Some(Value::Bool(self.is_match(regex, text, call.at)?))
                }
                (Method::Matches, [Value::Nil]) => Some(Value::Bool(false)),
                (Method::Match, [Value::Str(text) | Value::Sym(text)]) if call.given.is_none() => {
                    Some(self.find_match(regex, text, call.at)?)
                }
                (Method::Source, []) => Some(Value::string(&*regex.source)),
                _ => None,
            },
            Value::Match(found) => match (method, args) {
                (Method::Captures, []) => {
                    let groups = 1..found.groups.len();
                    let groups = groups.map(|n| self.group(found, Some(n), call.at));
                    Some(Value::list(groups.collect::<Result<_, _>>()?))
                }
                (Method::Begin | Method::End, [Value::Int(0)]) => {
                    let (from, to) = found.groups[0].expect("a match has a whole");
                    let at = if method == Method::Begin { from } else { to };
                    Some(Value::Int(found.text[..at].chars().count() as i64))
                }
                (Method::At, [Value::Int(group)]) => {
                    Some(self.group(found, usize::try_from(*group).ok(), call.at)?)
                }
                (Method::At, [Value::Sym(name) | Value::Str(name)]) => {
                    // Of several with this name, the last one that matched.
                    let named = found.names.iter().filter(|(known, _)| **known == **name);
                    let groups: Vec<usize> = named.map(|(_, group)| *group).collect();
                    let matched = groups.iter().rfind(|group| found.groups[**group].is_some());
                    match matched.or(groups.last()) {
                        Some(group) => Some(self.group(found, Some(*group), call.at)?),
                        None => None,
                    }
                }
                _ => None,
            },
            _ => None,
        };
        match result {
            Some(value) => Ok(value),
            None => self.no_method(&receiver, call),
        }
    }

    /// Calls a method of a class whose source we have. `None` if it has none of
    /// that name.
    pub(super) fn dispatch(
        &self,
        receiver: &Value<'r>,
        call: &'r Call,
        args: &[Value<'r>],
        keywords: &[(&'r str, Value<'r>)],
        base: usize,
    ) -> Flow<'r, Option<Value<'r>>> {
        let Some(callee) = self.method_of(receiver, &call.text)? else {
            return Ok(None);
        };
        let mut all = match receiver {
            Value::Class(_) => Vec::new(),
            _ => vec![receiver.clone()],
        };
        all.extend_from_slice(args);
        let block = match &call.given {
            Some(given) => self.given(given, call.at, base)?,
            None => None,
        };
        self.run_own(callee, all, keywords, block, call.at)
            .map(Some)
    }

    /// `a == b` by a method of `a`, if its class has one.
    fn ask(&self, a: &Value<'r>, name: &str, b: &Value<'r>, at: Place) -> Flow<'r, Option<bool>> {
        let Some(callee) = self.method_of(a, name)? else {
            return Ok(None);
        };
        let answer = self.run_own(callee, vec![a.clone(), b.clone()], &[], None, at)?;
        self.truthy(&answer, at).map(Some)
    }

    fn method_of(&self, value: &Value<'r>, name: &str) -> Flow<'r, Option<Callee>> {
        if let Value::Class(Class::Module(module)) = value {
            return match self.program.modules[*module].get(name) {
                None => Ok(None),
                Some(Ok(callee)) => Ok(Some(*callee)),
                Some(Err(refusal)) => Err(Stop::Escape(Box::new(refusal.clone()))),
            };
        }
        let of = match value {
            Value::Object(object) => Some(object.class),
            Value::Node(node) => {
                let types = &self.program.node_types;
                types.get(node.kind() as usize).copied().flatten()
            }
            _ => None,
        };
        match of.and_then(|of| self.program.types[of].methods.get(name)) {
            None => Ok(None),
            Some(Ok(callee)) => Ok(Some(*callee)),
            Some(Err(refusal)) => Err(Stop::Escape(Box::new(refusal.clone()))),
        }
    }

    /// RuboCop's `MagicComment`.
    fn magic(&self, method: Method, line: &str, x: &Args<'_, 'r>) -> Flow<'r, Option<Value<'r>>> {
        if !x.is_bare() {
            return Ok(None);
        }
        self.charge(line.len() / 8 + 1, x.call.at)?;
        let comment = MagicComment::parse(line);
        let frozen = || comment.frozen_string_literal();
        let shareable = || comment.value(Magic::ShareableConstantValue);
        Ok(Some(match method {
            Method::FrozenStringLiteral => {
                match (frozen(), comment.value(Magic::FrozenStringLiteral)) {
                    (Some(value), _) => Value::Bool(value),
                    (None, Some(other)) => Value::string(other),
                    (None, None) => Value::Nil,
                }
            }
            Method::IsFrozenStringLiteral => Value::Bool(frozen() == Some(true)),
            Method::HasValidLiteral => Value::Bool(frozen().is_some()),
            Method::HasFrozenStringLiteral => {
                Value::Bool(comment.is_specified(Magic::FrozenStringLiteral))
            }
            Method::ShareableConstantValue => shareable().map_or(Value::Nil, Value::string),
            Method::HasValidShareableValue => Value::Bool(shareable().is_some_and(|value| {
                let valid = [
                    "none",
                    "literal",
                    "experimental_everything",
                    "experimental_copy",
                ];
                valid.contains(&&*value)
            })),
            _ => return Ok(None),
        }))
    }

    fn group(&self, found: &Match<'r>, group: Option<usize>, at: Place) -> Flow<'r> {
        let Some(group) = group else {
            return self.escape(at, "a group counted from the end");
        };
        let span = found.groups.get(group).copied().flatten();
        Ok(span.map_or(Value::Nil, |(from, to)| {
            Value::string(&found.text[from..to])
        }))
    }

    /// What every object has. `None` when the class has to say.
    fn object(
        &self,
        method: Method,
        value: &Value<'r>,
        x: &Args<'_, 'r>,
    ) -> Flow<'r, Option<Value<'r>>> {
        let at = x.call.at;
        if !x.keywords.is_empty() {
            return Ok(None);
        }
        Ok(Some(match (method, x.args) {
            (Method::IsNil, []) if !matches!(value, Value::Truth(false)) => {
                Value::Bool(matches!(value, Value::Nil))
            }
            (Method::Not, []) => Value::Bool(!self.truthy(value, at)?),
            // `=~` and `!~` aside, `!=` is the opposite of `==`.
            (Method::Eq, [other]) => Value::Bool(self.eq(value, other, at)?),
            (Method::Ne, [other]) => Value::Bool(!self.eq(value, other, at)?),
            (Method::Equal, [other]) => match (value, other) {
                (Value::Node(a), Value::Node(b)) => Value::Bool(a.is(*b)),
                (Value::Opaque(_) | Value::Truth(_), _)
                | (_, Value::Opaque(_) | Value::Truth(_)) => {
                    return Ok(None);
                }
                // These are the same object whenever they are equal.
                (Value::Nil | Value::Bool(_) | Value::Sym(_) | Value::Int(_), _)
                | (_, Value::Nil | Value::Bool(_) | Value::Sym(_) | Value::Int(_)) => {
                    Value::Bool(self.eq(value, other, at)?)
                }
                _ => return Ok(None),
            },
            (Method::Eql, [other]) => Value::Bool(self.eql(value, other, at)?),
            (Method::CaseEq, [other]) => Value::Bool(self.case_eq(value, other, at)?),
            (Method::IsA | Method::KindOf, [Value::Class(class)]) => {
                Value::Bool(self.is_a(value, *class, at)?)
            }
            (Method::Freeze | Method::Itself, []) => value.clone(),
            // No object has the methods of a node.
            (Method::RespondsTo, [Value::Sym(name)])
                if matches!(value, Value::Nil) && nodes_with(name) != Kinds::default() =>
            {
                Value::Bool(matches!(&**name, "to_a" | "to_h"))
            }
            (Method::RespondsTo, [Value::Sym(name)]) => match value {
                Value::Comment(_) if matches!(&**name, "line" | "loc") => {
                    Value::Bool(&**name == "loc")
                }
                Value::Node(node) => Value::Bool(nodes_with(name).contains(node.kind())),
                Value::Range(_) if name.starts_with("loc") => Value::Bool(false),
                Value::Range(_) if matches!(&**name, "line" | "column" | "source") => {
                    Value::Bool(true)
                }
                Value::Nil | Value::Str(_) | Value::Sym(_) | Value::Int(_) | Value::Float(_)
                    if name.ends_with("_type?")
                        || matches!(
                            &**name,
                            "type"
                                | "loc"
                                | "line"
                                | "method_name"
                                | "children"
                                | "heredoc?"
                                | "arguments"
                                | "receiver"
                        ) =>
                {
                    Value::Bool(false)
                }
                _ => return Ok(None),
            },
            (Method::Tap, []) => {
                let Some(given) = &x.call.given else {
                    return Ok(None);
                };
                self.run_given(given, std::slice::from_ref(value), at, x.base)?;
                value.clone()
            }
            (Method::Then, []) => {
                let Some(given) = &x.call.given else {
                    return Ok(None);
                };
                self.run_given(given, std::slice::from_ref(value), at, x.base)?
            }
            (Method::Dup, []) => match value {
                Value::Array(list) => Value::list(list.to_vec()),
                Value::Str(_) | Value::Sym(_) | Value::Int(_) | Value::Nil => value.clone(),
                _ => return Ok(None),
            },
            (Method::ToH, []) if matches!(value, Value::Nil) => Value::Hash(Dict::new(Vec::new())),
            (Method::ToS, []) => match value {
                Value::Str(_) => value.clone(),
                _ => Value::Str(self.to_s(value, at)?),
            },
            (Method::IsBlank, []) => Value::Bool(self.is_blank(value, x.call)?),
            (Method::IsPresent, []) => Value::Bool(!self.is_blank(value, x.call)?),
            (Method::Presence, []) => match self.is_blank(value, x.call)? {
                true => Value::Nil,
                false => value.clone(),
            },
            (Method::Excludes, [_]) if self.program.lacks.excludes => {
                return self.escape(at, "`exclude?` without ActiveSupport");
            }
            (Method::Excludes, [_]) => {
                let includes = self.includes(value, &x.args[0], x.call)?;
                Value::Bool(!includes)
            }
            (Method::ToA, []) if matches!(value, Value::Nil) => Value::array([]),
            (Method::Search, [_]) if matches!(value, Value::Nil) => Value::Nil,
            (Method::Inspect, []) => match value {
                Value::Node(_) => return Ok(None),
                _ => Value::string(self.inspect(value, at)?),
            },
            _ => return Ok(None),
        }))
    }

    /// What RuboCop's `String#blank?` and ActiveSupport's for other objects agree on.
    fn is_blank(&self, value: &Value<'r>, call: &'r Call) -> Flow<'r, bool> {
        let is_rubocops = &*call.text == "blank?" && matches!(value, Value::Str(_));
        if self.program.lacks.blank && !is_rubocops {
            return self.escape(call.at, format!("`{}` without ActiveSupport", call.text));
        }
        Ok(match value {
            Value::Nil | Value::Bool(false) => true,
            Value::Truth(false) => true,
            Value::Bool(true) | Value::Int(_) | Value::Float(_) => false,
            Value::Str(text) => {
                let rest = text.trim_start_matches(|c| matches!(c, ' ' | '\t'..='\r'));
                // RuboCop brings its own `blank?`, which ActiveSupport replaces.
                if rest.starts_with(|c: char| c == '\0' || c.is_whitespace()) {
                    return self.escape(call.at, "`blank?` of unusual spaces");
                }
                rest.is_empty()
            }
            Value::Sym(name) => name.is_empty(),
            Value::Array(list) | Value::Set(list) => list.len() == 0,
            Value::Hash(dict) => dict.len() == 0,
            Value::Source => self.root.is_none(),
            // A hash has `empty?`, and other nodes don't, save a method's `args`.
            Value::Node(node) if !matches!(node.kind(), Kind::Hash | Kind::Args) => false,
            other => return self.no_method(other, call),
        })
    }

    fn includes(&self, list: &Value<'r>, wanted: &Value<'r>, call: &'r Call) -> Flow<'r, bool> {
        match (list, wanted) {
            (Value::Array(list), _) => {
                self.charge(list.len() / 8, call.at)?;
                for n in 0..list.len() {
                    let Some(value) = list.get(n) else { break };
                    if self.eq(&value, wanted, call.at)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Value::Set(list), _) => {
                self.charge(list.len() / 8, call.at)?;
                for n in 0..list.len() {
                    let Some(value) = list.get(n) else { break };
                    if self.eql(&value, wanted, call.at)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Value::Hash(dict), _) => {
                for (key, _) in dict.to_vec() {
                    if self.eql(&key, wanted, call.at)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Value::Str(text), Value::Str(part)) => Ok(text.contains(&**part)),
            (Value::Ints(Some(from), to, exclusive), Value::Int(value)) => {
                let below = match to {
                    None => true,
                    Some(to) => value < to || (value == to && !exclusive),
                };
                Ok(from <= value && below)
            }
            (list, _) => self.no_method(list, call),
        }
    }

    pub(super) fn is_a(&self, value: &Value<'r>, class: Class, at: Place) -> Flow<'r, bool> {
        Ok(match (value, class) {
            (
                Value::Opaque(_)
                | Value::Truth(_)
                | Value::OneOf(_)
                | Value::Token(_)
                | Value::Part(_)
                | Value::Associated,
                _,
            ) => {
                return self.escape(at, format!("the class of {}", value.class_name()));
            }
            // Anything may include it.
            (_, Class::Module(_)) => return self.escape(at, "whether something includes a module"),
            (Value::Sym(_), Class::Symbol)
            | (Value::Str(_), Class::String)
            | (Value::Int(_), Class::Integer)
            | (Value::Array(_), Class::Array)
            | (Value::Float(_), Class::Float)
            | (Value::Regex(_), Class::Regexp)
            | (Value::Ints(..), Class::Range)
            | (Value::Nil, Class::Nil)
            | (Value::Hash(_), Class::Hash) => true,
            (Value::Location(node), Class::HeredocMap) => node.is_heredoc(),
            (Value::Node(node), Class::Node(kinds)) => kinds.contains(node.kind()),
            (Value::Object(object), Class::Type(class)) => {
                let types = &self.program.types;
                types[object.class].paths.contains(&types[class].paths[0])
            }
            _ => false,
        })
    }

    /// Ruby's `==`.
    pub(super) fn eq(&self, a: &Value<'r>, b: &Value<'r>, at: Place) -> Flow<'r, bool> {
        Ok(match (a, b) {
            (Value::Opaque(ADDED), Value::Sym(_)) => false,
            (unknown @ (Value::Opaque(_) | Value::Truth(_)), _)
            | (_, unknown @ (Value::Opaque(_) | Value::Truth(_))) => {
                return self.escape(at, format!("comparing {}", unknown.class_name()));
            }
            (Value::OneOf(names), Value::Sym(name)) | (Value::Sym(name), Value::OneOf(names))
                if !names.contains(&&**name) =>
            {
                false
            }
            (Value::OneOf(names), Value::Sym(_) | Value::OneOf(_))
            | (Value::Sym(_), Value::OneOf(names)) => {
                return self.escape(at, format!("whether it is a `{}`", names[0]));
            }
            (Value::Token(a), Value::Token(b)) => a == b,
            (Value::Object(object), _) => {
                let result = self.ask(a, "==", b, at)?;
                let is_it = matches!(b, Value::Object(other) if Rc::ptr_eq(object, other));
                result.unwrap_or(is_it)
            }
            (Value::Nil, Value::Nil) | (Value::Source, Value::Source) => true,
            (Value::Buffer, Value::Buffer) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => *a as f64 == *b,
            (Value::Sym(a), Value::Sym(b)) | (Value::Str(a), Value::Str(b)) => **a == **b,
            (Value::Node(a), Value::Node(b)) => a.is(*b) || a.same_code(*b),
            (Value::Range(a), Value::Range(b)) => a == b,
            (Value::Class(a), Value::Class(b)) => a == b,
            (Value::Lvar(name), Value::Node(node)) | (Value::Node(node), Value::Lvar(name)) => {
                node.kind() == Kind::Lvar && node.name() == Some(&**name)
            }
            (Value::Lvar(a), Value::Lvar(b)) => **a == **b,
            (Value::Array(a), Value::Array(b)) => {
                if a.is_same(b) {
                    return Ok(true);
                }
                if a.len() != b.len() {
                    return Ok(false);
                }
                self.charge(a.len() + 1, at)?;
                for (a, b) in a.to_vec().iter().zip(&b.to_vec()) {
                    if !self.eq(a, b, at)? {
                        return Ok(false);
                    }
                }
                true
            }
            (Value::Hash(a), Value::Hash(b)) => {
                if a.is_same(b) {
                    return Ok(true);
                }
                if a.len() != b.len() {
                    return Ok(false);
                }
                for (key, value) in a.to_vec() {
                    let other = self.at_key_only(b, &key, at)?;
                    let Some(other) = other else {
                        return Ok(false);
                    };
                    if !self.eq(&value, &other, at)? {
                        return Ok(false);
                    }
                }
                true
            }
            (Value::Comment(a), Value::Comment(b)) => a == b,
            (
                Value::Set(_)
                | Value::Spot(_)
                | Value::Block(_)
                | Value::Each(_)
                | Value::Ints(..)
                | Value::Location(_)
                | Value::Regex(_)
                | Value::Match(_)
                | Value::Part(_),
                _,
            ) if std::mem::discriminant(a) == std::mem::discriminant(b) => {
                return self.escape(at, format!("comparing {} with another", a.class_name()));
            }
            // An `args` node answers for its children, but isn't equal to them.
            _ => false,
        })
    }

    /// Ruby's `eql?`, which sets use.
    pub(super) fn eql(&self, a: &Value<'r>, b: &Value<'r>, at: Place) -> Flow<'r, bool> {
        match (a, b) {
            (Value::Object(object), _) => {
                let result = self.ask(a, "eql?", b, at)?;
                let is_it = matches!(b, Value::Object(other) if Rc::ptr_eq(object, other));
                Ok(result.unwrap_or(is_it))
            }
            (Value::Int(_), Value::Float(_)) | (Value::Float(_), Value::Int(_)) => Ok(false),
            (Value::Array(a), Value::Array(b)) => {
                let (a, b) = (a.to_vec(), b.to_vec());
                let mut is_same = a.len() == b.len();
                for (a, b) in a.iter().zip(&b) {
                    is_same = is_same && self.eql(a, b, at)?;
                }
                Ok(is_same)
            }
            (Value::Hash(_), Value::Hash(_)) => self.escape(at, "a hash as a key"),
            // Nodes define `==` and `hash`, and `eql?` by class and both of these.
            _ => self.eq(a, b, at),
        }
    }

    /// Ruby's `a === b`, as `case` and patterns use it.
    pub(super) fn case_eq(&self, a: &Value<'r>, b: &Value<'r>, at: Place) -> Flow<'r, bool> {
        match (a, b) {
            (Value::Regex(regex), Value::Str(text) | Value::Sym(text)) => {
                self.is_match(regex, text, at)
            }
            (Value::Regex(_), Value::Opaque(_) | Value::Truth(_) | Value::OneOf(_)) => {
                self.escape(at, format!("comparing {}", b.class_name()))
            }
            (Value::Regex(_), _) => Ok(false),
            (Value::Block(block), value) => {
                let answer = self.call_block(*block, std::slice::from_ref(value), at)?;
                self.truthy(&answer, at)
            }
            (Value::Class(class), value) => self.is_a(value, *class, at),
            (Value::Anything, _) => Ok(true),
            (Value::OfKind(kinds), Value::Node(node)) => Ok(kinds.contains(node.kind())),
            (Value::OfKind(_), _) => self.escape(at, format!("a question to {}", b.class_name())),
            (Value::Set(list), value) => {
                for item in list.to_vec() {
                    if self.eql(&item, value, at)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Value::Ints(Some(from), to, exclusive), value) => Ok(match value {
                Value::Int(value) => {
                    from <= value && to.is_none_or(|to| *value < to || (*value == to && !exclusive))
                }
                Value::Float(_) | Value::Opaque(_) | Value::Truth(_) => {
                    return self.escape(at, "a Range compared with a number");
                }
                _ => false,
            }),
            (Value::Ints(..), _) => self.escape(at, "a Range without a start"),
            _ => self.eq(a, b, at),
        }
    }

    pub(super) fn is_match(&self, regex: &Regex, text: &str, at: Place) -> Flow<'r, bool> {
        self.charge(text.len() / 8, at)?;
        match regex.is_match(text) {
            Ok(answer) => Ok(answer),
            Err(_) => self.escape(at, "a regexp that backtracks too much"),
        }
    }

    pub(super) fn groups(
        &self,
        regex: &Regex,
        text: &str,
        from: usize,
        at: Place,
    ) -> Flow<'r, Option<Vec<Group>>> {
        self.charge((text.len() - from) / 8 + 1, at)?;
        match regex.groups(text, from) {
            Ok(groups) => Ok(groups),
            Err(_) => self.escape(at, "a regexp that backtracks too much"),
        }
    }

    pub(super) fn find_match(&self, regex: &Regex, text: &Text<'r>, at: Place) -> Flow<'r> {
        let Some(groups) = self.groups(regex, text, 0, at)? else {
            return Ok(Value::Nil);
        };
        Ok(Value::Match(Rc::new(Match {
            text: text.clone(),
            groups,
            names: regex.names(),
        })))
    }

    /// What interpolation makes of a value.
    pub(super) fn to_s(&self, value: &Value<'r>, at: Place) -> Flow<'r, Text<'r>> {
        Ok(match value {
            Value::Nil => Text::Ref(""),
            Value::Bool(true) => Text::Ref("true"),
            Value::Bool(false) => Text::Ref("false"),
            Value::Int(value) => Text::from(value.to_string()),
            // Others have an exponent.
            Value::Float(value) if *value == 0.0 || (1e-4..1e16).contains(&value.abs()) => {
                Text::from(format!("{value:?}"))
            }
            Value::Sym(text) | Value::Str(text) => text.clone(),
            Value::Array(_) => Text::from(self.inspect(value, at)?),
            Value::Regex(regex) => Text::from(regex.to_s()),
            other => return self.escape(at, format!("the text of {}", other.class_name())),
        })
    }

    pub(super) fn inspect(&self, value: &Value<'r>, at: Place) -> Flow<'r, String> {
        Ok(match value {
            Value::Nil => "nil".into(),
            Value::Bool(_) | Value::Int(_) | Value::Float(_) => self.to_s(value, at)?.to_string(),
            Value::Str(text) => match quoted(text) {
                Some(text) => text,
                None => return self.escape(at, "`inspect` of unusual characters"),
            },
            Value::Sym(name) if is_plain_symbol(name) => format!(":{}", &**name),
            Value::Sym(name) if !name.starts_with('$') => match quoted(name) {
                Some(name) => format!(":{name}"),
                None => return self.escape(at, "`inspect` of unusual characters"),
            },
            Value::Array(list) => {
                let values = list.to_vec();
                self.charge(values.len(), at)?;
                let values = values.iter().map(|value| self.inspect(value, at));
                let values: Vec<String> = values.collect::<Flow<'r, _>>()?;
                format!("[{}]", values.join(", "))
            }
            other => return self.escape(at, format!("`inspect` of {}", other.class_name())),
        })
    }

    /// Ruby's `format`, for what messages do with it.
    pub(super) fn format(
        &self,
        text: &str,
        args: &[Value<'r>],
        keywords: &[(impl std::ops::Deref<Target = str>, Value<'r>)],
        at: Place,
    ) -> Flow<'r, String> {
        let mut out = String::new();
        let mut args = args.iter();
        let mut rest = text;
        let named = |name: &str| keywords.iter().find(|(known, _)| **known == *name);
        while let Some(percent) = rest.find('%') {
            out.push_str(&rest[..percent]);
            rest = &rest[percent + 1..];
            let (value, wants, after) = if let Some(after) = rest.strip_prefix('%') {
                out.push('%');
                rest = after;
                continue;
            } else if let Some((name, after)) =
                rest.strip_prefix('<').and_then(|rest| rest.split_once('>'))
            {
                let wants = after.chars().next();
                let size = wants.map_or(0, char::len_utf8);
                (named(name).map(|(_, value)| value), wants, &after[size..])
            } else if let Some((name, after)) =
                rest.strip_prefix('{').and_then(|rest| rest.split_once('}'))
            {
                (named(name).map(|(_, value)| value), Some('s'), after)
            } else {
                let wants = rest.chars().next();
                let size = wants.map_or(0, char::len_utf8);
                (args.next(), wants, &rest[size..])
            };
            match (value, wants) {
                (Some(value), Some('s')) => out.push_str(&self.to_s(value, at)?),
                (Some(Value::Int(value)), Some('d' | 'i')) => out.push_str(&value.to_string()),
                _ => return self.escape(at, "an unusual `format`"),
            }
            rest = after;
        }
        out.push_str(rest);
        Ok(out)
    }

    fn int(&self, method: Method, value: i64, x: &Args<'_, 'r>) -> Flow<'r, Option<Value<'r>>> {
        if !x.keywords.is_empty() || x.call.given.is_some() {
            return Ok(None);
        }
        Ok(match (method, x.args) {
            (Method::Plus, [Value::Int(other)]) => value.checked_add(*other).map(Value::Int),
            (Method::Minus, [Value::Int(other)]) => value.checked_sub(*other).map(Value::Int),
            (Method::Times, [Value::Int(other)]) => value.checked_mul(*other).map(Value::Int),
            (Method::Lt, [Value::Int(other)]) => Some(Value::Bool(value < *other)),
            (Method::Le, [Value::Int(other)]) => Some(Value::Bool(value <= *other)),
            (Method::Gt, [Value::Int(other)]) => Some(Value::Bool(value > *other)),
            (Method::Ge, [Value::Int(other)]) => Some(Value::Bool(value >= *other)),
            (Method::Negative, []) => value.checked_neg().map(Value::Int),
            (Method::Zero, []) => Some(Value::Bool(value == 0)),
            (Method::NonZero, []) => Some(match value {
                0 => Value::Nil,
                _ => Value::Int(value),
            }),
            (Method::Positive, []) => Some(Value::Bool(value > 0)),
            (Method::IsNegative, []) => Some(Value::Bool(value < 0)),
            (Method::ToI, []) => Some(Value::Int(value)),
            (Method::Abs, []) => value.checked_abs().map(Value::Int),
            (Method::Succ, []) => value.checked_add(1).map(Value::Int),
            _ => None,
        })
    }

    fn sym(
        &self,
        method: Method,
        name: &Text<'r>,
        x: &Args<'_, 'r>,
    ) -> Flow<'r, Option<Value<'r>>> {
        match method {
            Method::ToSym if x.is_bare() => Ok(Some(Value::Sym(name.clone()))),
            Method::Length
            | Method::Size
            | Method::IsEmpty
            | Method::StartsWith
            | Method::EndsWith
            | Method::Matches
            | Method::Match
            | Method::Search
            | Method::At => self.str(method, name, x),
            _ => Ok(None),
        }
    }

    fn str(
        &self,
        method: Method,
        text: &Text<'r>,
        x: &Args<'_, 'r>,
    ) -> Flow<'r, Option<Value<'r>>> {
        let at = x.call.at;
        if !x.keywords.is_empty() {
            return Ok(None);
        }
        self.charge(text.len() / 64, at)?;
        if let Some(given) = &x.call.given {
            return match (method, x.args) {
                (Method::Gsub | Method::Sub, [pattern]) => {
                    let all = method == Method::Gsub;
                    let replace = |found: &str, _: &[Group]| {
                        let value = self.run_given(given, &[Value::string(found)], at, x.base)?;
                        Ok(self.to_s(&value, at)?.to_string())
                    };
                    let replaced = self.replace(text, pattern, all, &replace, at)?;
                    Ok(replaced.map(Value::string))
                }
                (Method::Scan, [pattern @ Value::Regex(regex)]) => {
                    let run = |whole: &str, groups: &[Group]| {
                        if groups.len() > 1 && !given.ignores_arguments() {
                            return self.escape(at, "a block for the groups of a match");
                        }
                        self.last_match.replace(Some(Rc::new(Match {
                            text: text.clone(),
                            groups: groups.to_vec(),
                            names: regex.names(),
                        })));
                        self.run_given(given, &[Value::string(whole)], at, x.base)?;
                        self.last_match.replace(None);
                        Ok(String::new())
                    };
                    self.replace(text, pattern, true, &run, at)?;
                    Ok(Some(Value::Str(text.clone())))
                }
                _ => Ok(None),
            };
        }
        let no_names: &[(&str, Value<'r>)] = &[];
        // Ruby strips these, and zero bytes too: see below.
        let space = |c: char| matches!(c, ' ' | '\t'..='\r');
        let has_zero = || text.contains('\0');
        let ascii = text.is_ascii();
        Ok(Some(match (method, x.args) {
            (Method::ToSym, []) => Value::Sym(text.clone()),
            (Method::Plus, [Value::Str(other)]) => {
                self.allow_size(text.len() + other.len(), at)?;
                Value::string(format!("{}{}", &**text, &**other))
            }
            (Method::Times, [Value::Int(times)]) if *times >= 0 => {
                let times = *times as usize;
                self.allow_size(text.len().saturating_mul(times), at)?;
                Value::string(text.repeat(times))
            }
            (Method::Percent, [Value::Array(list)]) => {
                Value::string(self.format(text, &list.to_vec(), no_names, at)?)
            }
            (Method::Percent, [value @ (Value::Str(_) | Value::Sym(_) | Value::Int(_))]) => {
                Value::string(self.format(text, std::slice::from_ref(value), no_names, at)?)
            }
            (Method::Percent, [Value::Hash(dict)]) => {
                let mut names = Vec::new();
                for (key, value) in dict.to_vec() {
                    let Value::Sym(name) = key else { continue };
                    names.push((name, value));
                }
                Value::string(self.format(text, &[], &names, at)?)
            }
            (Method::Bytesize, []) => Value::Int(text.len() as i64),
            // Others are opaque.
            (Method::IsValidEncoding, []) => Value::Bool(true),
            (Method::IsSameLetters, [Value::Str(other)]) if ascii && other.is_ascii() => {
                Value::Bool(text.eq_ignore_ascii_case(other))
            }
            (Method::Compare, [Value::Str(other)]) if ascii && other.is_ascii() => {
                let order = text.to_ascii_lowercase().cmp(&other.to_ascii_lowercase());
                Value::Int(order as i64)
            }
            (Method::Encode, [Value::Class(Class::Utf8)]) => Value::Str(text.clone()),
            (Method::Squeeze, [Value::Str(only)]) if only.chars().count() == 1 => {
                let mut last = None;
                let kept = text.chars().filter(|&c| {
                    let is_again = last.replace(c) == Some(c) && only.starts_with(c);
                    !is_again
                });
                Value::string(kept.collect::<String>())
            }
            (Method::Delete, [Value::Str(these)])
                // A `-` at an end stands for itself.
                if !these.is_empty()
                    && !these.contains(['^', '\\'])
                    && !these.trim_matches('-').contains('-') =>
            {
                Value::string(text.replace(|c| these.contains(c), ""))
            }
            (Method::At, [Value::Int(from), Value::Int(count)]) if *count >= 0 => {
                let size = text.chars().count();
                match bounds(Some(*from), None, false, size) {
                    Some((from, _)) => {
                        let part: String = text.chars().skip(from).take(*count as usize).collect();
                        Value::string(part)
                    }
                    None => Value::Nil,
                }
            }
            (Method::Split, [] | [Value::Str(_)])
                if !has_zero()
                    && x.args
                        .first()
                        .is_none_or(|by| matches!(by, Value::Str(by) if **by == *" ")) =>
            {
                self.allow_size(text.len() * 32, at)?;
                let parts = text.split(space).filter(|part| !part.is_empty());
                Value::array(parts.map(Value::string))
            }
            (Method::At, [Value::Regex(regex), rest @ ..]) => {
                let group = match rest {
                    [] => 0,
                    [Value::Int(group @ 0..)] => *group as usize,
                    _ => return Ok(None),
                };
                match self.groups(regex, text, 0, at)? {
                    Some(groups) => match groups.get(group).copied().flatten() {
                        Some((from, to)) => Value::string(&text[from..to]),
                        None => Value::Nil,
                    },
                    None => Value::Nil,
                }
            }
            (Method::Chars, []) => {
                self.allow_size(text.len() * 32, at)?;
                Value::array(text.chars().map(Value::string))
            }
            (Method::Index, [Value::Str(part)]) => match text.find(&**part) {
                Some(found) => Value::Int(text[..found].chars().count() as i64),
                None => Value::Nil,
            },
            (Method::Index, [Value::Regex(_)]) => return self.str(Method::Search, text, x),
            (Method::Scan, [pattern @ (Value::Regex(_) | Value::Str(_))]) => {
                let found = std::cell::RefCell::new(Vec::new());
                let keep = |whole: &str, groups: &[Group]| {
                    let part = |group: &Group| match group {
                        Some((from, to)) => Value::string(&text[*from..*to]),
                        None => Value::Nil,
                    };
                    found.borrow_mut().push(match groups {
                        [_] => Value::string(whole),
                        groups => Value::array(groups[1..].iter().map(part)),
                    });
                    Ok(String::new())
                };
                self.replace(text, pattern, true, &keep, at)?;
                Value::list(found.into_inner())
            }
            (Method::Tr, [Value::Str(from), Value::Str(to)])
                if !from.is_empty()
                    && !from.contains(['-', '^', '\\'])
                    && !to.contains(['-', '\\']) =>
            {
                let to: Vec<char> = to.chars().collect();
                let changed =
                    text.chars()
                        .filter_map(|c| match from.chars().position(|f| f == c) {
                            Some(n) => to.get(n).or(to.last()).copied(),
                            None => Some(c),
                        });
                Value::string(changed.collect::<String>())
            }
            (Method::Length | Method::Size, []) => Value::Int(text.chars().count() as i64),
            (Method::IsEmpty, []) => Value::Bool(text.is_empty()),
            (Method::StartsWith | Method::EndsWith, args) => {
                let mut any = false;
                for arg in args {
                    any |= match arg {
                        Value::Str(part) if method == Method::StartsWith => {
                            text.starts_with(&**part)
                        }
                        Value::Str(part) => text.ends_with(&**part),
                        // The leftmost match is the one that counts.
                        Value::Regex(regex) if method == Method::StartsWith => {
                            let found = self.groups(regex, text, 0, at)?;
                            found.is_some_and(|all| all[0].is_some_and(|(from, _)| from == 0))
                        }
                        _ => return Ok(None),
                    };
                }
                Value::Bool(any)
            }
            (Method::Includes, [Value::Str(part)]) => Value::Bool(text.contains(&**part)),
            (Method::Matches, [Value::Regex(regex)]) => {
                Value::Bool(self.is_match(regex, text, at)?)
            }
            (Method::Match, [Value::Regex(regex)]) => self.find_match(regex, text, at)?,
            (Method::Search, [Value::Regex(regex)]) => match self.groups(regex, text, 0, at)? {
                Some(groups) => {
                    let (from, _) = groups[0].expect("a match has a whole");
                    Value::Int(text[..from].chars().count() as i64)
                }
                None => Value::Nil,
            },
            (Method::Sub | Method::Gsub, [pattern, Value::Str(with)]) => {
                let replace = |_: &str, groups: &[Group]| self.expand(with, text, groups, at);
                let all = method == Method::Gsub;
                match self.replace(text, pattern, all, &replace, at)? {
                    Some(replaced) => Value::string(replaced),
                    None => return Ok(None),
                }
            }
            (Method::Split, [Value::Str(separator), limit @ ..]) => {
                let limit = match limit {
                    [] => 0,
                    [Value::Int(limit)] if *limit > 0 => *limit as usize,
                    _ => return Ok(None),
                };
                if separator.is_empty() || &**separator == " " {
                    return Ok(None);
                }
                let mut parts: Vec<&str> = match limit {
                    0 => text.split(&**separator).collect(),
                    limit => text.splitn(limit, &**separator).collect(),
                };
                while limit == 0 && parts.last().is_some_and(|part| part.is_empty()) {
                    parts.pop();
                }
                if text.is_empty() {
                    parts.clear();
                }
                self.allow_size(text.len() + parts.len() * 32, at)?;
                Value::array(parts.into_iter().map(Value::string))
            }
            (Method::Strip | Method::Lstrip | Method::Rstrip, []) if !has_zero() => {
                let text = match method {
                    Method::Lstrip => text.trim_start_matches(space),
                    Method::Rstrip => text.trim_end_matches(space),
                    _ => text.trim_matches(space),
                };
                Value::string(text)
            }
            (Method::Chomp, []) => {
                let rest = text.strip_suffix('\n');
                let rest = rest.map(|rest| rest.strip_suffix('\r').unwrap_or(rest));
                Value::string(rest.or(text.strip_suffix('\r')).unwrap_or(text))
            }
            (Method::Downcase, []) if ascii => Value::string(text.to_ascii_lowercase()),
            (Method::Upcase, []) if ascii => Value::string(text.to_ascii_uppercase()),
            (Method::Downcase | Method::Upcase, []) if text.chars().all(has_known_case) => {
                let mut out = String::new();
                for c in text.chars() {
                    match method {
                        Method::Downcase => out.extend(c.to_lowercase()),
                        _ => out.extend(c.to_uppercase()),
                    }
                }
                Value::string(out)
            }
            (Method::Capitalize, []) if ascii => {
                let mut text = text.to_ascii_lowercase();
                if let Some(first) = text.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                Value::string(text)
            }
            (Method::DeletePrefix, [Value::Str(part)]) => {
                Value::string(text.strip_prefix(&**part).unwrap_or(text))
            }
            (Method::DeleteSuffix, [Value::Str(part)]) => {
                Value::string(text.strip_suffix(&**part).unwrap_or(text))
            }
            (Method::ToI, []) => {
                let digits = text.trim_start_matches(space);
                let end = digits.find(|c: char| !c.is_ascii_digit());
                match &digits[..end.unwrap_or(digits.len())] {
                    "" if !digits.starts_with(['-', '+', '_']) => Value::Int(0),
                    number if !digits[number.len()..].starts_with('_') => match number.parse() {
                        Ok(number) => Value::Int(number),
                        Err(_) => return Ok(None),
                    },
                    _ => return Ok(None),
                }
            }
            (Method::At, [index]) => {
                let size = text.chars().count();
                let chars = |from: usize, to: usize| {
                    let part: String = text.chars().skip(from).take(to - from).collect();
                    Value::string(part)
                };
                match index {
                    Value::Int(_) => match self.index(index, size) {
                        Some(n) => chars(n, n + 1),
                        None => Value::Nil,
                    },
                    Value::Ints(from, to, exclusive) => {
                        match bounds(*from, *to, *exclusive, size) {
                            Some((from, to)) => chars(from, to),
                            None => Value::Nil,
                        }
                    }
                    Value::Str(part) if text.contains(&**part) => index.clone(),
                    Value::Str(_) => Value::Nil,
                    Value::Regex(regex) => match self.groups(regex, text, 0, at)? {
                        Some(groups) => {
                            let (from, to) = groups[0].expect("a match has a whole");
                            Value::string(&text[from..to])
                        }
                        None => Value::Nil,
                    },
                    _ => return Ok(None),
                }
            }
            (Method::Lines, []) => {
                let lines = text.split_inclusive('\n');
                Value::array(lines.map(Value::string))
            }
            _ => return Ok(None),
        }))
    }

    /// A place counted from either end.
    pub(super) fn index(&self, index: &Value<'r>, size: usize) -> Option<usize> {
        let Value::Int(index) = index else {
            return None;
        };
        let size = size as i64;
        let index = if *index < 0 { index + size } else { *index };
        (0..size).contains(&index).then_some(index as usize)
    }

    /// `\1` and `\\` in what `sub` puts in.
    fn expand(&self, with: &str, text: &str, groups: &[Group], at: Place) -> Flow<'r, String> {
        let mut out = String::new();
        let mut chars = with.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some(digit @ '0'..='9') => {
                    let group = groups.get(digit as usize - '0' as usize);
                    if let Some(Some((from, to))) = group {
                        out.push_str(&text[*from..*to]);
                    }
                }
                Some('&') => {
                    if let Some(Some((from, to))) = groups.first() {
                        out.push_str(&text[*from..*to]);
                    }
                }
                Some('k' | '`' | '\'') => {
                    return self.escape(at, "an unusual backslash in a replacement");
                }
                // It stands for itself.
                other => {
                    out.push('\\');
                    out.extend(other);
                }
            }
        }
        Ok(out)
    }

    /// `sub` and `gsub`. `None` for a pattern of another class.
    fn replace(
        &self,
        text: &str,
        pattern: &Value<'r>,
        all: bool,
        with: &dyn Fn(&str, &[Group]) -> Flow<'r, String>,
        at: Place,
    ) -> Flow<'r, Option<String>> {
        let find = |from: usize| match pattern {
            Value::Regex(regex) => self.groups(regex, text, from, at),
            Value::Str(part) => {
                let found = text[from..].find(&**part);
                Ok(found.map(|start| vec![Some((from + start, from + start + part.len()))]))
            }
            _ => unreachable!("asked below"),
        };
        if !matches!(pattern, Value::Regex(_) | Value::Str(_)) {
            return Ok(None);
        }
        let mut out = String::new();
        let (mut done, mut from) = (0, 0);
        while from <= text.len()
            && let Some(groups) = find(from)?
        {
            let (start, end) = groups[0].expect("a match has a whole");
            out.push_str(&text[done..start]);
            out.push_str(&with(&text[start..end], &groups)?);
            self.allow_size(out.len(), at)?;
            done = end;
            from = end;
            if start == end {
                // Nothing matched here, so the next search starts a character on.
                let next = text[end..].chars().next().map_or(1, char::len_utf8);
                from += next;
                if let Some(passed) = text.get(end..from) {
                    out.push_str(passed);
                    done = from;
                }
            }
            if !all {
                break;
            }
        }
        out.push_str(&text[done.min(text.len())..]);
        Ok(Some(out))
    }
}

fn compare_floats<'r>(method: Method, a: f64, b: f64) -> Option<Value<'r>> {
    Some(Value::Bool(match method {
        Method::Lt => a < b,
        Method::Le => a <= b,
        Method::Gt => a > b,
        Method::Ge => a >= b,
        _ => return None,
    }))
}

/// Where `[from..to]` starts and ends in something of this size, as Ruby counts.
/// `None` is its `nil`.
pub(super) fn bounds(from: Option<i64>, to: Option<i64>, exclusive: bool, size: usize) -> Group {
    let size = size as i64;
    let from = from.unwrap_or(0);
    let from = if from < 0 { from + size } else { from };
    if !(0..=size).contains(&from) {
        return None;
    }
    let to = match to {
        None => size,
        Some(to) => {
            let to = if to < 0 { to + size } else { to };
            if exclusive { to } else { to + 1 }
        }
    };
    let to = to.clamp(from, size);
    Some((from as usize, to as usize))
}

/// `"text"`, if it has only characters that we are sure of.
fn quoted(text: &str) -> Option<String> {
    let mut out = String::from("\"");
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '#' if matches!(chars.peek(), Some('{' | '$' | '@')) => out.push_str("\\#"),
            ' '..='~' => out.push(c),
            c if c.is_alphanumeric() => out.push(c),
            _ => return None,
        }
    }
    out.push('"');
    Some(out)
}

/// Whether a symbol needs no quotes, for the plainest kind.
fn is_plain_symbol(name: &str) -> bool {
    const OPERATORS: [&str; 28] = [
        "[]", "[]=", "+", "-", "*", "/", "%", "**", "==", "!=", "===", "=~", "!~", "!", "<", "<=",
        ">", ">=", "<=>", "<<", ">>", "&", "|", "^", "~", "+@", "-@", "`",
    ];
    let variable = ["@@", "@", "$"]
        .iter()
        .find_map(|sigil| name.strip_prefix(sigil));
    let body = variable.unwrap_or_else(|| name.strip_suffix(['?', '!', '=']).unwrap_or(name));
    body.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && body
            .chars()
            .all(|c| c.is_alphabetic() || c.is_ascii_alphanumeric() || c == '_')
        || OPERATORS.contains(&name)
}

impl<'r> Value<'r> {
    pub(super) fn list(values: Vec<Value<'r>>) -> Self {
        Value::Array(List::new(values))
    }
}

/// Whether Ruby and we change its case alike, whichever Unicode each knows.
fn has_known_case(c: char) -> bool {
    let is_cased = || !c.to_lowercase().eq([c]) || !c.to_uppercase().eq([c]);
    matches!(c, ..'\u{180}' | '\u{370}'..'\u{530}') || !is_cased()
}
