//! RuboCop's command line, parsed as Ruby's `OptionParser` does: options
//! anywhere, unique abbreviations, `-fjson`, and `--` to end them.

use super::similar_to;
use super::todo::TodoOptions;
use crate::config::{LoadOptions, SEVERITIES, Selection};
use crate::cop::Severity;
use crate::engine::Correcting;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Takes {
    Nothing,
    Value,
    /// A value if the next argument doesn't look like an option.
    Maybe,
}
use Takes::{Maybe, Nothing, Value};

/// What happens to an option of RuboCop's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Support {
    Yes,
    /// We don't have it, so RuboCop runs the whole command.
    RunsRuboCop,
}
use Support::{RunsRuboCop, Yes};

struct Flag {
    name: &'static str,
    short: Option<char>,
    takes: Takes,
    /// Whether `--no-NAME` exists too.
    negatable: bool,
    support: Support,
    /// `VALUE  what it does`, empty for what `--help` leaves out.
    help: &'static str,
}

const fn flag(
    name: &'static str,
    short: Option<char>,
    takes: Takes,
    support: Support,
    help: &'static str,
) -> Flag {
    Flag {
        name,
        short,
        takes,
        negatable: false,
        support,
        help,
    }
}

const fn either(
    name: &'static str,
    short: Option<char>,
    support: Support,
    help: &'static str,
) -> Flag {
    Flag {
        negatable: true,
        ..flag(name, short, Nothing, support, help)
    }
}

