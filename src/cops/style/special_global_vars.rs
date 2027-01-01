//! Adapted from RuboCop's `style/special_global_vars.rb` and its `RequireLibrary` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Value};

/// What Perl calls them, and the names in English.
const NAMES: [(&str, &[&str]); 18] = [
    ("$:", &["$LOAD_PATH"]),
    ("$\"", &["$LOADED_FEATURES"]),
    ("$0", &["$PROGRAM_NAME"]),
    ("$!", &["$ERROR_INFO"]),
    ("$@", &["$ERROR_POSITION"]),
    ("$;", &["$FIELD_SEPARATOR", "$FS"]),
    ("$,", &["$OUTPUT_FIELD_SEPARATOR", "$OFS"]),
    ("$/", &["$INPUT_RECORD_SEPARATOR", "$RS"]),
    ("$\\", &["$OUTPUT_RECORD_SEPARATOR", "$ORS"]),
    ("$.", &["$INPUT_LINE_NUMBER", "$NR"]),
    ("$_", &["$LAST_READ_LINE"]),
    ("$>", &["$DEFAULT_OUTPUT"]),
    ("$<", &["$DEFAULT_INPUT"]),
    ("$$", &["$PROCESS_ID", "$PID"]),
    ("$?", &["$CHILD_STATUS"]),
    ("$~", &["$LAST_MATCH_INFO"]),
    ("$=", &["$IGNORECASE"]),
    ("$*", &["$ARGV", "ARGV"]),
];

/// These need no `require 'English'`.
const BUILT_IN: [&str; 4] = ["$LOAD_PATH", "$LOADED_FEATURES", "$PROGRAM_NAME", "ARGV"];

#[derive(Clone, Copy, PartialEq)]
enum Style {
    English,
    Perl,
    /// Perl's, except for those that have another name without a library.
    BuiltinEnglish,
}

const STYLES: [(&str, Style); 3] = [
    ("use_english_names", Style::English),
    ("use_perl_names", Style::Perl),
    ("use_builtin_english_names", Style::BuiltinEnglish),
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SpecialGlobalVars", |config| {
        Ok(SpecialGlobalVars {
            style: EnforcedStyle::new(config, &STYLES)?,
            requires_english: config.get("RequireEnglish").is_some_and(Value::is_truthy),
        })
    })
}

struct SpecialGlobalVars {
    style: EnforcedStyle<Style>,
    requires_english: bool,
}

/// Whether a correction has added `require 'English'`.
#[derive(Default)]
struct Required(bool);

impl Cop for SpecialGlobalVars {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Gvar])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let name = node.name().unwrap_or_default();
        let mut names = NAMES.iter();
        let names = names.find(|(perl, english)| *perl == name || english.contains(&name));
        let Some((perl, english)) = names else { return };
        if node.parent().is_some_and(|p| p.kind() == Kind::Alias) {
            return;
        }
        let is_built_in = BUILT_IN.contains(&english[0]);
        let fits = |style| match style {
            Style::English => name != *perl,
            Style::Perl => name == *perl,
            Style::BuiltinEnglish => (name != *perl) == is_built_in,
        };
        let style = self.style.chosen();
        if fits(style) {
            return self.style.correct_style_detected(cx);
        }
        let fitting = STYLES.iter().map(|(_, style)| *style);
        let fitting: Vec<Style> = fitting.filter(|style| fits(*style)).collect();
        self.style.ambiguous_style_detected(&fitting, cx);

        let (preferred, message) = match style {
            Style::English => (english[0], english_message(name, english)),
            _ => {
                let preferred = if name == *perl { english[0] } else { perl };
                (preferred, format!("Prefer `{preferred}` over `{name}`."))
            }
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            self.correct(node, preferred, fixer, cx);
        });
    }
}

fn english_message(name: &str, english: &[&str]) -> String {
    let (regular, library): (Vec<&str>, Vec<&str>) =
        english.iter().partition(|name| BUILT_IN.contains(name));
    let list = |names: &[&str]| names.join("` or `");
    let library = (!library.is_empty()).then(|| {
        let names = list(&library);
        format!("`{names}` from the stdlib 'English' module (don't forget to require it)")
    });
    let regular = (!regular.is_empty()).then(|| format!("`{}`", list(&regular)));
    let all: Vec<String> = library.into_iter().chain(regular).collect();
    format!("Prefer {} over `{name}`.", all.join(" or "))
}

impl SpecialGlobalVars {
    fn correct<'a>(&self, node: Node<'a>, name: &str, fixer: &mut Fixer, cx: &mut Cx<'a>) {
        // `#{$!}`
        let is_wrapper =
            |parent: &Node<'_>| parent.kind() == Kind::Begin && parent.child(1).is_none();
        let wrappers = std::iter::successors(Some(node), |n| n.parent().filter(is_wrapper));
        let node = wrappers.last().unwrap_or(node);
        let is_english = self.style.chosen() == Style::English;
        if is_english
            && self.requires_english
            && !BUILT_IN.contains(&name)
            && !std::mem::replace(&mut cx.state::<Required>().0, true)
        {
            require_english(node, fixer, cx);
        }
        let in_text = |parent: Node<'_>| parent.is_any(&[Kind::Dstr, Kind::Xstr, Kind::Regexp]);
        let text = match node.parent().is_some_and(in_text) {
            false => name.to_owned(),
            true if !is_english => format!("#{name}"),
            true if node.kind() == Kind::Begin => format!("#{{{name}}}"),
            true => format!("{{{name}}}"),
        };
        fixer.replace(node, text);
    }
}

/// `ensure_required`: adds the line at the top, unless one above has it.
fn require_english<'a>(node: Node<'a>, fixer: &mut Fixer, cx: &Cx<'a>) {
    let Some(root) = cx.root() else { return };
    let mut first = root;
    if root.kind() == Kind::Begin {
        let mut around = std::iter::once(node).chain(node.ancestors());
        let is_statement = |node: &Node<'_>| node.parent().is_some_and(|parent| parent.is(root));
        if let Some(statement) = around.find(is_statement) {
            if statement.left_siblings().any(requires_english) {
                return;
            }
            let others = statement.right_siblings();
            for other in others.filter(|other| requires_english(*other)) {
                fixer.remove(by_whole_lines_with_newline(cx, other));
            }
        }
        first = root.first_child().unwrap_or(root);
    }
    fixer.insert_before(first, "require 'English'\n");
}

fn requires_english(node: Node<'_>) -> bool {
    let is_kernel = |on: Node<'_>| on.is_global_const("Kernel");
    let mut arguments = node.arguments();
    let library = arguments.next().filter(|name| name.kind() == Kind::Str);
    node.kind() == Kind::Send
        && node.is_method("require")
        && node.receiver().is_none_or(is_kernel)
        && library.is_some_and(|name| name.str_value() == Some("English"))
        && arguments.next().is_none()
}
