//! What a cop sees of the file, and how it reports.

use super::{Allowed, Fixer, Offense, Severity};
use crate::directive::{FileDirectives, WithNames};
use crate::engine::{ActiveCop, Correcting};
use crate::scopes::Scope;
use crate::source::{Comment, Source, Span, Token, TokenKind};
use crate::tree::{Ast, Diagnostic, Node, NodeId};
use rustc_hash::FxHashSet;
use std::any::{Any, TypeId};
use std::borrow::Cow;

/// Whether a directive covers any line of a range for a cop.
pub(crate) type Suppresses<'a> = &'a dyn Fn(&str, u32, u32) -> bool;

/// A hook that is called once per file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hook {
    Start,
    End,
}

/// An offense as reported, in bytes.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    /// The cop's place in the plan.
    pub(crate) cop: usize,
    /// `None` for an offense of the whole file.
    pub(crate) at: Option<Span>,
    pub(crate) message: Cow<'static, str>,
    pub(crate) severity: Severity,
    pub(crate) suppressed: bool,
    pub(crate) fix: Option<Fixer>,
    pub(crate) corrected: bool,
}

/// A cop that panicked.
#[derive(Clone, Debug)]
pub(crate) struct Problem {
    pub(crate) cop: usize,
    pub(crate) message: String,
    /// The place in the cop's code.
    pub(crate) thrown_at: String,
    pub(crate) node: Option<NodeId>,
}

/// A worker's buffers, reused from file to file.
#[derive(Default)]
pub(crate) struct Scratch {
    /// By cop. Few cops keep more than one type.
    states: Vec<Vec<(TypeId, Box<dyn Any>)>>,
    /// The cops that have any.
    stateful: Vec<usize>,
    reported: FxHashSet<(usize, Span)>,
    /// By cop.
    allowed: Vec<Allowed>,
    /// The cops that have any.
    allowing: Vec<usize>,
    pub(crate) found: Vec<Found>,
    pub(crate) problems: Vec<Problem>,
    /// Cops that left the file to RuboCop, and why.
    pub(crate) handed_over: Vec<(usize, String)>,
    /// Set by a hook that the cop doesn't override.
    pub(crate) not_overridden: Option<Hook>,
}

impl Scratch {
    pub(crate) fn start(&mut self, cops: usize) {
        for cop in self.stateful.drain(..) {
            self.states[cop].clear();
        }
        self.states
            .resize_with(cops.max(self.states.len()), Vec::new);
        self.allowed
            .resize_with(cops.max(self.allowed.len()), Allowed::default);
        self.reported.clear();
        self.found.clear();
        self.problems.clear();
        self.handed_over.clear();
    }
}

impl Scratch {
    pub(crate) fn is_handed_over(&self, cop: usize) -> bool {
        self.handed_over.iter().any(|(known, _)| *known == cop)
    }

    /// What each cop noted, by its place in the plan.
    pub(crate) fn take_allowed(&mut self) -> impl Iterator<Item = (usize, Allowed)> {
        let allowed = &mut self.allowed;
        let cops = self.allowing.drain(..);
        cops.map(|cop| (cop, std::mem::take(&mut allowed[cop])))
    }
}

/// A cop's view of the file being linted.
pub struct Cx<'a> {
    pub(crate) ast: &'a Ast,
    pub(crate) cops: &'a [ActiveCop],
    /// The one being called.
    pub(crate) cop: usize,
    pub(crate) scratch: &'a mut Scratch,
    pub(crate) suppresses: Suppresses<'a>,
    pub(crate) directives: Option<WithNames<'a>>,
    pub(crate) correcting: Option<Correcting>,
}

