use crate::cops::support::line_length_help::LineLength;
use crate::cops::support::parser_tokens::{LineToken, line_tokens, token_at, token_before};
use crate::cops::support::preceding_following_alignment::{
    AlignedEquals, aligned_with_preceding_equals_operator, assignments_in_group,
    is_aligned_with_something, is_assignment_to_align, is_comment_line, is_equal_sign,
    is_equals_operator, relevant_lines,
};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Token, TokenKind};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ExtraSpacing", |config| {
        Ok(ExtraSpacing {
            allows_alignment: config.is_on("AllowForAlignment"),
            allows_before_comments: config.is_on("AllowBeforeTrailingComments"),
            aligns_equal_signs: config.is_on("ForceEqualSignAlignment"),
            line_length: LineLength::new(config)?,
        })
    })
}

struct ExtraSpacing {
    allows_alignment: bool,
    allows_before_comments: bool,
    aligns_equal_signs: bool,
    line_length: LineLength,
}

impl Cop for ExtraSpacing {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        if cx.root().is_none() {
            return;
        }
        let mut places = wide_gaps(cx);
        let gaps = places.len();
        // The parser has no token for the space that starts a percent array.
        let arrays = cx.token_places(TokenKind::PercentArrayBegin);
        places.extend(arrays.map(|place| place + 2));
        if self.aligns_equal_signs {
            places.extend(cx.token_places(TokenKind::Equal));
            places.extend(cx.token_places(TokenKind::OpAssign));
        }
        if places.len() > gaps {
            places.sort_unstable();
            places.dedup();
        }
        let tokens = cx.tokens();
        let mut spacings = Spacings::default();
        let mut aligned = HashSet::new();
        for place in places {
            let Some(&token) = tokens.get(place).filter(|_| place > 0) else {
                continue;
            };
            if self.aligns_equal_signs && is_equal_sign(token) && is_assignment_to_align(cx, token)
            {
                self.check_assignment(token, &mut aligned, cx);
            } else {
                self.check_space(place, &mut spacings, cx);
            }
        }
    }
}

/// The tokens with more than one character between them and the one before, on one line.
fn wide_gaps(cx: &Cx<'_>) -> Vec<usize> {
    let text = cx.source().text().as_bytes();
    let tokens = cx.tokens();
    let mut places = Vec::new();
    let mut end = u32::MAX;
    for (place, token) in tokens.iter().enumerate() {
        if token.span.start > end.saturating_add(1)
            && text[end as usize] != b'\n'
            // The parser has a heredoc's text after its opening, and not what is next on
            // the line.
            && !matches!(
                tokens[place - 1].kind,
                TokenKind::Newline | TokenKind::HeredocBegin
            )
        {
            places.push(place);
        }
        end = token.span.end;
    }
    places
}

impl ExtraSpacing {
    fn check_space<'a>(&self, index: usize, spacings: &mut Spacings<'a>, cx: &mut Cx<'a>) {
        let tokens = cx.tokens();
        let right = tokens[index];
        if right.kind == TokenKind::Newline {
            return;
        }
        let before = match tokens[index - 1].kind {
            TokenKind::WordSeparator => tokens[index - 2].span,
            _ => token_before(cx, tokens, index),
        };
        let (at, _) = token_at(cx, tokens, index);
        if at.start < before.end + 2
            || cx.line(before.start) != cx.line(at.start)
            || self.allows_before_comments && starts_with_hash(right, at, cx)
        {
            return;
        }
        let space = Span::new(before.end, at.start - 1);
        if self.allows_alignment && is_aligned_alone(right, at, cx) {
            return;
        }
        let may_be_in_pair = right.kind == TokenKind::HashRocket
            || matches!(
                tokens[index - 1].kind,
                TokenKind::Label | TokenKind::LabelEnd | TokenKind::HashRocket
            );
        if may_be_in_pair && spacings.is_in_multiline_hash(space.start, cx) {
            spacings.ignored.push(at);
            return;
        }
        if self.allows_alignment && is_aligned_in_group(right, at, spacings, cx) {
            return;
        }
        cx.offense_with_fix(space, "Unnecessary spacing detected.", |fixer, _| {
            fixer.remove(space);
        });
    }

    fn check_assignment(&self, sign: Token, aligned: &mut HashSet<Span>, cx: &mut Cx<'_>) {
        if aligned_with_preceding_equals_operator(cx, sign.span) != AlignedEquals::No {
            return;
        }
        let signs = assignments_in_group(cx, sign.span);
        let align_to = signs.iter().map(|sign| align_column(*sign, cx)).max();
        let align_to = align_to.unwrap_or(0);
        let padding = |sign: Token, cx: &Cx<'_>| align_to - i64::from(cx.column(sign.span.end));
        if let Some(max) = self.line_length.max {
            let is_too_long = |&sign: &Token| {
                let line = cx.line_text(cx.line(sign.span.start));
                let padding = padding(sign, cx);
                padding > 0 && self.line_length.of(line) + padding > max
            };
            if signs.iter().any(is_too_long) {
                return;
            }
        }
        let message = "`=` is not aligned with the preceding assignment.";
        cx.offense_with_fix(sign, message, |fixer, cx| {
            for sign in signs {
                if !aligned.insert(sign.span) {
                    continue;
                }
                let padding = padding(sign, cx);
                if padding > 0 {
                    fixer.insert_before(sign, " ".repeat(padding as usize));
                } else if padding < 0 {
                    fixer.remove_preceding(sign, -padding as u32);
                }
            }
        });
    }
}