#[rustfmt::skip]
const FLAGS: &[Flag] = &[
    flag("only", None, Maybe, Yes, "COP,...  Run only these cops or departments"),
    flag("except", None, Maybe, Yes, "COP,...  Leave these cops or departments out"),
    flag("lint", Some('l'), Nothing, Yes, "Run only the Lint department"),
    flag("safe", None, Nothing, Yes, "Run only safe cops"),
    flag("only-guide-cops", None, Nothing, Yes, "Run only cops that link to a style guide"),
    flag("enable-pending-cops", None, Nothing, Yes, "Run pending cops"),
    flag("disable-pending-cops", None, Nothing, Yes, "Don't run pending cops"),
    flag("enable-all-cops", None, Nothing, Yes, "Run every cop that config doesn't name"),
    flag("disable-all-cops", None, Nothing, Yes, "Run only cops that config names"),
    either("preview", None, Yes, "Opt in to cops and behavior in preview"),
    flag("ignore-disable-comments", None, Nothing, Yes, "Report offenses that directives disable"),
    flag("config", Some('c'), Value, Yes, "FILE  Use this config for every file"),
    flag("force-default-config", None, Nothing, Yes, "Ignore the project's config"),
    flag("changed", None, Maybe, Yes, "REVISION  Inspect only files that differ from this git revision (default: HEAD), and untracked ones"),
    flag("ignore-parent-exclusion", None, Nothing, Yes, "Don't inherit AllCops/Exclude from parent directories"),
    flag("ignore-unrecognized-cops", None, Nothing, Yes, "Allow unknown cops in config"),
    flag("force-exclusion", None, Nothing, Yes, "Apply excludes to files named here too"),
    flag("only-recognized-file-types", None, Nothing, Yes, "Skip files named here that aren't Ruby"),
    flag("stdin", Some('s'), Value, Yes, "FILE  Read the source from stdin, as if it were FILE"),
    flag("fail-fast", Some('F'), Nothing, Yes, "Stop after the first file with offenses, newest first"),
    flag("fail-level", None, Value, Yes, "SEVERITY  Lowest severity that fails the run"),
    flag("format", Some('f'), Value, Yes, "NAME  progress, simple, clang, json, emacs, quiet, files, offenses, github; RuboCop writes its others"),
    flag("out", Some('o'), Value, Yes, "FILE  Write the preceding format to a file"),
    either("display-cop-names", Some('D'), Yes, "Name the cop in messages (default)"),
    flag("extra-details", Some('E'), Nothing, Yes, "Add details to messages"),
    flag("display-style-guide", Some('S'), Nothing, Yes, "Add style guide links to messages"),
    flag("display-only-fail-level-offenses", None, Nothing, Yes, "Leave out offenses below the fail level"),
    flag("display-only-correctable", None, Nothing, Yes, "Show only correctable offenses"),
    flag("display-only-safe-correctable", None, Nothing, Yes, "Show only offenses that are safe to correct"),
    flag("max-offenses-per-cop", None, Value, Yes, "COUNT  Show at most this many offenses of each cop"),
    flag("display-suppressed", None, Nothing, Yes, "Show offenses that directives disable"),
    flag("display-time", None, Nothing, Yes, "Print the elapsed time"),
    flag("stderr", None, Nothing, Yes, "Write results to stderr"),
    either("color", None, Yes, "Force color on or off"),
    flag("list-target-files", Some('L'), Nothing, Yes, "List the files that would be inspected"),
    flag("show-cops", None, Maybe, Yes, "COP,...  Print cops and their config"),
    flag("explain", None, Value, Yes, "COP,...  Say what these cops do, and why they are on or off here, or in the files named"),
    flag("docs", None, Maybe, Yes, "COP,...  Print the address of their documentation"),
    flag("show-docs-url", None, Maybe, Yes, "COP,...  RuboCop's spelling of --docs, which takes full names only"),
    either("parallel", Some('P'), Yes, "Inspect files in parallel, also with options such as --cache-root that RuboCop takes for a reason not to"),
    flag("cache", Some('C'), Value, Yes, "FLAG  Whether to keep RuboCop's results for the next run: true or false"),
    flag("cache-root", None, Value, Yes, "DIR  Keep them in rustycop_cache in this directory"),
    flag("plugin", None, Value, RunsRuboCop, ""),
    flag("require", Some('r'), Value, RunsRuboCop, ""),
    flag("for-rubocop", None, Nothing, Yes, "How a Ruby class asks for cops in Rust, see docs/custom-cops.md"),
    flag("claude-hook", None, Nothing, Yes, "How Claude Code has its edits linted, see docs/claude-code.md"),
    flag("raise-cop-error", None, Nothing, RunsRuboCop, ""),
    flag("editor-mode", None, Nothing, RunsRuboCop, ""),
    flag("display-only-failed", None, Nothing, RunsRuboCop, ""),
    flag("list-enabled-cops-for", None, Value, RunsRuboCop, ""),
    flag("init", None, Nothing, RunsRuboCop, ""),
    flag("debug", Some('d'), Nothing, RunsRuboCop, ""),
    flag("memory", None, Nothing, RunsRuboCop, ""),
    flag("lsp", None, Nothing, RunsRuboCop, ""),
    flag("mcp", None, Nothing, RunsRuboCop, ""),
    either("server", None, RunsRuboCop, ""),
    flag("restart-server", None, Nothing, RunsRuboCop, ""),
    flag("start-server", None, Nothing, RunsRuboCop, ""),
    flag("stop-server", None, Nothing, RunsRuboCop, ""),
    flag("server-status", None, Nothing, RunsRuboCop, ""),
    flag("no-detach", None, Nothing, RunsRuboCop, ""),
    flag("autocorrect", Some('a'), Nothing, Yes, "Correct offenses, safe ones only"),
    flag("autocorrect-all", Some('A'), Nothing, Yes, "Correct offenses"),
    flag("auto-correct", None, Nothing, RunsRuboCop, ""),
    flag("safe-auto-correct", None, Nothing, RunsRuboCop, ""),
    flag("auto-correct-all", None, Nothing, RunsRuboCop, ""),
    flag("fix-layout", Some('x'), Nothing, Yes, "Correct offenses of the Layout department"),
    flag("disable-uncorrectable", None, Nothing, RunsRuboCop, "With --autocorrect, disable what is left"),
    flag("diff", None, Nothing, RunsRuboCop, "Print what autocorrection would change"),
    flag("auto-gen-config", None, Nothing, Yes, "Generate .rubocop_todo.yml"),
    flag("regenerate-todo", None, Nothing, Yes, "Generate it with its last options"),
    flag("report-unused-todo-entries", None, Nothing, Yes, "List the files in .rubocop_todo.yml that no longer need to be there, and fail if there are any"),
    flag("exclude-limit", None, Value, Yes, "COUNT  With --auto-gen-config, disable cops that would have more files to exclude (default: 15)"),
    flag("no-exclude-limit", None, Nothing, Yes, "With --auto-gen-config, always list the files"),
    either("offense-counts", None, Yes, "With --auto-gen-config, count offenses in the file (default)"),
    either("auto-gen-only-exclude", None, Yes, "With --auto-gen-config, prefer Exclude to Max"),
    either("auto-gen-timestamp", None, Yes, "With --auto-gen-config, put the time in the file (default)"),
    either("auto-gen-enforced-style", None, Yes, "With --auto-gen-config, set a style that fits the code (default)"),
    flag("no-fallback", None, Nothing, Yes, "Never start RuboCop: use what is known from earlier runs, and list the cops that were not run"),
    flag("profile", None, Nothing, Yes, "Print timings to stderr"),
    flag("verify", None, Nothing, Yes, "Compare with RuboCop alone: exits 0 if all is the same, 1 if not, 2 if it couldn't compare"),
    flag("verify-names", None, Nothing, Yes, "The same, and list the cops that found nothing to compare"),
    flag("verify-report", None, Value, Yes, "FILE  The same, and write a report for us, with nothing of your project in it"),
    flag("version", Some('v'), Nothing, Yes, "Print the version"),
    flag("verbose-version", Some('V'), Nothing, Yes, "Print the version and what it is analyzing"),
    flag("help", Some('h'), Nothing, Yes, "Print this help"),
];

