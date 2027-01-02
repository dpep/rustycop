# rustycop design

Evidence is in [research/](research/), including the [design review](research/design-review.md).

## What we are building

A drop-in RuboCop replacement: same config, command line, offenses and exit codes, at a small
multiple of the cost of parsing. Custom cops in Ruby work as they are, and projects can write
cops in Rust, on the API the built-in cops use.

**Principles, in the order they win arguments**

1. **Right before fast.** An offense that differs from RuboCop 1.93.0 is a bug, or is listed in
   `known-differences` with a reason.
2. **Never skip silently.** A cop we can't run goes to RuboCop or is named in the output.
3. **One API.** Built-in cops get nothing that plugin authors don't. Two things that carry cop names are
   engine stages instead: `Lint/Syntax`, and `Lint/RedundantCopDisableDirective`, which reads every cop's
   offenses, the fallback's included.
4. **Fast by default.** The easy way to write a cop is the fast way. Slow choices are spelled out.

## Shape

```text
discover files -> resolve config -> [ per file, in parallel:
    read -> parse (Prism) -> lower (our tree) -> directives -> pick plan -> one scan, dispatching cops ]
  + RuboCop, at the same time, for cops we don't have -> merge -> redundant directives -> format -> exit code
```

One crate, `rustycop`, with a library and a binary. A project with Rust cops builds its own small binary
that hands its plugins to `rustycop::cli::main_with`, as [examples/own_cops](../../examples/own_cops) does.
For plain RuboCop, `lib/rustycop/cop.rb` is the class that asks such a program, with `--for-rubocop`. A RuboCop that we
start is given our own program (`RUSTYCOP_PROGRAM`), so both sides run the same cops. In a file that is RuboCop's alone,
RuboCop reports them if it has the class, and otherwise we do. `examples/own_cops/test.rb` checks this against RuboCop.

`lib/rustycop/takeover.rb` is for the other direction: `rubocop` loads it with `.rubocop.yml` and becomes `rustycop` by
`exec`. RuboCop has read stdin by then, so its text goes along in an unlinked file. Once files are being linted it is
too late, and config that is loaded then, as a subdirectory's, doesn't count. It says in `RUSTYCOP_TAKEN_OVER` which
RuboCop that was, and that one runs what we lack, with `RUSTYCOP_TAKEOVER=off` against a loop. Nothing of ours is then
on stderr, unless it is a terminal. `tests/takeover/test.rb` compares both.

```text
src/
  source/    bytes, offsets to line and column, CRLF, BOM, __END__, tokens, comments
  tree/      node records, lowering from Prism, Node views     (the only code that sees Prism)
  scopes/    local variables: scopes, assignments, what uses them (RuboCop's VariableForce)
  cop/       Cop trait, Interests, Cx, Offense, Fixer, registry, Plugin
  engine/    plan, scan, per-file state, panic isolation, parallel run
  pattern/   NodePattern parser and matcher
  rubycop/   cops written in Ruby, run without Ruby (D4)
  config/    YAML, loading, inheritance, departments, path matching, target versions
  directive/ rubocop:disable and friends
  fallback/  the RuboCop child and its cache
  cli/       arguments, formatters, exit codes
  versions   which cops and formats hold for other RuboCops (D13)
  cops/      built-in cops: cops/<department>/<name>.rs, plus cops/support/ for shared helpers,
             which plugins get as plugin::support. script/cops.py writes the lists of both
```

Directives come before the scan for two reasons: whether an offense is suppressed decides whether its fix
runs (D3), and `# rubocop:enable X` can switch on a disabled cop for one file. The plan is therefore picked by
config plus the set of opted-in cops, and cached on that pair.

## Decisions

### D1. Cops see our tree, never Prism

Each file becomes one preorder array of 24-byte records (start, end, parent, next, name, kind, flags)
in the parser gem's shape: a block is the parent of its call, single statements are bare, arguments are
flat. Children of `i` start at `i + 1`; `next` skips a subtree.

- **Why:** RuboCop's cops and every custom NodePattern are written against that shape, and 286 cop files
  look at parents. rbcop has several partial views and calls unifying them a rewrite.
- **Cost:** over a quarter of parse instructions, and a fifth for tokens, which come from the same parse.
  `examples/bench.rs` measures each stage.
- **Lowering mirrors rubocop-ast's `prism_compiler.rb`**, which builds the tree RuboCop's cops see. It is
  written by hand, as one exhaustive `match`, so a node type that a new Prism adds fails to compile. What is
  generated is the typed wrapper around Prism's structs (`script/tree/generate_syntax.py`).
- **Proof:** `script/tree/compare.sh` compares type, range and values of every node with RuboCop's tree.
  They are equal for every file of mastodon and discourse. `tests/tree/` keeps recorded trees of snippets that
  use every construct, and what rubocop-ast's node methods say of each node.
- **Absent children and values.** NodePattern is positional: `(send nil? :foo)` and `(if _ nil? _)` see
  missing children, and symbols or numbers that are not nodes. Presence bits in `flags` record which
  optional children exist, and `Node::slots()` iterates over `Node`, `Nil`, `Name` and `Value`. It is an
  iterator because finding slot `i` walks siblings, so indexing in a loop would be quadratic. One table per
  kind describes the slots; the lowering, the typed views and the matcher all use it.