/// `token.text.start_with?('#')`, where a string's text is its value.
fn starts_with_hash(token: Token, at: Span, cx: &Cx<'_>) -> bool {
    let code = cx.text(at);
    match token.kind {
        TokenKind::Comment => code.starts_with('#'),
        TokenKind::StringBegin if at != token.span => {
            code.starts_with("'#") || code.starts_with("\"#") || code.starts_with("\"\\#")
        }
        TokenKind::Character => code.starts_with("?#"),
        _ => false,
    }
}

/// `aligned_tok?`, for what doesn't depend on the lines around it.
fn is_aligned_alone(token: Token, at: Span, cx: &mut Cx<'_>) -> bool {
    if token.kind == TokenKind::Comment {
        return is_aligned_comment(at, cx);
    }
    is_equals_operator(token, cx) && is_aligned_with_something(cx, at)
}

/// `aligned_tok?`, for the rest.
fn is_aligned_in_group<'a>(
    token: Token,
    at: Span,
    spacings: &mut Spacings<'a>,
    cx: &mut Cx<'a>,
) -> bool {
    token.kind != TokenKind::Comment
        && !is_equals_operator(token, cx)
        && is_aligned_with_something(cx, at)
        && spacings.varies(at, cx)
}

/// The comment before it or after it, on whatever line, starts at the same column.
fn is_aligned_comment(at: Span, cx: &Cx<'_>) -> bool {
    let comments = cx.comments();
    let place = comments.partition_point(|comment| comment.span.start < at.start);
    let neighbours = [place.checked_sub(1), Some(place + 1)];
    let column = cx.column(at.start);
    neighbours.into_iter().flatten().any(|place| {
        let comment = comments.get(place);
        comment.is_some_and(|comment| cx.column(comment.span.start) == column)
    })
}

/// Where the sign would end if there were one space before it.
fn align_column(sign: Token, cx: &Cx<'_>) -> i64 {
    let line = cx.source().line_span(cx.line(sign.span.start));
    let leading = cx.text(Span::new(line.start, sign.span.start));
    let spaces = leading.len() - leading.trim_end_matches(' ').len();
    i64::from(cx.column(sign.span.end)) - spaces as i64 + 1
}

/// What the cop needs to know of a file's tree, found in one go.
struct TreeFacts {
    /// First and last lines of methods.
    boundaries: HashSet<u32>,
    /// Between the keys and values of hashes that have more than one line, in order.
    hash_spaces: Vec<Span>,
    /// Where blocks, lambdas and loops open. The parser has types for each of these,
    /// where we have the same token.
    openings: HashMap<u32, &'static str>,
}