/// Options that mean the same in every RuboCop in `versions.tsv`.
const LASTING: &[&str] = &[
    "only",
    "except",
    "lint",
    "config",
    "force-exclusion",
    "fail-level",
    "format",
    "out",
    "display-cop-names",
    "extra-details",
    "stderr",
    "color",
    "parallel",
    "cache",
    "cache-root",
    "profile",
];

/// Options that RuboCop lacks, or that don't make it do what we do.
const OURS: &[&str] = &[
    "claude-hook",
    "for-rubocop",
    "no-fallback",
    "profile",
    "verify",
    "verify-names",
    "verify-report",
];

const STDIN_NEEDS_A_PATH: &str = "-s/--stdin requires exactly one path, relative to the root of the \
    project. RuboCop will use this path to determine which cops are enabled (via eg. \
    Include/Exclude), and so that certain cops like Naming/FileName can be checked.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailLevel {
    Autocorrect,
    Severity(Severity),
}

/// `--format NAME [--out FILE]`
pub(crate) type Output = (String, Option<String>);

#[derive(Clone, Debug, Default)]
pub(crate) struct Options {
    pub(crate) paths: Vec<String>,
    pub(crate) load: LoadOptions,
    /// `only` and `except` are as written.
    pub(crate) selection: Selection,
    pub(crate) config: Option<String>,
    pub(crate) force_default_config: bool,
    pub(crate) ignore_disable_comments: bool,
    pub(crate) force_exclusion: bool,
    pub(crate) only_recognized: bool,
    /// The values of each `--changed`.
    pub(crate) changed: Vec<Option<String>>,
    pub(crate) fail_fast: bool,
    pub(crate) fail_level: Option<FailLevel>,
    /// The file that stdin stands for.
    pub(crate) stdin: Option<String>,
    pub(crate) formatters: Vec<Output>,
    /// `--out` before any `--format`.
    pub(crate) output_path: Option<String>,
    pub(crate) display_cop_names: Option<bool>,
    pub(crate) extra_details: bool,
    pub(crate) display_style_guide: bool,
    pub(crate) only_fail_level: bool,
    pub(crate) only_correctable: bool,
    pub(crate) only_safe_correctable: bool,
    pub(crate) max_per_cop: Option<usize>,
    pub(crate) display_suppressed: bool,
    pub(crate) display_time: bool,
    pub(crate) stderr: bool,
    pub(crate) color: Option<bool>,
    pub(crate) list_target_files: bool,
    pub(crate) show_cops: Option<Vec<String>>,
    pub(crate) docs: Option<Vec<String>>,
    pub(crate) show_docs_url: Option<Vec<String>>,
    pub(crate) explain: Option<Vec<String>>,
    pub(crate) parallel: bool,
    pub(crate) cache: Option<bool>,
    pub(crate) cache_root: Option<String>,
    pub(crate) no_fallback: bool,
    /// For `lib/rustycop/cop.rb`, a cop of RuboCop that asks us: as JSON, all that
    /// the cops find, with nothing that RuboCop adds or takes away itself.
    pub(crate) for_rubocop: bool,
    /// The input is an event of Claude Code, and so is the output.
    pub(crate) claude_hook: bool,
    pub(crate) profile: bool,
    pub(crate) verify: bool,
    pub(crate) verify_names: bool,
    pub(crate) verify_report: Option<String>,
    pub(crate) version: bool,
    pub(crate) verbose_version: bool,
    pub(crate) auto_gen_config: bool,
    pub(crate) regenerate_todo: bool,
    pub(crate) todo: TodoOptions,
    pub(crate) report_unused_todo: bool,
    pub(crate) help: bool,
    pub(crate) correcting: Option<Correcting>,
    /// The option that makes RuboCop run the whole command.
    pub(crate) needs_rubocop: Option<String>,
    /// Names of the options given.
    given: Vec<&'static str>,
}

/// Messages are as RuboCop words them.
#[derive(Debug, PartialEq)]
pub(crate) enum UsageError {
    /// From the option parser, which also points at `--help`.
    Syntax(String),
    /// Options that don't go together.
    Semantic(String),
}

fn syntax<T>(message: String) -> Result<T, UsageError> {
    Err(UsageError::Syntax(message))
}