/// The file.
impl<'a> Cx<'a> {
    pub fn node(&self, id: NodeId) -> Node<'a> {
        self.ast.node(id)
    }

    /// The outermost node. A file without code has none.
    pub fn root(&self) -> Option<Node<'a>> {
        self.ast.root()
    }

    pub fn path(&self) -> &'a str {
        self.ast.source().path()
    }

    pub fn source(&self) -> &'a Source {
        self.ast.source()
    }

    /// The source of a node, token, comment or span.
    pub fn text(&self, at: impl Into<Span>) -> &'a str {
        self.ast.source().slice(at.into())
    }

    /// The 1-based line of an offset.
    pub fn line(&self, offset: u32) -> u32 {
        self.ast.source().line(offset)
    }

    /// The 0-based column of an offset, in characters.
    pub fn column(&self, offset: u32) -> u32 {
        self.ast.source().column(offset)
    }

    /// A 1-based line without its newline.
    pub fn line_text(&self, line: u32) -> &'a str {
        self.ast.source().line_text(line)
    }

    /// In source order.
    pub fn comments(&self) -> &'a [Comment] {
        self.ast.comments()
    }

    /// The comments that start inside a node or span.
    pub fn comments_in(&self, at: impl Into<Span>) -> &'a [Comment] {
        within(self.ast.comments(), at.into())
    }

    /// RuboCop's `comment_at_line`, for a 1-based line.
    pub fn comment_on_line(&self, line: u32) -> Option<&'a Comment> {
        let comments = self.ast.comments();
        let at = comments.partition_point(|comment| comment.line < line);
        comments.get(at).filter(|comment| comment.line == line)
    }

    /// The `# rubocop:disable` or other directive in a comment, without what
    /// follows ` -- `.
    pub fn directive(&self, comment: &Comment) -> Option<Span> {
        let (start, end) = crate::directive::find(self.text(*comment))?;
        let offset = |at: usize| comment.span.start + at as u32;
        Some(Span::new(offset(start), offset(end)))
    }

    /// Whether directives turn a cop off at a line: the opposite of
    /// `cop_enabled_at_line?`.
    pub fn is_disabled_at(&self, cop: &str, line: u32) -> bool {
        (self.suppresses)(cop, line, line)
    }

    /// The file's `# rubocop:` comments.
    ///
    /// # Panics
    /// Unless the cop's `interests` say `directives()`.
    #[track_caller]
    pub fn directives(&self) -> FileDirectives<'a> {
        assert!(
            self.cops[self.cop].wants_directives,
            "say `directives()` in `interests`"
        );
        FileDirectives {
            with_names: self.directives.expect("only tests scan without directives"),
            ast: self.ast,
        }
    }

    /// In source order, comments included.
    ///
    /// # Panics
    /// Unless the cop's `interests` say `tokens()`.
    #[track_caller]
    pub fn tokens(&self) -> &'a [Token] {
        assert!(
            self.cops[self.cop].wants_tokens,
            "say `tokens()` in `interests`, so that the file's tokens are collected"
        );
        self.ast.tokens()
    }

    /// Where RuboCop's last token starts, which needn't be the last of `tokens`.
    pub fn last_token_start(&self) -> Option<u32> {
        self.ast.last_token_start()
    }

    /// The tokens that start inside a node or span.
    #[track_caller]
    pub fn tokens_in(&self, at: impl Into<Span>) -> &'a [Token] {
        within(self.tokens(), at.into())
    }

    /// The places in `tokens` of those of one kind. Cheaper than going through all
    /// tokens, as the cops share the work.
    ///
    /// # Panics
    /// As `tokens` does.
    #[track_caller]
    pub fn token_places(&self, kind: TokenKind) -> impl Iterator<Item = usize> + use<'a> {
        self.tokens();
        self.ast.token_places(kind)
    }

    /// What the parser warns about, such as an ambiguous operator.
    pub fn warnings(&self) -> &'a [Diagnostic] {
        self.ast.warnings()
    }

    /// The file's scopes and their local variables, worked out when the first cop
    /// asks. In the order they end, so an inner scope comes before the one around it.
    pub fn scopes(
        &self,
    ) -> impl DoubleEndedIterator<Item = Scope<'a>> + ExactSizeIterator + use<'a> {
        crate::scopes::scopes(self.ast)
    }

    /// Parses another piece of code as if it were in this file. `None` if it is
    /// invalid.
    pub fn parse(&self, code: impl Into<String>) -> Option<Ast> {
        Ast::of(self.path(), code.into(), self.ast.version()).ok()
    }

    /// The source with a fix made, to parse and compare. `None` if its edits
    /// conflict.
    pub fn edited(&self, fix: impl FnOnce(&mut Fixer)) -> Option<String> {
        Fixer::trial(self.source().text(), fix)
    }
}

fn within<T: Copy + Into<Span>>(items: &[T], at: Span) -> &[T] {
    let from = |offset| items.partition_point(|&item| item.into().start < offset);
    &items[from(at.start)..from(at.end)]
}