- **Values.** Unescaped string contents and numbers live in a side table, filled during lowering.
- **Locations.** `node.loc(Part::Selector)` and friends return `Option<Span>`. About 410 cop files need them.
- `Node` has no `==`. RuboCop's is structural, so we offer `is()` (same node) and `same_code()`.
- Node methods are named as in rubocop-ast: `foo?` becomes `is_foo` or `has_foo`.
- Past a depth limit, a file goes to the fallback.
- **Known differences:** targets below 3.3 are parsed with the 3.3 grammar, the oldest Prism has. Files that
  it rejects go to the fallback. Prism doesn't compile regexps, so an invalid one is no syntax error here.

### D2. One linear scan, dispatched by kind and call name

```rust
CopDef::new("Style/Foo", |config: &CopConfig| Ok(Foo { max: config.limit("Max")? })).min_ruby(3, 1)

pub trait Cop: Send + Sync {
    fn interests(&self) -> Interests;
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {}
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {}
    fn on_leave<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {}
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {}
}

Interests::new().sends(&["puts", "p"])       // `puts`, not `a&.puts`, as RuboCop's on_send
Interests::new().calls(&["puts", "p"])       // both
Interests::new().kinds(&[Kind::Def])
Interests::new().leave(&[Kind::Class])
Interests::new().blocks_of(&["describe"])    // blocks whose call has this name
Interests::new().consts(&["OpenStruct"])     // `OpenStruct`, `::OpenStruct` and `A::OpenStruct`
Interests::new().setters()                   // `a.b = 1` and `a[0] = 1`
Interests::new().every_call()                // allowed, and visible in review
Interests::new().every_call().multiline()    // of all these, only nodes that span lines
Interests::new().tokens()                    // the cop calls `cx.tokens()`
```

- **A cop is built from its config**, so options and regexes are parsed once. `cfg.for_cop("Layout/LineLength")`
  reads another cop's options, as about 60 RuboCop files do.
- **`kinds(&[Kind::Send])` panics** and points to `every_call()`. So does `patterns` with one that has to be tried on
  every call or every node.
- A `Plan` holds the dispatch tables and is shared across files.
- Cops are immutable. Per-file state is `cx.state::<T>()` and holds `NodeId`s, not `Node`s.
- **Facts that several cops need**, such as variable scopes, are computed once per file, on first use: a
  `OnceCell` in `Ast` that `Ast::parse` empties, holding `NodeId`s, read through a method on `Cx`. Comments are always there. Tokens are collected during the parse if a cop in the plan says `tokens()`;
  `cx.tokens()` panics for one that doesn't. `cx.scopes()` is the first such fact. It follows RuboCop's `VariableForce`, quirks
  included, and costs about 15% of parse. `script/scopes/compare.sh` compares it with the original, and
  `tests/scopes/` keeps recorded answers.
- Order between cops matters only when corrections are merged. Duplicate offenses never cross cops.
- A panic in a cop becomes a reported cop error for that file. Only the callback that panicked is lost.
- A hook that a cop doesn't override is called once per plan, and then no more.
- The engine has two halves, `Worker::parse` and `Worker::scan`, since the directives between them pick the
  plan. `rustycop::testing::lint` runs one cop on a string through the same path. `check` does that for a plugin's cop,
  under a `.rubocop.yml`.

### D3. A cop computes its fix when it reports

`cx.offense(at, message)` and `cx.offense_with_fix(at, message, |fixer, cx| ...)`. Reporting does three things, in
order:

1. Drop the offense if this cop already reported the same range.
2. Mark it suppressed if a directive covers any of its lines.
3. Otherwise run the fix at once, in every mode.

Edits combine as in the parser gem's `TreeRewriter`, with RuboCop's policies. Edits that undo one another panic,
which loses the offense, as it does in RuboCop.

`correctable` is true when the fix produced an edit and the cop's `AutoCorrect` is not disabled. No cop declares
it: 13 of 351 cops that fired on our corpora give mixed answers. RuboCop's JSON prints the edits, and some fixes change
what the cop reports next. So **a cop is ported together with its fix**.

D11 has how fixes are applied. If a cop is on that exists only in Rust, a command that would be handed over to RuboCop
ends with exit code 2 instead, and names it.

### D4. Custom cops: Ruby as they are, or Rust

**Ruby is the main way to write a cop**, new ones included: it is what authors know, and RuboCop's documentation and
specs apply. Rust is for cops where speed matters most. Effort goes in that order.

**Existing Ruby cops run unchanged.** A team switches tools without porting anything; porting is an option for speed,
never a condition. How a Ruby cop runs is our concern and not its author's:

1. *Read natively.* If we can understand the whole cop (its patterns, guards and message), it runs in our engine. We
   refuse whenever we aren't certain, because a silent mismatch is worse than a slow cop.
2. *In Ruby, on as little as possible.* Otherwise it runs in the RuboCop child, given only the files it could report on.