impl TreeFacts {
    fn of(cx: &Cx<'_>) -> Self {
        let mut boundaries = HashSet::new();
        let mut hash_spaces = Vec::new();
        let mut openings = HashMap::new();
        for node in cx.root().into_iter().flat_map(Node::each_node) {
            let mut open = |detail| {
                if let Some(at) = node.loc(Part::Begin) {
                    openings.insert(at.start, detail);
                }
            };
            match node.kind() {
                Kind::Def | Kind::Defs => {
                    boundaries.extend([node.first_line(), node.last_line()]);
                }
                Kind::Pair => {
                    if let (Some(key), Some(value)) = (node.key(), node.pair_value())
                        && key.span().end + 1 < value.span().start
                        && node.parent().is_some_and(Node::is_multiline)
                    {
                        hash_spaces.push(Span::new(key.span().end, value.span().start));
                    }
                }
                Kind::For | Kind::While | Kind::Until if node.loc_is(Part::Begin, "do") => {
                    open("loop");
                }
                kind if kind.is_any_block() => {
                    let Some(send) = node.send_node() else {
                        continue;
                    };
                    if send.is_lambda_literal() {
                        open("lambda");
                    } else if node.has_keywords()
                        && send.has_arguments()
                        && !send.is_parenthesized()
                    {
                        open("command");
                    }
                }
                _ => {}
            }
        }
        hash_spaces.sort_unstable_by_key(|space| space.start);
        Self {
            boundaries,
            hash_spaces,
            openings,
        }
    }
}

/// A token that isn't the first on its line.
#[derive(Clone, Copy)]
struct Placed<'a> {
    token: LineToken<'a>,
    line: u32,
    column: u32,
    /// What is between it and the one before.
    spacing: u32,
}

impl Placed<'_> {
    fn is_like(&self, other: &Placed<'_>) -> bool {
        self.column == other.column && self.token.has_type_of(&other.token)
    }
}

/// How far tokens are from the ones before them, in the lines around an extra space.
#[derive(Default)]
struct Spacings<'a> {
    on_lines: HashMap<u32, Rc<[Placed<'a>]>>,
    /// Which group a line is in.
    group_of: HashMap<u32, usize>,
    groups: Vec<Group<'a>>,
    tree: Option<Rc<TreeFacts>>,
    /// Extra spaces in hashes, which are no offenses, since the last group was made.
    ignored: Vec<Span>,
}

/// Lines at one indentation with no blank line between them.
struct Group<'a> {
    /// By column, and then by line.
    tokens: Vec<Placed<'a>>,
    /// What is known of the tokens of a type at a column.
    verdicts: Vec<(Placed<'a>, bool)>,
}

impl<'a> Spacings<'a> {
    /// `spacing_varies?`
    fn varies(&mut self, at: Span, cx: &mut Cx<'a>) -> bool {
        let line = cx.line(at.start);
        let on_line = self.on_line(line, cx);
        let Some(&placed) = on_line
            .iter()
            .find(|placed| placed.token.span.start == at.start)
        else {
            return false;
        };
        let group = self.group_with(line, cx);
        let group = &mut self.groups[group];
        let in_column = group.in_column(placed.column);
        let like = in_column.iter().filter(|other| other.is_like(&placed));
        if like.count() > 1 {
            group.may_be_uniform(placed)
        } else if in_column.len() > 1 {
            distinct_spacings(in_column).len() > 1
        } else {
            let last = cx.source().code_line_count();
            self.nearest_differs(placed, &mut (1..line).rev(), cx)
                || self.nearest_differs(placed, &mut (line + 1..=last), cx)
        }
    }

    fn on_line(&mut self, line: u32, cx: &Cx<'a>) -> Rc<[Placed<'a>]> {
        let tree = self.tree(cx);
        let on_line = self.on_lines.entry(line).or_insert_with(|| {
            let mut tokens = line_tokens(cx, line);
            for token in &mut tokens {
                if let Some(detail) = tree.openings.get(&token.span.start) {
                    token.detail = detail;
                }
            }
            let pairs = tokens.windows(2).map(|pair| Placed {
                token: pair[1],
                line,
                column: cx.column(pair[1].span.start),
                spacing: pair[1].span.start.saturating_sub(pair[0].span.end),
            });
            pairs.collect()
        });
        on_line.clone()
    }