/// State and offenses.
impl<'a> Cx<'a> {
    /// This cop's state for this file, one value of each type. Keep `NodeId`s
    /// in it, and turn them back with `node`.
    pub fn state<T: Default + 'static>(&mut self) -> &mut T {
        let states = &mut self.scratch.states[self.cop];
        let id = TypeId::of::<T>();
        let index = match states.iter().position(|(known, _)| *known == id) {
            Some(index) => index,
            None => {
                if states.is_empty() {
                    self.scratch.stateful.push(self.cop);
                }
                states.push((id, Box::<T>::default()));
                states.len() - 1
            }
        };
        let state = states[index].1.downcast_mut();
        state.expect("states are stored by their type")
    }

    /// Reports a node, token, comment or span, once: what this cop already reported is
    /// left out.
    pub fn offense(&mut self, at: impl Into<Span>, message: impl Into<Cow<'static, str>>) {
        self.offense_with_fix(at, message, |_, _| {});
    }

    /// `fix` runs at once, in every mode, unless this cop already reported the range or
    /// a directive covers it: whether an offense is correctable is part of a plain lint
    /// run's output. Without an edit it isn't.
    pub fn offense_with_fix(
        &mut self,
        at: impl Into<Span>,
        message: impl Into<Cow<'static, str>>,
        fix: impl FnOnce(&mut Fixer, &mut Self),
    ) {
        let offense = Offense {
            at: at.into(),
            message: message.into(),
            severity: None,
        };
        self.report(offense, fix);
    }

    /// `offense_with_fix`, with a severity.
    pub(crate) fn report(&mut self, offense: Offense, fix: impl FnOnce(&mut Fixer, &mut Self)) {
        let at = offense.at;
        if !self.scratch.reported.insert((self.cop, at)) {
            return;
        }
        let suppressed = self.is_suppressed(self.line(at.start), self.line(at.end));
        let fix = if suppressed {
            None
        } else {
            let mut fixer = Fixer::new(self.source().text().len() as u32);
            fix(&mut fixer, self);
            (!fixer.is_empty()).then_some(fixer)
        };
        self.push(Some(at), offense.message, offense.severity, suppressed, fix);
    }

    /// An offense of the file as a whole, which RuboCop places on line 1.
    pub fn global_offense(&mut self, message: impl Into<Cow<'static, str>>) {
        let suppressed = self.is_suppressed(1, 1);
        self.push(None, message.into(), None, suppressed, None);
    }

    /// Leaves this file to RuboCop, because the cop can't tell what RuboCop would
    /// say of it: what it reported there is dropped, and it isn't called again.
    /// For rare code only, as RuboCop then inspects all of the file, and only for
    /// a cop that the project's RuboCop has too: for another, the run fails.
    ///
    /// `reason` is for the people who run the cop: `--profile` shows it. With
    /// `--no-fallback` nobody checks the file for this cop, the exit status
    /// doesn't show that, and a note on stderr names the cop, the file and the
    /// reason.
    pub fn hand_over(&mut self, reason: impl Into<String>) {
        if !self.scratch.is_handed_over(self.cop) {
            self.scratch.handed_over.push((self.cop, reason.into()));
        }
    }

    /// RuboCop's `autocorrect?`: whether this run corrects what this cop reports. Only
    /// for a cop that RuboCop has report something else then.
    pub fn applies_fixes(&self) -> bool {
        let cop = &self.cops[self.cop];
        self.correcting
            .is_some_and(|correcting| cop.applies_fixes(correcting))
    }

    fn allowed(&mut self) -> &mut Allowed {
        let allowed = &mut self.scratch.allowed[self.cop];
        if allowed.is_empty() {
            self.scratch.allowing.push(self.cop);
        }
        allowed
    }

    fn is_suppressed(&self, first_line: u32, last_line: u32) -> bool {
        (self.suppresses)(self.cops[self.cop].name(), first_line, last_line)
    }

    fn push(
        &mut self,
        at: Option<Span>,
        message: Cow<'static, str>,
        severity: Option<Severity>,
        suppressed: bool,
        fix: Option<Fixer>,
    ) {
        self.scratch.found.push(Found {
            cop: self.cop,
            at,
            message,
            severity: self.cops[self.cop].severity(severity),
            suppressed,
            fix,
            corrected: false,
        });
    }

    pub(crate) fn not_overridden(&mut self, hook: Hook) {
        self.scratch.not_overridden = Some(hook);
    }
}

/// What `--auto-gen-config` writes to a todo file instead of excluding files: a
/// setting that allows what the cop found. Call these where the Ruby does, which is
/// often inside the fix. They cost little, so they run on every lint.
/// `support::configurable_enforced_style` has those for an `EnforcedStyle`.
impl Cx<'_> {
    /// `exclude_limit`: the value that a limit such as `Max` would need. In Ruby
    /// `self.max = value`.
    pub fn exclude_limit(&mut self, option: impl Into<Cow<'static, str>>, value: i64) {
        self.allowed().limit(option, value);
    }

    /// `config_to_allow_offenses = { 'Enabled' => false }`, which
    /// `no_acceptable_style!`, `conflicting_styles_detected` and
    /// `unrecognized_style_detected` do.
    pub fn no_acceptable_style(&mut self) {
        self.allowed().none();
    }

    /// `style_detected`, for an option and the styles that a piece of code fits.
    /// Where the Ruby gives a String instead of a Symbol, RuboCop notes `nil`:
    /// say `""`.
    #[inline]
    pub fn style_detected<S: Into<Cow<'static, str>> + AsRef<str> + Clone>(
        &mut self,
        option: impl Into<Cow<'static, str>> + AsRef<str>,
        styles: &[S],
    ) {
        if let [style] = styles
            && self.scratch.allowed[self.cop].is_just(option.as_ref(), style.as_ref())
        {
            return;
        }
        self.allowed().styles(option, styles.iter().cloned());
    }

    /// `array_style_detected`, for an array in percent syntax or in brackets.
    pub fn array_style_detected(&mut self, percent: bool, size: u32) {
        self.allowed().array(percent, size);
    }

    /// What `Layout/SpaceBeforeBlockBraces` notes of empty braces: their style, and
    /// whether it is the one that config asks for.
    pub fn empty_braces_detected(&mut self, used: impl Into<Cow<'static, str>>, enforced: bool) {
        self.allowed().empty_braces(used, enforced);
    }
}