The output can say which cops took which route, and why.

**How a Ruby cop runs natively** (`src/rubycop/`). Our own parser reads its source, and an interpreter runs its methods,
which see the same nodes as any cop here. It does what Ruby does or it stops, at one of two levels:

- *The class* has something we can't judge, such as an unknown superclass or mixin: Ruby gets the cop.
- *A method* gets to something only Ruby can do: Ruby gets that file. So do files where Ruby would raise, where the exact
  answer isn't known, or where the cop exceeds its limits on steps, recursion or size, as code from others could hang.

Both name the file, line and call.

*What a cop is made of* is found as Ruby finds it: the class, its mixins and superclasses, in Ruby's order, with `super`
going up that chain and constants looked up lexically, then along it. `read` therefore takes the cops' files and a
library: the helpers, and the files of RuboCop and its plugins that the cops build on. Base's own methods are known
here; other mixins are read like any code. A cop is refused if something else has a say in what it is: its class exists
in RuboCop or in another file, or a file reopens one of RuboCop's modules. What a module keeps for the whole run, such
as `Language.config`, can be read only after the cop has set it for the same file.

*Classes and modules* that a cop uses are read the same way, and so are the methods that rubocop-ast gives its nodes,
when the library has its source. Our own node methods go first. Names are collected until nothing new is asked for, so
only code that some cop can reach is read.

*Calls* of a cop are collected during the scan and run at the end of the file, in their order. So its values may borrow
from the tree, and a cop that stops anywhere leaves nothing behind in the report.

*RuboCop's own cops*, of an installed version, are read with `read_installed`. `script/rubycop/answer_again.rb` asks that
version about the recorded examples, to compare.

*Local variables*: a cop that joins RuboCop's `VariableForce` gets each scope as it ends, out of `src/scopes`, before the
first node. Hooks that come earlier are refused, as all is known by then here.

*Settings* come from our config loader and are turned into Ruby's objects once per resolved config. `tests/rubycop/project`
has a todo file, a department's settings and a config in a subdirectory, and RuboCop's answers.

*Todo files* (D10): `exclude_limit` and `style_detected` record what would allow the offense.

*Which cops are read* (`loaded.rs`) is for Ruby to say, because any code can change a class. The RuboCop child lists the
enabled cops with their classes, the ancestors of each class and module outside RuboCop, where each of their methods was
written, and the methods that others added to Ruby's own classes. A cop is read if its source says the same, and refused
otherwise, with the place that differs. So a class made with `Class.new`, a method from `class_eval`, and ActiveSupport
without `Object#blank?` are all noticed rather than guessed. D6 has how such a cop gets to run.

Interests come from running each hook on a call whose name is none that it compares with. If that provably returns
without having done anything, the cop sees only the names it compares with. When in doubt it sees every call.

*Some constants depend on the version of Ruby or of a gem*, as those made from `Enumerable.instance_methods` or Rack's
table of statuses do. The child says what they hold. Without that, a cop restricted to such a list sees every call, and
an offense for a name that isn't known to be on it goes to RuboCop.

What the interpreter knows of RuboCop is recorded from RuboCop: which nodes have which methods (`facts.txt`), what these
answer (`probe.txt`), the tokens of files and the comments that belong to nodes (`tokens.txt`), what a cop hears of variables
(`variables.jsonl`), and what Ruby makes of plain expressions and methods (`expressions.txt`, `methods.txt`). RuboCop
reads Ruby before 3.3 with the parser gem, whose tokens differ here and there, so a cop that asks for tokens leaves such
files to RuboCop.

**Patterns in Rust cops** are NodePatterns, as in Ruby cops, so a port starts by pasting them. Most nodes that a pattern is
tried on don't match, so a gate (`pattern/layout.rs`) refuses them by type, name, and the types of the first child and first
argument before the matcher starts. `bench --patterns` compares that with the same checks in Rust.

**Rust plugins** use the `Cop` trait and register a department, its cops and a `default.yml`.
`plugin::support`, the helpers of built-in cops, may change in any release; the rest of `plugin` breaks only with the
version number, so what may grow is `#[non_exhaustive]` or behind a constructor. `src/cops/` is held to the public API: a test
allows imports of `rustycop::plugin` and `cops::support` only, and clippy compiles the cops a second time as another
crate's (`tests/plugin/cops.rs`), where nothing private can be called.

No scripting tier and no rule files: whoever can write a pattern can write the Ruby around it, and that runs in both tools.

### D5. Config and directives follow RuboCop's code closely

Port the loader instead of designing one: libyaml-compatible YAML 1.1, `inherit_from`, `inherit_gem`,
`inherit_mode`, departments, pending cops, per-directory configs, target versions, versions from the
lockfile. Each distinct config resolves once. Include/Exclude lists are matched once per file, giving one bit
per cop.

The registry knows every cop name, including ones only RuboCop can run, so a directive that names one is never
called redundant.

### D6. RuboCop fallback, with a cache that stays warm

Cops we lack run in one RuboCop child, whoever wrote them: RuboCop, a plugin gem, or the project under `require:`.
Its offenses merge into ours before directives are judged and formatters run.