fn semantic<T>(message: impl Into<String>) -> Result<T, UsageError> {
    Err(UsageError::Semantic(message.into()))
}

pub(crate) fn parse(args: &[String]) -> Result<Options, UsageError> {
    let mut options = Options::default();
    let mut args = args.iter().cloned().peekable();
    while let Some(arg) = args.next() {
        if arg == "--" {
            options.paths.extend(args);
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (long, None),
            };
            let (flag, on) = find_long(name)?;
            if flag.takes == Nothing && value.is_some() {
                return syntax(format!("needless argument: {arg}"));
            }
            let value = value_for(flag, value, &mut args, &format!("--{name}"))?;
            options.set(flag, on, value, &format!("--{name}"))?;
        } else if arg.len() > 1 && arg.starts_with('-') {
            let mut rest = &arg[1..];
            while let Some(short) = rest.chars().next() {
                rest = &rest[short.len_utf8()..];
                let spelled = format!("-{short}");
                let Some(flag) = FLAGS.iter().find(|flag| flag.short == Some(short)) else {
                    return syntax(format!("invalid option: {spelled}"));
                };
                let mut given = None;
                if flag.takes != Nothing && !rest.is_empty() {
                    given = Some(std::mem::take(&mut rest).to_string());
                }
                let value = value_for(flag, given, &mut args, &spelled)?;
                options.set(flag, true, value, &spelled)?;
            }
        } else {
            options.paths.push(arg);
        }
    }
    options.check()?;
    Ok(options)
}

fn find_long(written: &str) -> Result<(&'static Flag, bool), UsageError> {
    let name = written.to_lowercase();
    let spellings = || {
        FLAGS.iter().flat_map(|flag| {
            let negated = flag
                .negatable
                .then(|| (format!("no-{}", flag.name), flag, false));
            std::iter::once((flag.name.to_string(), flag, true)).chain(negated)
        })
    };
    if let Some((_, flag, on)) = spellings().find(|(spelling, ..)| *spelling == name) {
        return Ok((flag, on));
    }
    let matches: Vec<_> = spellings()
        .filter(|(spelling, ..)| spelling.starts_with(&name))
        .collect();
    if let [(_, flag, on)] = matches[..] {
        return Ok((flag, on));
    }
    let what = if matches.is_empty() {
        "invalid"
    } else {
        "ambiguous"
    };
    let names: Vec<String> = spellings().map(|(spelling, ..)| spelling).collect();
    let hint = similar_to(&name, &names).map(|name| format!("\nDid you mean?  {name}"));
    syntax(format!(
        "{what} option: --{written}{}",
        hint.unwrap_or_default()
    ))
}

fn value_for(
    flag: &Flag,
    given: Option<String>,
    args: &mut std::iter::Peekable<impl Iterator<Item = String>>,
    spelled: &str,
) -> Result<Option<String>, UsageError> {
    match flag.takes {
        _ if given.is_some() => Ok(given),
        Nothing => Ok(None),
        Value => match args.next() {
            Some(value) => Ok(Some(value)),
            None => syntax(format!("missing argument: {spelled}")),
        },
        Maybe => Ok(args.next_if(|next| !(next.len() > 1 && next.starts_with('-')))),
    }
}

/// Ruby's `split(',')`, which drops empty names at the end.
fn names(list: &str) -> Vec<String> {
    let mut names: Vec<String> = list.split(',').map(str::to_string).collect();
    while names.last().is_some_and(String::is_empty) {
        names.pop();
    }
    names
}

