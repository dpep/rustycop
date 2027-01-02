//! A file's directives as cops see them.

use super::{Directive, Directives, FROM_CONFIG, LineRange, Lines, TO_THE_END};
use crate::config::CopSet;
use crate::source::Comment;
use crate::tree::Ast;

/// `StatementEnd` for any tree.
pub(crate) type StatementEndOf = fn(&Ast, u32) -> Option<u32>;

/// What the command line hands the scan, for `Cx::directives`.
#[derive(Clone, Copy)]
pub(crate) struct WithNames<'a> {
    pub(crate) directives: &'a Directives,
    pub(crate) cops: &'a CopSet,
    pub(crate) statement_end: StatementEndOf,
}

/// The `# rubocop:` comments of a file, the lines they cover, and the names they can use.
#[derive(Clone, Copy)]
pub struct FileDirectives<'a> {
    pub(crate) with_names: WithNames<'a>,
    pub(crate) ast: &'a Ast,
}

/// Lines where a cop is off, both ends included.
#[derive(Clone, Copy, Debug)]
pub struct DisabledLines<'a> {
    pub cop: &'a str,
    /// `None` when config switches the cop off.
    pub first: Option<u32>,
    /// `None` when it stays off to the end.
    pub last: Option<u32>,
    /// `None` when config switches the cop off, even where a directive has an end to it.
    pub directive: Option<&'a Directive>,
}

impl<'a> FileDirectives<'a> {
    /// In source order.
    pub fn iter(&self) -> std::slice::Iter<'a, Directive> {
        self.with_names.directives.directives.iter()
    }

    /// `disabled_line_ranges`, by cop.
    pub fn disabled_lines(&self) -> impl Iterator<Item = DisabledLines<'a>> + use<'a> {
        let this = *self;
        let cops = this.with_names.directives.ranges.iter();
        cops.flat_map(move |(cop, ranges)| this.lines(cop, ranges))
    }

    /// Those of one cop, given its full name.
    pub fn disabled_lines_of(
        &self,
        cop: &str,
    ) -> impl Iterator<Item = DisabledLines<'a>> + use<'a> {
        let Directives { ranges, by_cop, .. } = self.with_names.directives;
        let (this, found) = (*self, by_cop.get(cop).map(|index| &ranges[*index]));
        let found = found.into_iter();
        found.flat_map(move |(cop, ranges)| this.lines(cop, ranges))
    }

    fn lines(
        self,
        cop: &'a str,
        ranges: &'a [LineRange],
    ) -> impl Iterator<Item = DisabledLines<'a>> {
        let directives = &self.with_names.directives.directives;
        ranges.iter().map(move |range| DisabledLines {
            cop,
            first: (range.first != FROM_CONFIG).then_some(range.first as u32),
            last: (range.last != TO_THE_END).then_some(range.last as u32),
            directive: range.directive.map(|index| &directives[index]),
        })
    }

    /// `statement_scope_after`: the lines of the statement that a `-next` directive in
    /// this comment is for.
    pub fn statement_after(&self, comment: &Comment) -> Option<(u32, u32)> {
        let lines = Lines::new(self.ast.source().text(), self.ast.comments());
        let first = lines.code_after(comment)?;
        let last = (self.with_names.statement_end)(self.ast, first).unwrap_or(first);
        Some((first, last.max(first)))
    }

    /// The cops that a directive names, with departments and `all` spelled out:
    /// `cop_names`.
    pub fn cops_of(&self, directive: &Directive) -> Vec<String> {
        directive.names(self.with_names.cops.config.registry())
    }

    pub fn is_department(&self, name: &str) -> bool {
        let registry = self.with_names.cops.config.registry();
        registry.is_department(name)
    }

    pub fn is_cop(&self, name: &str) -> bool {
        let registry = self.with_names.cops.config.registry();
        registry.index(name).is_some()
    }

    /// `disabled_names`: the cops that config or command line switch off.
    pub fn disabled_cops(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.with_names.cops.disabled_names()
    }

    /// Whether the config uses Ruby that may define cops we haven't heard of.
    pub fn may_lack_cops(&self) -> bool {
        self.with_names.cops.config.may_have_unknown_cops()
    }

    pub fn cop_names(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.with_names.cops.config.registry().names()
    }

    /// `qualified_cop_name`, for a name that may lack its department. `relocate` also
    /// corrects a wrong one. `None` if several departments have such a cop.
    pub fn qualify(&self, name: &str, relocate: bool) -> Option<String> {
        let registry = self.with_names.cops.config.registry();
        let qualified = registry.qualify(name, "", relocate).ok()?;
        Some(qualified.name)
    }

    /// The full name that a cop without a department once had.
    pub fn legacy_name(&self, name: &str) -> Option<&'a str> {
        self.with_names.cops.config.legacy_cop_name(name)
    }

    /// `Registry#enabled?`: whether config and command line switch the cop on. Its
    /// `Include` and `Exclude` have no say.
    pub fn is_enabled(&self, cop: &str) -> bool {
        self.with_names.cops.is_switched_on(cop)
    }
}