- **The child is the project's RuboCop with our `shim.rb` required.** It starts with our own run and talks through
  files in a private directory, so nothing that Ruby code or a wrapper prints can be taken for a result. The
  protocol is in `shim.rb`; each line of work names a file and its cops, and rounds can follow each other.
- **RuboCop is the authority on what code it loaded.** It reports cops of ours that the project redefined, and its
  version then runs. For a cop of a gem that goes by the gem that it loaded: another version than the lockfile's, or a
  change to one of the modules that the gem's cops share, and all of them run there. It reports changes to what all cops share, such as `Cop::Base` or `AST::Node`; files under
  that config are then its alone, and it applies Include and Exclude itself. It reports the file list if a plugin has
  a say in that, and the registry, and the enabled cops. Where the two don't agree, the file is RuboCop's.
- **`fallback/route.rs` decides who runs a cop**, with a reason that `--profile` prints.
- **The child is RuboCop 1.93.0, or a version with evidence** (D13). Any other version in the lockfile runs the whole
  command: the project chose its behavior, and ours is 1.93.0's. The same goes for what we can't read: ERB or remote
  config, gems we don't find.
- **Ruby is bounded.** No progress for five minutes ends it, and it ends itself when we are gone.
- **The cache holds a record per source file**, under a name made of its content, path, config, options, and the code that
  RuboCop loaded. A cop with an `external_dependency_checksum` has its own part, so that it goes stale alone. rbcop
  keys on loaded cops, and so re-lints everything on each discourse run.
- **On a full hit, Ruby never starts.** What RuboCop said of the project is cached too, with a stamp of every file and
  listing it came from. When it has to start after all, it gets that answer back: it loads the same code, and if Ruby,
  the gems and the files are the same, it repeats the answer instead of looking at every class again.
- **A run opens each file once.** In a run without changes, opening files takes more CPU than anything else in the system,
  so our linter and the lookup in the cache share what was read. The records that a run over more than a few files used
  are also kept in one file, for the next run over the same paths. Every source is still read in full: no file counts as
  unchanged by its time or size.
- **RuboCop is asked once for cops with the same `Include` and `Exclude`** whether they are for a file (`OnDuty` in
  `shim.rb`). Left to itself it asks each cop about each file. Cops with their own way to tell are asked themselves.
- **Ruby cops that we can read run here once they have proved themselves** (`fallback/interpret.rs`). On the first run
  over the whole project RuboCop does its part as always, and we run the same cops on the same files beside it. A cop
  with the same offenses, corrections and notes on every file that it got through may run here from then on. The verdict
  counts for one config, the code that RuboCop loaded and our version; anything else starts over.
- **Only the first run reads all of RuboCop's code for that.** It notes which files something was found in, and what only all
  of the code can tell, such as whether any method has some name. The next run reads just those files: what was found is
  there, and what wasn't is still missing, so each cop comes out the same (`Needed` in `rubycop/read.rs`). All lookups go
  through `Modules`, which does the noting.
- **RuboCop confirms every offense.** All that we take from such a cop is that it has nothing to report. A file where it
  finds something goes to RuboCop with the cops that are left, and a cop whose offense isn't confirmed loses its verdict,
  and all results that rested on it. So what can go wrong is an offense that is missed, by a cop that missed none on the
  whole project. `--explain` has the evidence: on how many files the two agreed, and how many offenses there were.
- **RuboCop isn't asked about cops that it wouldn't call** (`fallback/triggers.rs`). Ruby says which callbacks each cop has
  and its `RESTRICT_ON_SEND`. A file with none of those nodes and calls needs no Ruby for the cop, even if we can't read it.
  Cops with forces of their own, or with their own way into an investigation, aren't judged like that. A file with a syntax
  error needs no Ruby for any cop without `on_other_file`.
- **A verdict on a cop with an `external_dependency_checksum` rests on that checksum too.** When it changes, as with an
  edited `db/schema.rb`, that cop alone goes back to RuboCop until a full run has compared it again, and its results are
  stale.
- Cops stay with RuboCop if the project changed them, and where a directive switches cops on.
- `--profile` says for each cop why RuboCop was asked: to confirm an offense, or what couldn't be interpreted and where.
- A file that a cop gives up on (`cx.hand_over`), native or interpreted, goes to RuboCop: whole for a native cop. So does
  one that we can't read, also when no cop is lacking. Cops of plugins can do that too: the guide says when.
- A cop that exists only in Rust has nobody to stand in for it. What it says of a file goes beside RuboCop's report, and
  if it couldn't judge the file, that is an error of the run. RuboCop calls directives for such a cop unknown or
  redundant, which is left out. So nobody says of a file that is RuboCop's alone that one of these is redundant.
- A cop that is known to find something else here in some version of RuboCop is refused there (`DIFFERENCES` in
  `rubycop/loaded.rs`), rather than left for the comparison to catch.