impl Options {
    fn set(
        &mut self,
        flag: &'static Flag,
        on: bool,
        value: Option<String>,
        spelled: &str,
    ) -> Result<(), UsageError> {
        self.given.push(flag.name);
        match flag.support {
            Yes => {}
            RunsRuboCop => {
                self.needs_rubocop.get_or_insert_with(|| spelled.into());
                return Ok(());
            }
        }
        let text = || value.clone().unwrap_or_default();
        match flag.name {
            "only" | "except" => {
                let Some(list) = &value else {
                    let name = flag.name;
                    return semantic(format!("--{name} argument should be [COP1,COP2,...]."));
                };
                let mut cops = names(list);
                if list.is_empty() {
                    cops.push(String::new());
                }
                if flag.name == "except" {
                    self.selection.except = cops;
                } else {
                    if !cops.iter().any(|cop| cop == "Lint/Syntax") {
                        cops.insert(0, "Lint/Syntax".into());
                    }
                    self.selection.only = Some(cops);
                }
            }
            "lint" => {
                let only = self.selection.only.get_or_insert_default();
                only.push("Lint".into());
            }
            "fix-layout" => {
                let only = self.selection.only.get_or_insert_default();
                only.push("Layout".into());
                self.correcting.get_or_insert(Correcting::All);
            }
            "autocorrect" => self.correcting = Some(Correcting::Safe),
            "autocorrect-all" => {
                self.correcting.get_or_insert(Correcting::All);
            }
            "safe" => self.selection.safe = true,
            "only-guide-cops" => self.selection.only_guide_cops = true,
            "enable-pending-cops" => self.selection.enable_pending = true,
            "disable-pending-cops" => self.selection.disable_pending = true,
            "enable-all-cops" => self.load.enable_all_cops = true,
            "disable-all-cops" => self.load.disable_all_cops = true,
            "preview" => {
                self.selection.preview = Some(on);
                self.load.preview = Some(on);
            }
            "ignore-disable-comments" => self.ignore_disable_comments = true,
            "changed" => self.changed.push(value),
            "config" => self.config = value,
            "force-default-config" => self.force_default_config = true,
            "ignore-parent-exclusion" => self.load.ignore_parent_exclusion = true,
            "ignore-unrecognized-cops" => self.load.ignore_unrecognized_cops = true,
            "force-exclusion" => self.force_exclusion = true,
            "only-recognized-file-types" => self.only_recognized = true,
            "stdin" => self.stdin = value,
            "fail-fast" => self.fail_fast = true,
            "fail-level" => match fail_level(&text()) {
                Some(level) => self.fail_level = Some(level),
                None => return syntax(format!("invalid argument: {spelled} {}", text())),
            },
            "format" => self.formatters.push((text(), None)),
            "out" => match self.formatters.last_mut() {
                Some((_, path)) => *path = value,
                None => self.output_path = value,
            },
            "display-cop-names" => self.display_cop_names = Some(on),
            "extra-details" => self.extra_details = true,
            "display-style-guide" => self.display_style_guide = true,
            "display-only-fail-level-offenses" => self.only_fail_level = true,
            "display-only-correctable" => self.only_correctable = true,
            "display-only-safe-correctable" => self.only_safe_correctable = true,
            "max-offenses-per-cop" => {
                let count = text();
                if count.starts_with('0') || !is_number(&count) {
                    return syntax(format!(
                        "invalid argument: {spelled} --{} must be a positive integer",
                        flag.name
                    ));
                }
                self.max_per_cop = Some(count.parse().unwrap_or(usize::MAX));
            }
            "display-suppressed" => self.display_suppressed = true,
            "display-time" => self.display_time = true,
            "stderr" => self.stderr = true,
            "color" => self.color = Some(on),
            "list-target-files" => self.list_target_files = true,
            "show-cops" => self.show_cops = Some(names(&text())),
            "docs" => self.docs = Some(names(&text())),
            "show-docs-url" => self.show_docs_url = Some(names(&text())),
            "explain" => self.explain = Some(names(&text())),
            "parallel" => self.parallel = on,
            "cache" => {
                if !matches!(text().as_str(), "true" | "false") {
                    return semantic("-C/--cache argument must be true or false");
                }
                self.cache = Some(text() == "true");
            }
            "cache-root" => self.cache_root = value,
            "no-fallback" => self.no_fallback = true,
            "for-rubocop" => {
                self.for_rubocop = true;
                self.no_fallback = true;
                self.ignore_disable_comments = true;
                self.cache = Some(false);
                // Those asked for run anyway, and nobody reads that others are pending.
                self.selection.disable_pending = true;
                self.formatters.push(("json".into(), None));
            }
            "claude-hook" => self.claude_hook = true,
            "profile" => self.profile = true,
            "verify" => self.verify = true,
            "verify-names" => (self.verify, self.verify_names) = (true, true),
            "verify-report" => (self.verify, self.verify_report) = (true, value),
            "version" => self.version = true,
            "verbose-version" => self.verbose_version = true,
            "auto-gen-config" => self.auto_gen_config = true,
            "regenerate-todo" => self.regenerate_todo = true,
            "report-unused-todo-entries" => self.report_unused_todo = true,
            "exclude-limit" => {
                let count = text();
                if !is_number(&count) {
                    return syntax(format!("missing argument: {spelled} {count}"));
                }
                self.todo.exclude_limit = Some(count);
            }
            "no-exclude-limit" => self.todo.no_exclude_limit = true,
            "offense-counts" => self.todo.offense_counts = Some(on),
            "auto-gen-only-exclude" => self.todo.only_exclude = Some(on),
            "auto-gen-timestamp" => self.todo.timestamp = Some(on),
            "auto-gen-enforced-style" => self.todo.enforced_style = Some(on),
            "help" => self.help = true,
            other => unreachable!("--{other} is listed as supported"),
        }
        Ok(())
    }

