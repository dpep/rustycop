# Porting a cop

RuboCop 1.93.0 is the reference. A port is right when its offenses are RuboCop's: same positions, message,
severity, correctable flag and correction. What it notes for todo files has to be the same too.

## Where things are

Take `Style/NilLambda`, with RuboCop checked out at `v1.93.0`:

| | |
|---|---|
| The Ruby | `lib/rubocop/cop/style/nil_lambda.rb`; its helpers in `lib/rubocop/cop/mixin/` |
| Its options | `config/default.yml` |
| Its specs | `spec/rubocop/cop/style/nil_lambda_spec.rb` |
| What RuboCop answers to them | `tests/fixtures/rubocop/Style/NilLambda.json`, described in [the fixtures README](../tests/fixtures/README.md) |
| Size, fix and mixins of every cop | [cop-inventory.tsv](internal/research/cop-inventory.tsv) |
| What to port next, and which cops share helpers (`lane`) | [port-order.tsv](internal/research/port-order.tsv), which has ported cops too |
| Your port | `src/cops/style/nil_lambda.rs`; shared helpers in `src/cops/support/` |

## The loop

1. Read the Ruby, its mixins, and the fixture file. Look for an existing helper in `src/cops/support/` first.
2. Write the cop with its fix, in a file that exports `pub(crate) fn def() -> CopDef`. Then run
   `script/cops.py`, which writes the `mod.rs` files. After a merge, run it again.
3. Run its fixtures until they pass:

   ```sh
   cargo test --test conformance -- --cop Style/NilLambda
   ```

   A failure prints the source, the config, and each offense that only one side has. `--failures 20` prints more
   than three. The command fails while the cop is not registered.
4. Compare on real code. RuboCop runs once per directory; later runs use its cached report:

   ```sh
   cargo build --release
   RUBOCOP="bundle exec rubocop" script/corpus.py path/to/project --only Style/NilLambda
   ```

   Build first: the script runs the release binary as it is. Exit status 3 means RuboCop has no offense for the cop
   there: that run proves nothing, so try another project. Real code rarely uses a style that isn't the default.
   `--config options.yml` compares one that isn't.
5. Compare on code that nobody writes. This changes and combines the cop's recorded examples, under the options that
   they were recorded with, compares offenses and the files that `-A` writes, and takes about a minute:

   ```sh
   bundle exec script/fuzz.rb Style/NilLambda
   ```

   It needs a bundle (`BUNDLE_GEMFILE`) with RuboCop 1.93.0, and the release binary. Exit status 1 is a difference, 2
   means that nothing could be compared, and 3 that RuboCop found no offense, which proves nothing. Look at the table
   too: few offenses, or options without any, are a weak proof.

   Each difference is printed as a small example in the format of `tests/fixtures/ours`. `--keep` adds them there, with
   RuboCop's answers: then make the conformance run pass. Three are shown for a cop, so run it again after a fix.
   When the default seed is clean, try `--seed 2`.
6. Record how often it is called, and run the gate:

   ```sh
   UPDATE=1 cargo test --test callbacks
   ./script/check.sh
   ```

   `tests/fallback/recorded.json` is RuboCop's side of runs in which it had the cops we lacked. If
   `recorded_projects_get_rubocops_report` then reports an offense of your cop twice, record it again with
   `script/fallback/compare.py --record`. Set `TMPDIR` to a small directory for it: RuboCop looks for a gemspec in all
   directories above a project.

   A note about examples that other RuboCops were not asked about is for the end of your branch: it names the command.

   For a cop with options, `script/fallback/compare.py --name generate` checks todo files against RuboCop's.

## A cop of a gem

rubocop-performance, rubocop-rails and rubocop-rspec so far. All of the above holds, with these in place of their names:

| | |
|---|---|
| The Ruby | the gem's repository at the tag of the version that `src/versions.rs` names |
| Your port | `src/cops/performance/`, `src/cops/rails/` or `src/cops/rspec/`, and `support::rspec` for the `Language` of the last |
| Fixtures | `tests/fixtures/rubocop-rspec` and `ours-rubocop-rspec` |
| Real code | `script/corpus.py DIR --gem rubocop-rspec --only RSpec/Focus`, with the gem in the bundle |
| Generated code | `script/fuzz_gem.rb rubocop-rspec RSpec/Focus`, in the bundle of `script/fuzz/Gemfile` |
| Other versions | `script/versions.py --gem rubocop-rspec --examples` |

- `src/gems/GEM.tsv` has what each cop says of itself: the versions of Ruby and the gems that it is for, and the cops
  that it doesn't correct with. A test compares the versions with yours.
- In rubocop-rspec, methods have the names that the project's config gives them, so ask `Language` for the names in
  `interests`.
- Paste a NodePattern where the cop is called rarely or for few nodes, and write Rust where it is asked about every line
  of a spec, as in `RSpec/Focus`.
- Most cops of rubocop-rspec have an `on_block` and no `on_numblock`, which is `plain_blocks_of`. `example_group?` would
  take a block with `_1`, but is never asked about one.

### Another gem

Before its first cop:

1. Name the gem in `GEMS` of `src/versions.rs`, in `script/fuzz/Gemfile` and its lockfile, and in `NOTICE.md`.
2. In `script/record/cop_gem.rb`, say what its specs give to every example. Most gems give nothing.
3. Begin `src/versions/GEM.tsv` with a line `reference`, the gem's version, `+` and RuboCop's, and a column with `-`,
   since the crate doesn't compile without the file. `script/versions.py --gem GEM` writes the rest at the end.
4. Record its specs with `script/record_gem.sh GEM <checkout>`, which writes `src/gems/GEM.tsv` too. Conformance wants
   at least one example of ours as well, recorded by the same command with `--ours`.
5. Name it in `CONFIG` and `project` of `tests/growth.rs`, which fails if a cop of ours doesn't run, and add a shape for
   code that its cops look at.
6. Add a project to `tests/fallback/projects.yml`, with this version and an older one. `script/fallback/compare.py --name PROJECT` runs it
   and needs both installed where the bundle's gems are.

## A cop to copy

`Style/NestedTernaryOperator`, shortened. Built-in cops write `crate::` for `rustycop::`, and name their constructor
`pub(crate) fn def`.

```rust
use rustycop::plugin::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use rustycop::plugin::support::range_help::{Space, with_surrounding_space};
use rustycop::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const MESSAGE: &str =
    "Ternary operators must not be nested. Prefer `if` or `else` constructs instead.";

// Runs once per config. Read options here, and compile regexps, never in `on_node`.
pub fn def() -> CopDef {
    CopDef::new("Style/NestedTernaryOperator", |_config| Ok(NestedTernaryOperator))
}

// Options only. Threads share it, so what a cop learns about a file goes in `cx.state()`.
struct NestedTernaryOperator;

impl Cop for NestedTernaryOperator {
    // The Ruby's `on_if`. `on_send` with `RESTRICT_ON_SEND` is `sends(&["a"])`, and with
    // `alias on_csend on_send` it is `calls(&["a"])`.
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        // The cheapest test that rules out the most nodes comes first.
        if !node.is_ternary() {
            return;
        }
        for nested in node.descendants().filter(|nested| nested.is_ternary()) {
            // The closure is the block of `add_offense`, early returns included.
            cx.offense_with_fix(nested, MESSAGE, |fixer, cx| {
                if is_part_of_ignored_node(cx, node) {
                    return;
                }
                let space = Space { whitespace: true, ..Space::default() };
                for (part, text) in [(Part::Question, "\n"), (Part::Colon, "\nelse\n")] {
                    if let Some(at) = node.loc(part) {
                        fixer.replace(with_surrounding_space(cx, at, space), text);
                    }
                }
                fixer.wrap(node, "if ", "\nend");
                ignore_node(cx, node);
            });
        }
    }
}
```