- Native results are not cached: linting again costs about as much as checking a cache.
- **`--no-fallback` never starts Ruby and uses what is known** (`fallback/known.rs`): results from the cache, and cops that
  may run here. Nobody confirms what those find, so stderr names them. Cops that are left are listed, in the JSON as well.
  Its results are not kept, as they may lack something. With `--cache false` nothing is known, and only native cops run.

### D7. Command line

RuboCop's flags and meanings win wherever they exist, including `-f json` and exit codes 0, 1 and 2. House
conventions fill the gaps: diagnostics on stderr, `--profile`, `--version`. Where a house
short flag clashes with a RuboCop one, RuboCop's meaning stands.

A flag we don't support says so and exits 2; it is never ignored. If enabled cops can't run, because there is no
RuboCop to fall back to, the run exits 2 unless `--no-fallback` says that is acceptable: a green run must mean what it
means with RuboCop.

`--changed` filters the files found (`cli/changed.rs`), and those that a plugin adds. A run with it teaches the fallback
nothing about which Ruby cops can run here: that takes the whole project.

### D8. Proof

- **Fixtures recorded by running RuboCop's own specs** at v1.93.0: source, config, full expected offenses.
  Committed with RuboCop's MIT notice, so `cargo test` needs no Ruby. Gems with cops of ours have theirs beside them.
- **Small projects** with todo files, gems, directives and patched RuboCops, in `tests/fallback/projects.yml`.
  `script/fallback/compare.py` runs them, or any project, against RuboCop in every format, with an empty and a full
  cache. `cargo test` replays a recording of some.
- **Corpus runs** against real RuboCop on pinned public repositories, with all cops on.
- **`tests/fixtures/known-differences.tsv`** fails on unlisted differences and on stale entries.
- A cop that never fired counts as unexercised, not as passing. The harness has tests that it can fail.
- The comparison includes each offense's correction, in characters.
- **Performance gate:** exact callback counts per cop, in `tests/callbacks.rs`. `examples/bench.rs --built-in`
  counts each cop's instructions, for a person to read.

### D9. Performance budget

About 210 CPU ms per 1,000 files for 600 cops, five times read + parse + lower. That leaves about 0.24 ms per cop
per 1,000 files.

The total is what counts: 600 cops may take four times read + parse + lower. The average of 0.67% per cop is no limit
for a single one, as the kind of cop decides what it costs:

| A cop that | may cost |
|---|---|
| starts from a rare name or node | 0.5% |
| looks at calls, blocks or hashes that span lines (`multiline()`), or at tokens | 3% |
| looks at every call, string or name | 5% |

One above its row needs a reason. Being called costs 1% for every call, before the cop does anything. So an interest
that leaves nodes out is worth more than faster code in a cop, and it is the first thing to look for.

Offenses cost too: a config that fits the code makes `Style/StringLiterals` cheap, and the default one on a project with
double quotes makes it one of the costliest.

With RuboCop's defaults, the first 234 cops take about three times read + parse + lower, and those left to port are about
a tenth of the time that RuboCop's cops take. Ported cops with as small a share cost 0.1% to 1.2% each, so all end at
about four times. The costliest on mastodon are `Layout/LineLength` at 12% and `Layout/RedundantLineBreak`, which RuboCop
leaves off, at 11%.
`docs/internal/research/port-order.tsv` ranks the cops left to port by their share of RuboCop's time.

### D10. Todo files are generated here

`--auto-gen-config` and `--regenerate-todo` write the file that RuboCop would write, byte for byte apart from the
timestamp, from one merged report of native cops and the RuboCop child. RuboCop starts each of these runs with an empty
cache, and inspects every file twice when `Layout/LineLength` has its default `Max`; native cops make both passes cheap.

The file holds more than offenses. A cop also says which setting would have allowed what it found: the largest value
seen for a limit such as `Max`, or the one style that all the code follows. So this is part of the cop API, and a cop
isn't ported until it reports this as RuboCop's does. It is recorded on every run, because a cached result has to
carry it too.

RuboCop's sum depends on the order of the files: the first style seen comes first when several fit, and the array cops
compare each file with all before it. So a file keeps the cop's notes (`cop/allowed.rs`), cut down to what can still
matter, and the sum is made at the end, in the order of the files. `tests/fixtures/todo.json` has RuboCop's own sums to
compare with. The child sends the same facts for its cops. When either side can't supply them, RuboCop generates the
whole file.

RuboCop changes `.rubocop.yml` and the todo file as it goes, and reads them again between its two passes. Here both
live in memory until the end, where every read of config finds them first, and the child gets the same texts. Then
each is written beside its target and renamed, unless someone else has changed it in the meantime.

Directories with their own config inherit an empty todo file: RuboCop opens the file for writing before it reads those.
Their files may so be listed for cops that they have a limit for, and we do the same.

`--report-unused-todo-entries` (`cli/audit.rs`) is a second, silent run over the files that the entries name, of just
those cops, with a todo file in memory that lacks the entries. RuboCop takes them out of each resolved config instead.
The two differ if a path is also excluded elsewhere, and then the command is RuboCop's from the start.

### D11. Autocorrect runs here

`-a` applies safe corrections, `-A` all of them, and `-x` all of the Layout department's. Files and report end up as
RuboCop would leave them, byte for byte. Where we can't be sure of that, RuboCop corrects the file.