    /// `alignment_lines`: the lines found first tell the group for all of them. RuboCop
    /// looks at the groups of ignored spaces too, which may then be those first lines.
    fn group_with(&mut self, line: u32, cx: &mut Cx<'a>) -> usize {
        for at in std::mem::take(&mut self.ignored) {
            if is_aligned_with_something(cx, at) {
                self.group_with(cx.line(at.start), cx);
            }
        }
        if let Some(&group) = self.group_of.get(&line) {
            return group;
        }
        let last = cx.source().code_line_count();
        let tree = self.tree(cx);
        let is_boundary = |line| tree.boundaries.contains(&line);
        let mut lines: Vec<u32> = relevant_lines(cx, (1..=line).rev(), is_boundary)
            .chain(relevant_lines(cx, line..=last, is_boundary))
            .collect();
        lines.sort_unstable();
        lines.dedup();
        lines.retain(|&line| !is_comment_line(cx, line));
        let mut tokens = Vec::new();
        for &line in &lines {
            self.group_of.insert(line, self.groups.len());
            tokens.extend_from_slice(&self.on_line(line, cx));
        }
        tokens.sort_by_key(|placed| placed.column);
        let verdicts = Vec::new();
        self.groups.push(Group { tokens, verdicts });
        self.groups.len() - 1
    }

    fn tree(&mut self, cx: &Cx<'a>) -> Rc<TreeFacts> {
        let tree = self.tree.get_or_insert_with(|| Rc::new(TreeFacts::of(cx)));
        tree.clone()
    }

    /// `nearest_spacing_differs?`
    fn nearest_differs(
        &mut self,
        placed: Placed<'a>,
        lines: &mut dyn Iterator<Item = u32>,
        cx: &mut Cx<'a>,
    ) -> bool {
        let tree = self.tree(cx);
        for line in lines {
            if tree.boundaries.contains(&line) {
                return false;
            }
            if is_comment_line(cx, line) {
                continue;
            }
            let on_line = self.on_line(line, cx);
            if let Some(other) = on_line.iter().find(|other| other.column == placed.column) {
                return other.spacing != placed.spacing;
            }
        }
        false
    }

    /// `Layout/HashAlignment` is for the space there.
    fn is_in_multiline_hash(&mut self, offset: u32, cx: &Cx<'a>) -> bool {
        let tree = self.tree(cx);
        let spaces = &tree.hash_spaces;
        let after = spaces.partition_point(|space| space.start <= offset);
        after > 0 && offset < spaces[after - 1].end
    }
}

impl<'a> Group<'a> {
    fn in_column(&self, column: u32) -> &[Placed<'a>] {
        let start = self.tokens.partition_point(|other| other.column < column);
        let end = self.tokens.partition_point(|other| other.column <= column);
        &self.tokens[start..end]
    }

    /// `uniform_alignment_allowed?`
    fn may_be_uniform(&mut self, placed: Placed<'a>) -> bool {
        let mut verdicts = self.verdicts.iter();
        if let Some((_, verdict)) = verdicts.find(|(known, _)| known.is_like(&placed)) {
            return *verdict;
        }
        let in_column = self.in_column(placed.column);
        let like = || in_column.iter().filter(|other| other.is_like(&placed));
        let spacings = distinct_spacings(like());
        let wide = distinct_spacings(in_column)
            .into_iter()
            .filter(|&spacing| spacing > 0);
        let lines: HashSet<u32> = like().map(|placed| placed.line).collect();
        let verdict =
            spacings.len() > 1 || wide.count() > 1 || self.varies_elsewhere(placed.column, &lines);
        self.verdicts.push((placed, verdict));
        verdict
    }

    /// `aligned_on_other_column?`: the lines have other tokens that are lined up.
    fn varies_elsewhere(&self, column: u32, lines: &HashSet<u32>) -> bool {
        let mut columns = self.tokens.chunk_by(|a, b| a.column == b.column);
        columns.any(|tokens| {
            let on_lines = tokens.iter().filter(|token| lines.contains(&token.line));
            tokens[0].column != column && distinct_spacings(on_lines).len() > 1
        })
    }
}

fn distinct_spacings<'t, 'a: 't>(tokens: impl IntoIterator<Item = &'t Placed<'a>>) -> Vec<u32> {
    let mut spacings: Vec<u32> = tokens.into_iter().map(|token| token.spacing).collect();
    spacings.sort_unstable();
    spacings.dedup();
    spacings
}