For an `EnforcedStyle`, see `Style/StringLiterals` and [todo files](#todo-files); for tokens instead of nodes,
`Layout/SpaceInsideParens`: a cop that reads tokens says `tokens()` in `interests`. For another cop's options,
`Layout/IndentationWidth`. For a cop outside this crate, `tests/plugin/`.

## Options

Read them in `def`, as the Ruby does:

| RuboCop | Here |
|---|---|
| `cop_config['AllowX']` as a condition | `config.is_on("AllowX")`: all but `nil` and `false` |
| `count > cop_config['Max']` | `config.limit("Max")?`, and `limit_or("Max", 120)?` for `cop_config['Max'] \|\| 120` |
| `count < cop_config['Min']` | `config.minimum("Min")?` |
| a number that isn't compared with a count | `config.number("Max")?` |
| `config.for_cop('A/B')['C']` | the same methods of `config.for_cop("A/B")` |
| `config.cop_enabled?('A/B')` | `config.is_enabled("A/B")` |
| `EnforcedStyle`, `AllowedMethods`, `AllowedPatterns` | `support::configurable_enforced_style`, `allowed_methods`, `allowed_pattern` |

The Ruby raises where it compares `nil` or a word with a number, and then the cop reports nothing. `limit`, `minimum`
and `number` are errors then.

What more than two cops needed is in `support` as well: `ast_with_comments::comments_of` and `range_with_comments`,
`heredoc::ends_of`, `range_help`, `ignored_node` and `directive_comment`.

## Todo files

`--auto-gen-config` writes `Max: 120` or `EnforcedStyle: compact` where that setting would allow all that a cop found.
The cop says so as it goes, in RuboCop as here:

| RuboCop | Here |
|---|---|
| `exclude_limit 'Max'`, then `self.max = n` | `cx.exclude_limit("Max", n)` |
| `include ConfigurableEnforcedStyle`, `style` | `EnforcedStyle::new(config, &styles)?`, `.chosen()` |
| another `style_parameter_name` | `EnforcedStyle::of(config, "EnforcedStyleAlignWith", &styles)?` |
| `correct_style_detected`, `opposite_style_detected`, `unexpected_style_detected(s)` | methods of `EnforcedStyle` with these names |
| `ambiguous_style_detected(a, b)`, `style_detected([a, b])` | `style.ambiguous_style_detected(&[a, b], cx)` |
| `no_acceptable_style!`, `conflicting_styles_detected`, `unrecognized_style_detected`, `self.config_to_allow_offenses = { 'Enabled' => false }` | `cx.no_acceptable_style()` |
| `array_style_detected(:percent, n)` | `cx.array_style_detected(true, n)` |

```rust
use rustycop::plugin::support::configurable_enforced_style::EnforcedStyle;
use rustycop::plugin::{Cx, Node};

fn check<'a>(style: &EnforcedStyle<bool>, node: Node<'a>, is_right: bool, cx: &mut Cx<'a>) {
    if is_right {
        // Of code without offenses too: a todo file can only set a style that all code has.
        style.correct_style_detected(cx);
    } else {
        cx.offense_with_fix(node, "Wrong style.", |fixer, cx| {
            style.opposite_style_detected(cx);
            fixer.remove(node);
        });
    }
}
```

Make each call where the Ruby does. Most are in the block of `add_offense`, which doesn't run where a directive
disables the cop. Some Ruby passes a String, as in `unexpected_style_detected 'require_parentheses'`. RuboCop then
notes `nil`, and so does `cx.style_detected("EnforcedStyle", &[""])`.

Fixtures have RuboCop's notes, so the conformance run fails for a cop that forgets them.

## Helpers

A mixin is ported once, in the file of `src/cops/support/` that has its name. Those that don't:

| RuboCop | Here |
|---|---|
| `AlignmentCorrector` | `alignment` |
| `StringLiteralCorrector`, `StringHelp` | `string_literals_help` |
| `ParenthesesCorrector` | `parentheses` |
| `Util` | `util`; what asks only about a node is a method of `Node` |
| `RangeHelp#range_between` | `Span::new` |
| `defined_module`, `parent_module_name`, `Class.new` blocks | `module_names` |
| `ConfigurableEnforcedStyle` with `EnforcedShorthandSyntax` | `hash_shorthand_syntax` |
| `smart_path` | `config.smart_path` |
| `node.right_sibling`, `left_sibling` | `node.node_after()`, `node_before()`: names and `nil` take a place in Ruby |
| `processed_source.lines`, `line.chomp` of other code | `cx.source().code_lines()`, `source_lines::lines_of` |
| `processed_source.comment_at_line`, `cop_enabled_at_line?` | `cx.comment_on_line`, `!cx.is_disabled_at` |
| `parse(source)`, `corrector.rewrite` | `cx.parse`, `cx.edited` |

## Code that only RuboCop can judge

A cop that can't tell what RuboCop would say of a file calls `cx.hand_over("why")` and returns. What it reported there
is dropped, and RuboCop inspects the file. Guessing would be a wrong answer, and returning without a word a missing one.

- Use it where an answer depends on what we don't have: the gems that RuboCop loaded, who runs it, or a parser for an
  old Ruby. Code that is only hard to port is for the port.
- Keep it rare. One such file starts Ruby, and RuboCop runs all its cops on the file. `Style/RescueModifier` asks only
  for `a, b = c rescue d` with a target below Ruby 2.7.
- Hand over only where there may be an offense, so after the tests that rule out most nodes.
- The project's RuboCop must have the cop. One that exists only in Rust has nobody to hand over to, and the
  file would go unchecked by it.
- The reason is read by people who run the cop: `--profile` prints `Style/RescueModifier left them to RuboCop: ` before
  it.
- With `--no-fallback` nobody checks the file for that cop. A note on stderr names the cop, the file and the reason;
  the exit status and the JSON don't show it.

## Cost

`cargo run --release --example bench -- --built-in < PATHS` measures each cop alone, and `--only Style/NilLambda` just
yours. What a cop may cost is in
[DESIGN.md](internal/DESIGN.md#d9-performance-budget). With `BENCH_RUNS=1000`, a profiler has time to
look. A YAML file after the options stands for `.rubocop.yml`, and can name the plugins that directives mention.

- A callback costs about 35 instructions before your code runs, and calls are a third of all nodes. So name the
  methods. `every_call` is for cops whose Ruby has no `RESTRICT_ON_SEND`, and even then look at what its first lines
  rule out: `setters()` is for those that go on with `setter_method?`, and `kinds(&[Kind::Csend])` for those that
  only want `a&.b`. Where a regexp looks at how the name starts, take `calls_starting_with`.
- If nothing happens for a node on one line, as in most cops about line breaks, say `multiline()` instead of returning
  early: 95% of calls are then never handed to you. Mind `correct_style_detected`, which such a node may still have to
  note: `Layout/DotPosition` does that once, in `on_end`.
- Start from the rare node. A cop about heredocs as arguments asks for strings and looks up, not for calls and down.
- Parse again only once everything else says there is an offense, and then once for a file: `verified_by_reparse` takes
  all nodes. `Layout/RedundantLineBreak` collects them and asks in `on_end`.
- Do the expensive part only for what can still be an offense. `Lint/DuplicateMethods` works out a method's class only
  if its name occurs twice, and `Layout/LineLength` looks at the tree only if a line is too long.
- Don't compare all nodes, or offenses, with all others: a generated file can have thousands. Collect them in a map, or
  ask `support::duplication` which have the same code. Add a shape to `tests/growth.rs` if none has many of yours.
- Ask for the line of an offset late: it is a search. Whether two nodes share a line, or one starts a line, can be
  seen from the text between.

## Done means

- The conformance run says `passed` for the cop.
- The corpus run has nothing missing and nothing extra, on at least one project where the cop fires. If it fires on
  none, say so when you report.
- `script/fuzz.rb` exits with 0 for the cop, and with `--directives` too: that disables the cop on some lines. A cop of
  RuboCop's that gives up or raises while it corrects still reports the offense there. A difference that isn't the
  cop's, such as in directives or for a file that starts with a byte order mark, goes in your report. Without a cop's
  name it runs all native ones, on fewer files each.
- Any accepted difference has a line in `tests/fixtures/known-differences.tsv`, with a reason that says why it can't
  or shouldn't match. "Hard to port" is not one. An entry that stops being true fails the run.
- No fixture was edited, and the cop uses only the plugin API.

`unexercised` means that no fixture expects an offense, which fails until you test the cop another way and list it
with `*` for the case. That concerns six cops: `Lint/ScriptPermission`, and five that need RuboCop's project index.
Examples that a fixture can't hold are in `tests/fixtures/rubocop/omitted.tsv`.

## Traps

**Config**

- The fixture's config is everything the cop saw. Another cop's options, such as `Layout/LineLength`'s, are usually
  missing there, and were `nil` for RuboCop rather than their defaults.
- Some option values are symbols, and some keys too: `:any?`.

**Offenses**

- A second offense on the same range is dropped, whatever its message. Order of reporting therefore matters.
- Report the exact range that the Ruby passes to `add_offense`. Columns count characters, not bytes.
- `add_global_offense` has no range: it prints as 1:1 with length 0.

**Fixes**

- The correctable flag follows from the edits. Keep the Ruby's early returns *inside* the fix, so that an offense
  whose fix does nothing is not correctable.
- The fix runs when the offense is reported. Cops that ignore a node once it is fixed (`ignore_node`) then report
  less, in a plain lint run as well.
- The fix doesn't run on a disabled line, like the Ruby's block. So where the block returns from the whole method or
  raises, which drops the offense, RuboCop still reports it there, and a directive for it is needed:
  `directive_comment::is_disabled_in` tells. What the block changes, such as by `ignore_node`, stays unchanged there.
- Edits are compared as RuboCop prints them: in source order, whatever order the Ruby makes them in. `wrap` is two
  insertions, and an insertion at the edge of a replaced range stays an edit of its own.
- Edits that undo each other panic, as RuboCop's `ClobberingError` does. `cx.edited` tries a fix without that.
- `autocorrect?` is false in a lint run, and `cx.applies_fixes()` here. Few cops need it. The edits of offenses
  inside one another are all printed.

**Text**

- Spans are bytes and RuboCop counts characters. `cx.column` and `source.chars` count characters; `+ 1` on a span is
  right only past an ASCII character.
- `\s` in Ruby includes the vertical tab, and `is_ascii_whitespace` doesn't. Use `util::is_space`.
- `cx.directive` is `DirectiveComment.new`: it passes over one that is commented out, as in `# # rubocop:disable A/B`.
  Ruby that matches `DIRECTIVE_COMMENT_REGEXP` itself finds those too: `WrittenDirective::each`.
- For anything beyond a literal prefix, compile the Ruby's own regexp with `RubyRegex`: it is the same engine.
- `code_lines()` is the one way to take a file apart into lines. It knows that an `__END__` line ends nothing when no
  token precedes it, and that RuboCop's lines have no `\r`, which counts for what comes after them all the same. Clippy
  rejects `str::lines` in a cop.
- A range may go past the end of the file: `offset_beyond`.
- A newline token ends on the next line, so compare the lines where tokens start. `TokenKind::LeftArgParen` is the
  `(` of `a (b)`, which `left_parens?` doesn't match.

**Tree**

- `node.place(n)` is `children[n]`, and `None` when it is `nil`. `first_child` and `child(n)` skip what is missing.
- `on_send` does not see `a&.b`; look for `alias on_csend on_send`. Likewise `on_numblock` and `on_itblock`.
- `==` on nodes in Ruby compares structure, not identity and not text: `same_code`. `equal?` is `is`.
- A setter in `files[:a], b.c = x` is a call named `[]=` without its value.
- Nearly all examples target Ruby 2.7, where RuboCop uses the old parser. That seldom matters, except in
  `Lint/AmbiguousRegexpLiteral`, where RuboCop itself answers some of them differently with Prism.