**Rounds** (`cli/lint.rs`). A file is linted, corrected in memory and linted again until nothing changes, and then
written once. What was corrected is reported as of its own round, the rest as of the last one.

**Merging** (`cop/fixer.rs`, `engine/correct.rs`). RuboCop merges the fixes of a cop's offenses, then the cops' in
registry order, and leaves out a cop whose fixes conflict with those before it, until the next round. An insertion
remembers the range that it was made for, which decides what nests in what. So fixes stay trees until the text is made.
`tests/correct/merges.jsonl` has random ones, with what RuboCop's corrector makes of them. Cops that are
`autocorrect_incompatible_with` each other don't correct in one round: `engine/incompatible.tsv`, from RuboCop. Gems add
to these lists, always with a cop of their own, and a file that such a cop corrects is RuboCop's.

**Which cops correct** follows `AutocorrectLogic`: not with `AutoCorrect: false` or `disabled`, and under `-a` not with
`Safe` or `SafeAutoCorrect` off. `contextual` holds back in editors only, so it is like `always`. A cop that does
something else while it corrects asks `cx.applies_fixes()`.

**Cops that run in Ruby** take part in every round too. So native cops correct a file first, with the result held in
memory. Then each version of its text, the original included, is looked at for the cops that we lack, as in D6 but
without Ruby: the cache knows the text, or RuboCop wouldn't call them, or they run here and find nothing. If none of
them has a correction on any version, RuboCop's rounds would have been the same: the order of cops and the incompatible
ones matter only between cops that correct. Offenses they report on the last version go into the report. On a first run
most cops haven't proved themselves yet, and RuboCop corrects more files. One pass of the child over all versions would
answer the same question, and can follow if the numbers ask for it.

**Which files are RuboCop's**, whole and from the original text:

- a cop of a gem or the project may do something else while it corrects, by the methods that its code calls;
- a cop that we lack has something to correct on some version, or fails, or only Ruby could tell;
- a directive turns out to be redundant, as `Lint/RedundantCopDisableDirective` corrects last and starts the rounds again;
- a cop's own fixes conflict, a cop fails or hands over, a directive switches a cop on that config has off, or a cop reports
  that corrects apart from its offenses, as `Lint/ScriptPermission` does with a `chmod`;
- the text comes back to what it was, or changes more than 200 times: the error is then RuboCop's to word;
- a correction makes the code invalid, so that such a file is never one of ours;
- the text isn't the file's bytes: `\r\n`, or an encoding other than UTF-8.

The child corrects them in memory and sends the new bytes. `--profile` has the reasons. It could send its fixes as trees
instead, for us to merge, at the price of a round trip per round. That waits until such files turn out to be many.

**Writing.** Beside the file, then renamed, with signals held back in between; links stay links, and owner, mode and
extended attributes stay. Where a new file can't have them all, or the old one has several names, the text is written
into the file itself. A file that has changed since it was read is left alone, with an error. RuboCop's own results are
written the same way. Files are written in the order of the report, so `--fail-fast` stops where RuboCop does.

**With other options.** `--only`, `--except` and todo files choose cops as in a lint run. `--stdin` prints the text after
the report. The result cache holds what cops found in a text, whatever the mode, so a lint run also serves `-a`.
`--disable-uncorrectable`, `--diff`, `--auto-gen-config` and other versions of RuboCop hand over the whole command.
With `--no-fallback`, native cops correct what they can, and the files that take more are listed with the reasons. A cop
that exists only in Rust can't correct a file that is RuboCop's: that file is left alone, with an error.

**Proof.** `script/correct/compare.py` corrects copies of a directory with both tools and compares bytes and reports.