    fn check(&self) -> Result<(), UsageError> {
        if self.help {
            return Ok(());
        }
        if let Some(flag) = &self.needs_rubocop {
            if self.no_fallback {
                return semantic(format!(
                    "`{flag}` needs RuboCop: leave out --no-fallback to run it."
                ));
            }
            // RuboCop checks the rest itself.
            return Ok(());
        }
        let is_given = |name| self.given.contains(&name);
        if is_given("autocorrect") && is_given("autocorrect-all") {
            return semantic(
                "Error: Both safe and unsafe autocorrect options are specified, use only one.",
            );
        }
        if self.correcting.is_some() && (self.only_correctable || self.only_safe_correctable) {
            return semantic(
                "--autocorrect cannot be used with --display-only-[safe-]correctable.",
            );
        }
        let named = |names: &[String], short: &str| {
            names
                .iter()
                .any(|name| name == short || name.strip_prefix("Lint/") == Some(short))
        };
        let only = self.selection.only.as_deref().unwrap_or_default();
        if named(only, "RedundantCopDisableDirective") {
            return semantic("Lint/RedundantCopDisableDirective cannot be used with --only.");
        }
        if named(&self.selection.except, "Syntax") {
            return semantic("Syntax checking cannot be turned off.");
        }
        // `--regenerate-todo` brings it along.
        if !self.auto_gen_config && !self.regenerate_todo {
            let todo = &self.todo;
            let given = [
                (todo.exclude_limit.is_some(), "exclude-limit"),
                (todo.offense_counts.is_some(), "offense-counts"),
                (todo.timestamp.is_some(), "auto-gen-timestamp"),
                (todo.only_exclude.is_some(), "auto-gen-only-exclude"),
            ];
            if let Some((_, flag)) = given.iter().find(|(given, _)| *given) {
                return semantic(format!(
                    "--{flag} can only be used together with --auto-gen-config."
                ));
            }
        }
        if !self.changed.is_empty() && self.stdin.is_some() {
            return semantic("--changed cannot be used with --stdin.");
        }
        if self.load.enable_all_cops && self.load.disable_all_cops {
            return semantic("--enable-all-cops cannot be used together with --disable-all-cops.");
        }
        let exiting = [
            (self.version, ":version"),
            (self.verbose_version, ":verbose_version"),
            (self.show_cops.is_some(), ":show_cops"),
            (self.docs.is_some(), ":docs"),
            (self.show_docs_url.is_some(), ":show_docs_url"),
            (self.explain.is_some(), ":explain"),
        ];
        let exiting = exiting.iter().filter(|(given, _)| *given);
        let exiting: Vec<&str> = exiting.map(|(_, name)| *name).collect();
        if exiting.len() > 1 {
            return semantic(format!(
                "Incompatible cli options: [{}]",
                exiting.join(", ")
            ));
        }
        if self.stdin.is_some() && !self.paths.is_empty() {
            return semantic(STDIN_NEEDS_A_PATH);
        }
        Ok(())
    }

    /// For a run of its own within this one, with the same config and cache.
    pub(crate) fn for_other_files(&self, paths: Vec<String>, selection: Selection) -> Self {
        Self {
            paths,
            selection,
            load: self.load.clone(),
            config: self.config.clone(),
            force_default_config: self.force_default_config,
            ignore_disable_comments: self.ignore_disable_comments,
            cache: self.cache,
            cache_root: self.cache_root.clone(),
            ..Self::default()
        }
    }

    /// The options that change what RuboCop finds, in the fallback's format:
    /// kind, RuboCop's key, values.
    pub(crate) fn for_rubocop(&self) -> Vec<Vec<String>> {
        let flags = [
            ("safe", self.selection.safe),
            ("only_guide_cops", self.selection.only_guide_cops),
            ("enable_pending_cops", self.selection.enable_pending),
            ("disable_pending_cops", self.selection.disable_pending),
            ("enable_all_cops", self.load.enable_all_cops),
            ("disable_all_cops", self.load.disable_all_cops),
            ("ignore_parent_exclusion", self.load.ignore_parent_exclusion),
            (
                "ignore_unrecognized_cops",
                self.load.ignore_unrecognized_cops,
            ),
            ("force_default_config", self.force_default_config),
            ("ignore_disable_comments", self.ignore_disable_comments),
            ("force_exclusion", self.force_exclusion),
            ("only_recognized_file_types", self.only_recognized),
            ("fail_fast", self.fail_fast),
        ];
        let flags = flags.into_iter().filter(|(_, on)| *on);
        let preview = self.selection.preview.map(|on| ("preview", on));
        let line = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect();
        let mut out: Vec<Vec<String>> = flags
            .chain(preview)
            .map(|(name, on)| line(&["flag", name, if on { "true" } else { "false" }]))
            .collect();
        out.extend(
            self.config
                .iter()
                .map(|file| line(&["text", "config", file])),
        );
        let Selection { only, except, .. } = &self.selection;
        let lists = [("only", only.as_ref()), ("except", Some(except))];
        for (name, cops) in lists {
            let Some(cops) = cops.filter(|cops| !cops.is_empty()) else {
                continue;
            };
            let mut fields: Vec<String> = line(&["list", name]);
            fields.extend(cops.iter().cloned());
            out.push(fields);
        }
        out
    }