From [rwr](https://github.com/dpep/rwr), which rewrites Ruby at scale (MIT, same author):

- **Parsing is not proof.** An edit can detach a heredoc's body, or swallow the next line, and still leave valid Ruby.
- **A heredoc occupies two stretches of the file.** A node's own range covers only its opening. Fix helpers that remove
  or move a node take the body into account, and stop before the line break that ends the terminator.

### D12. Nobody should have to search the web for a cop

- **`--explain COP`** works offline and at once, without Ruby. It prints what RuboCop's prints, and then what is true
  here: whether the cop is on, which file decided that, its settings, and whether it corrects. The text for RuboCop's
  own cops is built in, generated from their comments and `default.yml` at the version we follow (MIT, in NOTICE.md).
  A custom cop's text is the comment in its Ruby source. A short name such as `GuardClause` works when one cop has it.
  RuboCop's part stays equal to RuboCop's; ours are the sections "In this project" and "What to type". There is no
  JSON, as RuboCop ignores `-f` here too. If config can't be read, its own cops are still explained, with the reason;
  a broken config exits 2 all the same, as with RuboCop.
- **`--explain COP FILE`** adds whether the cop applies to the file, and the pattern, config line or comment that keeps
  it off. RuboCop accepts paths there and ignores them, so its command lines keep their meaning and exit code.
- **A hint** about `--explain` ends a run with offenses: one line on stderr, only on a terminal, and not under `CI` or
  `-f quiet`.
- **Which line decided** is found by reading the config files again, and only for an answer or an error that shows it,
  so that a normal run doesn't keep the lines (`src/config/origin.rs`).
- **Links**: `--docs COP`, with the names that `--explain` takes, the `DocumentationBaseURL` that plugins set, and the
  style guide. `--show-docs-url` is RuboCop's, and as strict, since scripts use it.
  Clickable where the terminal can do it.
- **A format that teaches**, chosen with `-f`: the code, the fix, and how to learn more. The default output stays
  RuboCop's.
- **Errors** say what happened, where, and what to do next. A misspelled cop, option or setting names the nearest real
  one, and never passes quietly. RuboCop's words stay, and our lines come after them, starting with `  --> `.

### D13. Other RuboCop versions get what was seen to be the same

A release changes a quarter of the cops, and nine in ten changes of a cop's code change its answers. So nothing is
assumed of another version, and a project on one keeps that version's behavior.

- **`src/versions.tsv` lists what is the same, by cop and version**, written by `script/versions.py`. What it doesn't
  name is not claimed, and RuboCop runs it. A format is claimed in the same way. The JSON of 1.88 to 1.91 is the
  reference's without corrections and errors, and that is claimed under a name of its own.
- **A cop is claimed if both its answers and its code are the same.** No set of inputs shows every change, so neither
  is enough alone. There is no way to claim a cop by hand. What can be judged by hand is code that a release only wrote
  in another way: `script/record/equivalent.tsv` names it, by its hash in both versions and with the reason, and a cop
  that runs it still needs the same answers.
- **A cop of a gem rests on two versions**, that of the gem and that of RuboCop, so `src/versions/GEM.tsv` lists pairs,
  as `3.11.0+1.93.0`, and only the pairs that were compared. A cop runs here if the lockfile has such a pair and takes
  the gem from rubygems.org: a checkout may hold anything under its number. Otherwise it is one of the cops that we
  lack. The gem's own base class and plugin file are shared by its cops, as `cop/base.rb` is by RuboCop's.
- **The answers compare RuboCop with RuboCop**, not our ports with each version. Both versions answer the inputs of
  both versions' specs and our own examples, under the defaults of the version in question, and real files with all
  cops on, as they are and with lines changed at random. The older one answers with the parser gems of its day and with
  the reference's, as a project may have either.
  Our ports are held to the reference by the fixtures, so what holds for RuboCop's cop holds for the port, and new ports
  need no step. New examples of ours do: the table says which ones each version was asked, and the gate names the rest.
- **The code is all that the cop runs** (`script/record/code.rb`): its file, and the methods and constants that it reaches
  in mixins, superclasses, correctors and helpers such as VariableForce, compared as syntax trees. Names decide what is
  reached, whoever they are called on, which finds too much rather than too little. Whole files would be simpler, but a
  method added to a mixin that no old cop calls would then cost up to half of the claims.
- **What all cops share rests on the answers alone**, since it changes with each release. That is the remaining risk:
  `cop/base.rb`, `cop/util.rb`, the commissioner, team, registry, corrector and offense classes, the config and runner,
  `core_ext`, and the parser, prism, regexp_parser, rubocop-ast and unicode-display_width gems. `SHARED` in `code.rb`
  has the full list.
- **No other version's fixtures are kept.** Its answers would be 8 MB each, and can be had again with one command.
- **Cops don't know versions.** A port follows the reference. Conditions for older behavior would double what each
  release asks of us, for versions that only get rarer.
- **Defaults and obsolete settings come from the project's gem**, through the loader that reads ours. The loader's own
  rules are the reference's, so the child compares each config we resolved with its own, for every cop, and if any
  setting differs RuboCop runs the whole command.
- **The child lists the files**, and says which config each has and which of our cops that config keeps from it. A file
  where we see it otherwise is RuboCop's alone.
- **Files that mention `rubocop` are RuboCop's alone**, since directives have changed with most releases. They are
  3.5 percent of mastodon, and about one or less of rails and discourse. Known work, should that be worth it: the
  engine hides an offense if a comment covers any of its lines, as RuboCop does since 1.90, where older ones look at
  the first line only.
- **Nothing is interpreted.** Cops in Ruby are read and called as in the reference, so RuboCop runs them all.
- **What RuboCop prints while it loads is passed on**, from the cache too: pending cops, obsolete settings.
- **Options that are not in all these versions hand over**, as do autocorrect, writing todo files and `--stdin`. Until the first
  result is printed, so does any doubt.
- **A linter for more versions has its place in `versions::Like`**: whatever runs a cop from that version's own source
  answers `has` there, with evidence of its own.

The gain on these versions is mostly the cache: a repeated run starts no Ruby. A first run takes about as long as
RuboCop alone, and the cops that changed since an older minor release keep it there, however many we port.

### D14. Gems that bring the program

`gem install rustycop` should take seconds and need no Rust. The program doesn't link Ruby, so one gem per platform is for
every Ruby from 2.7 on, and there is nothing to build again when a Ruby comes out.

| Platform | Needs |
|---|---|
| `arm64-darwin`, `x86_64-darwin` | macOS 11 |
| `x86_64-linux-gnu`, `aarch64-linux-gnu` | glibc 2.28 (Debian 10, RHEL 8), RubyGems 3.3.22 (in Ruby 3.2) |
| `x86_64-linux-musl`, `aarch64-linux-musl` | RubyGems 3.3.22 |

- **Anywhere else RubyGems takes the source gem**, as it does with an older RubyGems on Linux. That compiles the crate,
  and says so if there is no Rust.
- **One gemspec.** `RUSTYCOP_PLATFORM` swaps the extension for `libexec/bin/rustycop`, which is where the extension puts it
  too, so nothing else knows the difference.
- **Static musl programs would do for gnu as well**, with two gems fewer. But musl's allocator is known to be slow with
  many threads, which is how we run. To be measured before anyone merges them.
- **Linux is built in containers**, on runners of its own architecture, because a program needs at least the glibc that it was
  built with. Nothing is cross-compiled, so each gem can be tried where it was built.
- **A Gemfile.lock lists platforms.** One written on a Mac may need `bundle lock --add-platform x86_64-linux-gnu` for CI.

`.github/workflows/gems.yml` builds all seven gems, installs each where there is no Rust, and lints a file.
`script/gem/build.sh` and `test.sh` do the same on one machine. Publishing is left to `release.yml`, which calls it, so
that no gem is pushed unless all of them have worked. RubyGems has no transaction: a release that stops halfway is run
again, and skips what is there. [releasing.md](releasing.md) has the steps.

### D15. Claude hears of its offenses right after an edit, and at the end

`--claude-hook` takes an event of Claude Code on stdin and answers it (`cli/claude.rs`). [claude.md](claude.md) has
the plugin around it and what is next. After an edit (`PostToolUse`):

- **The budget is "no Ruby", not a choice of cops.** After one full run, little is left out without it.
- **It finds the last full run by directory and config**, not by environment: an editor has another `PATH` than a terminal.
- **Only what the edit brought in counts.** The file as it was, which the event has, is linted too. Offenses are the same if
  cop, message and line of code are, numbers in the message aside. Going by the lines of the edit would miss a variable whose
  last use went away. Without the old text, as for a new file, all offenses count.
- **Cops with `AutoCorrect: contextual` wait**: that is RuboCop's list for code that is being written,
  and its MCP server holds back the same.
- **It is context for Claude, not an error**: at most ten offenses, and one line for what `-a` corrects. It exits 0, or 1
  for trouble, which the user sees. 2 would go to Claude.
- **`.rubocop` counts, but never its `-a`.** The hook writes to no file: Claude's next edit would not match.
- **Before the first full run it says once per session what to do**, rather than with each edit how much it leaves out.

When Claude is done (`Stop`), the files that it edited get the full check:

- **The hook after an edit notes the file and its first text** under the session's id, outside the project
  (`cli/claude/session.rs`). Going by git would lint what the user changed. Without a note, `Stop` ends before it reads any
  config: it comes with each turn, a mere question included.
- **It waits 8 s for RuboCop**, and the hook's own timeout is 10 s. Claude Code stops a hook at its timeout without a
  word to anyone. So the limit that counts is ours: Claude hears what is known without RuboCop, the user what is
  missing. After an edit, 5 s are plenty without Ruby, and `Stop` has the file again.
- **The notes go before the check, not after.** One that is cut off or fails would otherwise come again with each turn.
- **RuboCop doesn't run on the first text**, which is on no disk. What is known of it counts. For a cop that nobody ran on
  it, an offense is new if its line of code is.
- **One round.** With `stop_hook_active`, Claude goes on because of a hook already. Edits from then on are kept for the next
  turn's check.
- **`SubagentStop` and `Interrupt` get no answer.** A subagent's edits come with the id of its session, whose `Stop` has them;
  while one runs, `Stop` waits for a later one. After an interrupt Claude Code calls no `Stop`, and listens to no hook.

## Build order

1. **Skeleton**: core types, module boundaries, gate.
2. **Foundation**, three lanes: engine and tree; config, directives and CLI; conformance recorder and harness.
3. **API proof**, each cop with its fix: TrailingCommaInArguments, StringLiterals, IndentationWidth,
   UselessAssignment, GuardClause, NestedTernaryOperator, RedundantParentheses, SpaceInsideParens, and
   `Discourse/Services/EmptyLinesAroundBlocks` as an outside author. Then the ten costliest, against the budget.
   The trait may change here, and only here.
4. **Fallback**, which makes the tool usable on real projects.
5. **NodePattern.**
6. **Todo files**: the cop API for settings that would allow an offense, then the generator. Before batch porting, so that
   no cop has to be revisited.
7. **Port in batches** grouped by shared helper.
8. **Autocorrect**: `-a` and `-A` (D11).
9. **Plugin gems**: rails, rspec, performance.

Ergonomics (D12) has no step of its own. `--explain`, the links and unknown names come right after the fallback; the
teaching format comes after autocorrect, which it shares its fixes with.