    /// Whether `--parallel` is on, and not with an option for which RuboCop ignores it.
    pub(crate) fn may_be_parallel(&self) -> bool {
        self.parallel && !self.auto_gen_config && !self.fail_fast && self.cache != Some(false)
    }

    /// The options that were given, by RuboCop's keys for them.
    pub(crate) fn rubocops_keys(&self) -> Vec<String> {
        let given = self.given.iter().filter(|name| !OURS.contains(name));
        given.map(|name| name.replace('-', "_")).collect()
    }

    /// Everything as JSON. The run stays as parallel as it was, so `given` lacks these.
    pub(crate) fn report_to_verify(&mut self, lists_suppressed: bool) {
        self.formatters = vec![("json".into(), None)];
        self.display_suppressed |= lists_suppressed;
        (self.stderr, self.profile) = (false, false);
    }

    /// As with `--cache false`.
    pub(crate) fn turn_cache_off(&mut self) {
        self.cache = Some(false);
        self.given.push("cache");
    }

    /// The options given, without their values.
    pub(crate) fn names(&self) -> &[&'static str] {
        &self.given
    }

    /// An option given that RuboCop has changed at some time, or lacked.
    pub(crate) fn that_may_differ(&self) -> Option<&'static str> {
        let mut given = self.given.iter().copied();
        given.find(|name| !LASTING.contains(name))
    }

    /// The last `--format` as written. RuboCop compares it with exact names.
    pub(crate) fn last_format(&self) -> Option<&str> {
        self.formatters.last().map(|(name, _)| name.as_str())
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn fail_level(written: &str) -> Option<FailLevel> {
    let written = written.to_lowercase();
    if written.is_empty() {
        return None;
    }
    if "autocorrect".starts_with(&written) {
        return Some(FailLevel::Autocorrect);
    }
    let name = SEVERITIES.iter().find(|name| name.starts_with(&written))?;
    Severity::from_name(name).map(FailLevel::Severity)
}

pub(crate) fn help() -> String {
    let mut out = String::from(
        "A fast linter for Ruby, compatible with RuboCop.\n\n\
         Usage: rustycop [options] [file or directory ...]\n",
    );
    let sections = [
        ("Options", Yes),
        ("Run by RuboCop, which must be installed", RunsRuboCop),
    ];
    for (title, support) in sections {
        out.push_str(&format!("\n{title}:\n"));
        let listed = |flag: &&Flag| flag.support == support && !flag.help.is_empty();
        for flag in FLAGS.iter().filter(listed) {
            let short = flag
                .short
                .map_or("    ".into(), |short| format!("-{short}, "));
            let no = if flag.negatable { "[no-]" } else { "" };
            let (value, text) = match flag.takes {
                Nothing => ("", flag.help),
                _ => flag.help.split_once("  ").unwrap_or(("", flag.help)),
            };
            let value = match flag.takes {
                Nothing => String::new(),
                Value => format!(" {value}"),
                Maybe => format!(" [{value}]"),
            };
            let left = format!("{short}--{no}{}{value}", flag.name);
            out.push_str(&format!("  {left:<42} {text}\n"));
        }
    }
    out.push_str(
        "\nOptions are also read from a `.rubocop` file and $RUBOCOP_OPTS.\n\n\
         Exit status:\n  \
         0  no offenses at the fail level or above\n  \
         1  offenses, or a cop failed\n  \
         2  the run could not be completed: bad options, config or files\n",
    );
    out
}

/// Ruby's `Shellwords.split`.
pub(crate) fn shell_split(text: &str) -> Result<Vec<String>, UsageError> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => words.extend(word.take()),
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next() {
                        Some(end) if end == c => break,
                        Some('\\') if c == '"' => match chars.next() {
                            Some(c @ ('$' | '`' | '"' | '\\' | '\n')) => word.push(c),
                            Some(other) => word.extend(['\\', other]),
                            None => break,
                        },
                        Some(other) => word.push(other),
                        None => {
                            return semantic(format!(
                                "Unmatched quote in options: {}",
                                text.trim()
                            ));
                        }
                    }
                }
            }
            '\\' => word.get_or_insert_default().extend(chars.next()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &str) -> Result<Options, UsageError> {
        parse(&shell_split(args).unwrap())
    }

    fn message(args: &str) -> String {
        match parsed(args).expect_err(args) {
            UsageError::Syntax(message) | UsageError::Semantic(message) => message,
        }
    }

    /// Each answer was checked against RuboCop's own `Options#parse`.
    #[test]
    fn reads_options_as_option_parser_does() {
        let only = |args| parsed(args).unwrap().selection.only.unwrap().join(" ");
        assert_eq!(only("--only A,B -l"), "Lint/Syntax A B Lint");
        assert_eq!(only("-l --only A"), "Lint/Syntax A");
        assert_eq!(only("--only=Foo,"), "Lint/Syntax Foo");
        assert_eq!(only("--only="), "Lint/Syntax ");
        assert_eq!(
            parsed("--except A --except B").unwrap().selection.except,
            ["B"]
        );

        for args in ["-fjson", "--form=json", "-f json", "--FORMAT json"] {
            assert_eq!(parsed(args).unwrap().last_format(), Some("json"), "{args}");
        }
        assert_eq!(parsed("-f=json").unwrap().last_format(), Some("=json"));
        let options = parsed("-f json -o x -f simple").unwrap();
        let outputs = [("json".into(), Some("x".into())), ("simple".into(), None)];
        assert_eq!(options.formatters, outputs);
        assert_eq!(
            parsed("-o x -f json").unwrap().output_path.as_deref(),
            Some("x")
        );

        assert_eq!(parsed("a -- -b").unwrap().paths, ["a", "-b"]);
        assert_eq!(parsed("--no-c").unwrap().color, Some(false));
        assert_eq!(parsed("-sx.rb").unwrap().stdin.as_deref(), Some("x.rb"));
        assert_eq!(parsed("--show-cops -l").unwrap().show_cops, Some(vec![]));
        assert_eq!(parsed("--show-cops a b").unwrap().paths, ["b"]);
        assert!(parsed("-FL").unwrap().list_target_files);
        for (written, level) in [
            ("W", FailLevel::Severity(Severity::Warning)),
            ("warn", FailLevel::Severity(Severity::Warning)),
            ("A", FailLevel::Autocorrect),
            ("refac", FailLevel::Severity(Severity::Refactor)),
        ] {
            let args = format!("--fail-level {written}");
            assert_eq!(parsed(&args).unwrap().fail_level, Some(level));
        }
    }

    #[test]
    fn words_usage_errors_as_rubocop_does() {
        for (args, expected) in [
            (
                "--formt json",
                "invalid option: --formt\nDid you mean?  format",
            ),
            ("--nope", "invalid option: --nope"),
            (
                "--display",
                "ambiguous option: --display\nDid you mean?  display-time",
            ),
            ("-lZ", "invalid option: -Z"),
            ("--safe=1", "needless argument: --safe=1"),
            ("--format", "missing argument: --format"),
            ("-s", "missing argument: -s"),
            ("--fail-level foo", "invalid argument: --fail-level foo"),
            ("--only -l", "--only argument should be [COP1,COP2,...]."),
            ("-s a b", STDIN_NEEDS_A_PATH),
            ("-C maybe", "-C/--cache argument must be true or false"),
            (
                "-v -V",
                "Incompatible cli options: [:version, :verbose_version]",
            ),
            ("--except Syntax", "Syntax checking cannot be turned off."),
        ] {
            assert_eq!(message(args), expected, "{args}");
        }
    }

    #[test]
    fn options_we_lack_are_sent_to_rubocop() {
        for flag in ["--diff", "--lsp", "--list-enabled-cops-for=a.rb"] {
            let name = flag.split('=').next();
            assert_eq!(parsed(flag).unwrap().needs_rubocop.as_deref(), name);
        }
        assert!(message("--diff --no-fallback").contains("--no-fallback"));
        // `set` panics on a supported flag it forgot.
        for flag in FLAGS.iter().filter(|flag| flag.support == Yes) {
            let value = if flag.name == "cache" { "true" } else { "W" };
            let suffix = if flag.takes == Nothing {
                String::new()
            } else {
                format!("={value}")
            };
            let _ = parsed(&format!("--{}{suffix}", flag.name));
            assert!(!flag.help.is_empty(), "--{} has no help", flag.name);
        }
    }

    #[test]
    fn splits_words_as_a_shell() {
        let words = shell_split("--only 'A B'  -c \"x\\\"y\" a\\ b ''\n").unwrap();
        assert_eq!(words, ["--only", "A B", "-c", "x\"y", "a b", ""]);
        assert!(shell_split("'a").is_err());
    }
}
