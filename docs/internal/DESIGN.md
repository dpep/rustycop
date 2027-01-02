# RustyCop design

What RustyCop is made of, and why. The principles behind it are in
[CLAUDE.md](../../CLAUDE.md#principles-in-the-order-they-win-arguments).

| | |
|---|---|
| [Shape](#shape) | the pipeline, the directories of `src/`, and who starts whom |
| **Cops** | D1 the tree, D2 the scan, D3 fixes, D4 cops in Ruby and in Rust |
| **RuboCop** | D5 config and directives, D6 the cops that we lack, D13 other versions |
| **Commands** | D7 options, D10 todo files, D11 autocorrect, D12 help, D15 Claude Code |
| **The project** | D8 proof, D9 performance, D14 gems |
| [What is next](#what-is-next) | |

## What we are building

A drop-in RuboCop replacement: same config, command line, offenses and exit codes, at a small multiple of the cost of
parsing. Three words recur below:

- **Native cops** are ours, in Rust.
- **The reference** is the RuboCop version that they mirror, 1.93.0.
- **The child** is the project's own RuboCop, started by us for what we can't do.

## Shape

```text
discover files -> resolve config -> [ per file, in parallel:
    read -> parse (Prism) -> lower (our tree) -> directives -> pick plan -> one scan, dispatching cops ]
  + the child, at the same time, for cops we lack -> merge -> redundant directives -> format -> exit code
```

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
  fallback/  the child and its cache (D6)
  cli/       arguments, formatters, exit codes
  versions   which cops and formats hold for other RuboCops (D13)
  cops/      built-in cops: cops/<department>/<name>.rs, plus cops/support/ for shared helpers,
             which plugins get as plugin::support. script/cops.py writes the lists of both
```

A plan is the set of cops that a file gets. Directives are read before it is picked, because `# rubocop:enable X` can
switch a disabled cop on for one file, and because a suppressed offense doesn't get a fix (D3).

`Lint/Syntax` and `Lint/RedundantCopDisableDirective` are stages of the engine, not cops. The second reads every cop's
offenses, the child's included, and a hook for that would show all offenses to all plugins.

### Who starts whom

- **`rustycop` starts RuboCop** for the cops that it lacks (D6).
- **A project with Rust cops builds its own program**, which hands its plugins to `rustycop::cli::main_with`, as
  [examples/own_cops](../../examples/own_cops) does.
- **RuboCop starts that program** with `--for-rubocop`, through the class in `lib/rustycop/cop.rb`. `RUSTYCOP_PROGRAM`
  gives the child the program that started it, so both sides run the same cops. In a file that only RuboCop can judge,
  RuboCop reports these cops if it has the class, and otherwise we do. `examples/own_cops/test.rb` checks this.
- **`rubocop` becomes `rustycop`** by `exec`, when its config loads `lib/rustycop/takeover.rb`:
  - RuboCop has read stdin by then, so its text goes along in an unlinked file.
  - Config that is loaded once files are being linted, as a subdirectory's is, comes too late and doesn't count.
  - `RUSTYCOP_TAKEN_OVER` says which RuboCop it was. That one runs what we lack, with `RUSTYCOP_TAKEOVER=off` against a
    loop.
  - We add nothing to stderr, unless it is a terminal.

  `tests/takeover/test.rb` compares `rubocop` with and without it.

## Decisions

### D1. Cops see our tree, never Prism

Each file becomes one preorder array of small records (start, end, parent, next, name, kind, flags) in the parser
gem's shape: a block is the parent of its call, single statements are bare, arguments are flat. Children of `i` start at
`i + 1`; `next` skips a subtree.

- **Why:** RuboCop's cops and every custom NodePattern are written against that shape, and many look at parents.
- **Lowering mirrors rubocop-ast's `prism_compiler.rb`**, which builds the tree RuboCop's cops see. It is one exhaustive
  `match`, written by hand, so a node type that a new Prism adds fails to compile. The typed wrapper around Prism's
  structs is generated (`script/tree/generate_syntax.py`).
- **Proof:** `script/tree/compare.sh` compares type, range and values of every node with RuboCop's tree. `tests/tree/`
  keeps recorded trees of snippets that use every construct, and what rubocop-ast's node methods say of each node.
- **Absent children and values.** NodePattern is positional: `(send nil? :foo)` and `(if _ nil? _)` see missing
  children, and symbols or numbers that are not nodes. So `Node::slots()` iterates over `Node`, `Nil`, `Name` and
  `Value`, and `flags` has a bit for each optional child. It is an iterator because finding slot `i` walks siblings, so
  indexing in a loop would be quadratic.
- **Names** follow rubocop-ast: `foo?` becomes `is_foo` or `has_foo`, and `node.loc(Part::Selector)` is
  `node.loc.selector`. `Node` has no `==`, as RuboCop's is structural: `is()` is the same node, `same_code()` the same
  structure.
- **Limits:** targets below 3.3 are parsed with the 3.3 grammar, the oldest Prism has. Files that it rejects, or that
  nest too deep, go to RuboCop. Prism doesn't compile regexps, so an invalid one is no syntax error here.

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
Interests::new().calls_starting_with("be_")  // `calls` of all such names
Interests::new().blocks_of(&["describe"])    // blocks whose call has this name
Interests::new().consts(&["OpenStruct"])     // `OpenStruct`, `::OpenStruct` and `A::OpenStruct`
Interests::new().setters()                   // `a.b = 1` and `a[0] = 1`
Interests::new().every_call()                // allowed, and visible in review
Interests::new().every_call().multiline()    // of all these, only nodes that span lines
Interests::new().tokens()                    // the cop calls `cx.tokens()`
```

- **A cop is built from its config**, so options and regexes are parsed once. `config.for_cop("Layout/LineLength")`
  reads another cop's options.
- **Slow interests are spelled out.** `kinds(&[Kind::Send])` panics and points to `every_call()`, and so does `patterns`
  with one that has to be tried on every call or every node.
- **Cops are immutable**, and threads share them. Per-file state is `cx.state::<T>()` and holds `NodeId`s, not `Node`s.
- **Facts that several cops need** are computed once per file, on first use, and read through `Cx`. They hold `NodeId`s
  too, in a `OnceCell` in `Ast` that `Ast::parse` empties. `cx.scopes()` is one: it follows RuboCop's `VariableForce`,
  quirks included. `script/scopes/compare.sh` compares the two, and `tests/scopes/` keeps recorded answers.
  `node.blocks()` and `node.heredocs()` come from lists that lowering makes, so they need no walk.
- **Places in text that isn't ASCII** are found through an index of characters in `Source`, made on first use. So
  `cx.column` costs about the same anywhere on a long line.
- **Tokens** cost time in the parse, so they are collected only if a cop in the plan says `tokens()`. `cx.tokens()`
  panics for one that doesn't.
- **A panic in a cop** is reported as an error of that cop in that file. Only the callback that panicked is lost.
- **A panic anywhere else costs that file.** `in_parallel` catches it, and the file counts as one that we can't read: it
  goes to RuboCop, which a line on stderr says, or `--no-fallback` names it and the run fails. Nothing that we made of
  it is kept. `guarded` does the same for what comes after the scan. `tests/panics.rs` looks for such panics in damaged
  code.
- **Order between cops** matters only when corrections are merged. Duplicate offenses never cross cops.

### D3. A cop computes its fix when it reports

`cx.offense(at, message)` and `cx.offense_with_fix(at, message, |fixer, cx| ...)` do three things, in order:

1. Drop the offense if this cop already reported the same range.
2. Mark it suppressed if a directive covers any of its lines.
3. Otherwise run the fix at once, in lint runs too.

The fix runs in every mode because the result depends on it: RuboCop's JSON prints the edits, some fixes change what the
cop reports next, and an offense is `correctable` only if its fix made an edit and the cop's `AutoCorrect` is not
disabled. That varies from offense to offense, so no cop declares it. And so **a cop is ported together with its fix**.

Edits of one fix combine as in the parser gem's `TreeRewriter`, with RuboCop's policies. Edits that undo one another
panic, which loses the offense, as in RuboCop. D11 has how fixes are applied.

### D4. Custom cops: Ruby as they are, or Rust

**Ruby is the main way to write a cop**, new ones included: it is what authors know, and RuboCop's documentation and
specs apply. Rust is for cops where speed matters most. Effort goes in that order.

**Existing Ruby cops run unchanged.** Porting one is an option for speed, never a condition. Most custom cops are
patterns with a few simple conditions, so we can often run them without Ruby. Where we aren't certain, the cop runs in
the child, because a silent mismatch is worse than a slow cop.

**There is no scripting tier and no rule file.** Whoever can write a pattern can write the Ruby around it, and that runs
in both tools.

#### Running a Ruby cop without Ruby

In `src/rubycop/`, our own parser reads the cop's source and an interpreter runs its methods, on the nodes that native
cops see. It does what Ruby does, or it stops, at one of two levels:

- **The class** has something we can't judge, such as an unknown superclass or mixin: the child gets the cop.
- **A method** gets to something only Ruby can do: the child gets that file. So do files where Ruby would raise, where
  the exact answer isn't known, or where the cop exceeds its limits on steps, recursion or size.

Both name the file, line and call.

**Ruby says which code a cop consists of** (`loaded.rs`), because any code can change a class. The child lists each
enabled cop's class and ancestors, and where each of their methods was written. A cop is read if its source says the
same, and refused otherwise, with the place that differs. That catches `Class.new`, a method from `class_eval`, and
ActiveSupport without `Object#blank?`. It is also refused if its class exists twice, or if a file reopens one of
RuboCop's modules.

**Reading and running it:**

- Mixins, superclasses, `super` and constants are resolved as Ruby does. Only code that some cop can reach is read.
- What a module keeps for the whole run, such as `Language.config`, can be read only after the cop has set it for the
  same file.
- Some constants depend on the version of Ruby or of a gem, such as those made from `Enumerable.instance_methods`. The
  child says what they hold. Without that, a cop restricted to such a list sees every call, and an offense for a name
  that isn't known to be on it goes to RuboCop.
- Interests come from running each hook on a call whose name is none that it compares with. If that provably returns
  without having done anything, the cop sees only the names it compares with. When in doubt it sees every call.
- Calls of a cop are collected during the scan and run at the end of the file, in their order. So its values may borrow
  from the tree, and a cop that stops anywhere leaves nothing behind in the report.
- A cop that joins `VariableForce` gets its scopes before the first node. Hooks that come earlier are refused, as all is
  known by then here.
- A cop that asks for tokens leaves files with a target below Ruby 3.3 to RuboCop. It reads those with the parser gem,
  whose tokens differ here and there.

What the interpreter knows of RuboCop and Ruby is recorded from them: `src/rubycop/facts.txt` and the files in
`tests/rubycop`. `script/rubycop/answer_again.rb` has RuboCop's own cops, interpreted from an installed version's
source, compared with that version.

#### Cops in Rust

**Patterns** are NodePatterns, as in Ruby cops, so a port starts by pasting them. Most nodes that a pattern is tried on
don't match, so a gate (`pattern/layout.rs`) refuses them by type, name, and the types of the first child and first
argument before the matcher starts. `bench --patterns` compares that with the same checks in Rust.

**Plugins** use the `Cop` trait and register a department, its cops and a `default.yml`. `plugin::support`, the helpers
of built-in cops, may change in any release. The rest of `plugin` breaks only with the version number, so what may grow
is `#[non_exhaustive]` or behind a constructor.

**Built-in cops are held to the public API.** A test allows imports of `rustycop::plugin` and `cops::support` only, and
clippy compiles the cops a second time as another crate's (`tests/plugin/cops.rs`), where nothing private can be called.

### D5. Config and directives follow RuboCop's code closely

The loader is a port, not a design of ours: libyaml-compatible YAML 1.1, `inherit_from`, `inherit_gem`, `inherit_mode`,
departments, pending cops, per-directory configs, target versions, versions from the lockfile. Each distinct config
resolves once. Include and Exclude lists are matched once per file, giving one bit per cop.

The registry knows every cop name, including ones only RuboCop can run, so a directive that names one is never
called redundant.

### D6. RuboCop runs the cops that we lack, and its results are cached

Cops we lack run in one child, whoever wrote them: RuboCop, a plugin gem, or the project under `require:`. Its offenses
merge into ours before directives are judged and formatters run.

#### The child

- **It is the project's RuboCop with our `shim.rb` required.** It starts along with our own run and talks through files
  in a private directory, so nothing that Ruby code or a wrapper prints can be taken for a result. `shim.rb` describes
  the protocol.
- **It is the reference, or a version with evidence** (D13). Any other version in the lockfile runs the whole command:
  the project chose its behavior. The same goes for what we can't read: ERB or remote config, gems we don't find.
- **RuboCop is the authority on what code it loaded.** It reports the registry, the enabled cops, the file list if a
  plugin has a say in that, and what was changed:
  - Native cops that the project redefined run in the child.
  - If a gem's version isn't the lockfile's, or a module that its cops share was changed, all cops of that gem run in
    the child.
  - If something was changed that all cops share, such as `Cop::Base` or `AST::Node`, files under that config are
    RuboCop's alone, and it applies Include and Exclude itself.
  - Where the two don't agree on a file, it is RuboCop's.
- **Ruby is bounded.** The child is stopped after five minutes without progress, and it ends itself when we are gone.

#### One file after the other

Ruby cops may remember files that they saw before. With a cop that reports the second class of a name, RuboCop's answer
depends on which files one process inspects, and in which order.

- **The child inspects files in parallel unless RuboCop wouldn't.** That depends on the options and `UseCache`. The list
  of options is the installed RuboCop's own, `DEFAULT_PARALLEL_OPTIONS`, as it changes between versions. `--cache`,
  `--cache-root` and `--fail-fast` are not on it.
- **The child forks one worker for each core, or fewer if memory is short** (`fallback/workers.rs`). Each holds a
  RuboCop, and a container can have 64 cores and 2 GB. Linux says what is left, for the system and for each cgroup
  around us. There are never fewer than two for lack of memory: with one, cops that remember files would see them all,
  as they don't in RuboCop. It wouldn't save memory either, as that one grows larger. `PARALLEL_PROCESSOR_COUNT` wins.
- **A serial run asks about each file once, in RuboCop's order, and in one process.** So we wait for our own linter
  before the first question, as it finds the files that are RuboCop's alone. With `-a`, RuboCop corrects each file that
  it has cops for, as its cops see every text on the way.
- **No cop is interpreted in a serial run over several files.** That a cop has a memory can't be seen in a file where it
  only looks something up.
- **Files left out are those for which RuboCop would call no cop, or that it has in its own cache too.**
- **A file where the two disagree on whether it parses is asked about twice,** the second time after all others, when
  reports are out already. A cop that remembers files could see it late.
- **A parallel run isn't matched here.** What RuboCop finds then depends on how it split the files between workers.

#### Who runs a cop

`fallback/route.rs` decides, with a reason that `--profile` prints.

- A cop stays with RuboCop if the project changed it, and where a directive switches it on.
- It also does if code of the project or of another gem keeps it from correcting in one round with another cop that
  runs here.
- **A cop can give up on a file** with `cx.hand_over`. If the cop is native, or the file can't be read here, RuboCop
  inspects the whole file.
- **`Rails/UniqueValidationWithoutIndex` isn't ported.** It reads `db/schema.rb`, and finds a model's table with the
  inflections of the ActiveSupport in the bundle. Our version would be for one release of a gem that we don't follow.
- **A cop that exists only in Rust has nobody to stand in for it.** Its offenses go beside RuboCop's report, and if it
  couldn't judge the file, that is an error of the run. RuboCop calls directives for such a cop unknown or redundant,
  which we leave out. So nobody says that one of these is redundant in a file that is RuboCop's alone.

#### The cache

- **It holds a record per source file**, under a name made of its content, path, config, options, the code that
  RuboCop loaded, and the project's versions of gems that some cop asks for. A cop with an
  `external_dependency_checksum` has its own part, so that it goes stale alone.
- **If everything is in the cache, Ruby never starts.** What RuboCop said of the project is cached too, with a stamp of
  every file and listing it came from. When the child does start and Ruby, the gems and the files are the same, it
  repeats that answer instead of looking at every class again.
- **A run opens each file once**, as opening files is what a run without changes spends most on. So the linter and the
  cache share what was read, and the records of a run are also kept in one file, for the next run over the same paths.
  Every source is read in full: no file counts as unchanged by its time or size.

#### Less work for Ruby

**Ruby cops run here once they have proved themselves** (`fallback/interpret.rs`):

1. On the first run over the whole project the child does its part, and we run the same cops on the same files beside
   it (D4).
2. A cop with the same offenses, corrections and notes on every file that it got through may run here from then on. The
   verdict counts for one config, the code that RuboCop loaded and our version. Anything else starts over.
3. From such a cop we take only that it has nothing to report. A file where it finds something goes to RuboCop, with the
   cops that are left. If RuboCop doesn't confirm the offense, the cop loses its verdict, and all results that rested on
   it.

What can go wrong is a missed offense, by a cop that missed none on the whole project. `--explain` shows on how many
files the two agreed, and how many offenses there were.

- **A verdict rests on the cop's `external_dependency_checksum` too.** When that changes, as with an edited
  `db/schema.rb`, that cop alone goes back to RuboCop until a full run has compared it again.
- **Later runs read only the code that matters** (`Needed` in `rubycop/read.rs`). The first run notes what that is, so
  all lookups must go through `Modules`, which does the noting.

**RuboCop isn't asked about cops that it wouldn't call** (`fallback/triggers.rs`). Ruby says which callbacks each cop
has, and its `RESTRICT_ON_SEND`. A file with none of those nodes and calls needs no Ruby for the cop, even if we can't
read it. This doesn't cover cops with forces of their own, or with their own way into an investigation. A file with a
syntax error needs Ruby only for cops with `on_other_file`.

**`--no-fallback` never starts Ruby and uses what is known** (`fallback/known.rs`): results from the cache, and cops
that may run here. Nobody confirms what those find, so stderr names them. Cops that are left are listed, in the JSON as
well. Its results are not kept, as they may lack something. With `--cache false` nothing is known, and only native cops
run.

### D7. Command line

RuboCop's options, formats and exit codes keep their meaning. `--profile` is an exception: it prints our timings.

- **No option is ignored silently.** One of RuboCop's that we lack runs the project's RuboCop for the whole command, and
  says so. An unknown one exits 2.
- **A green run means what it means with RuboCop.** If enabled cops can't run because there is no RuboCop, the run exits
  2, unless `--no-fallback` says that is acceptable. If a cop is on that exists only in Rust, a command that would go to
  RuboCop as a whole exits 2 and names it.
- **What we add** to RuboCop's output goes to stderr.
- **`--changed`** filters the files found (`cli/changed.rs`), and those that a plugin adds. Such a run doesn't qualify
  Ruby cops to run here (D6), as that takes the whole project.
- **`--verify`** (`cli/verify.rs`) compares us with the project's RuboCop, for teams to run on their own code.
  - The reference runs without our child, takeover or cache, and so one file after the other. Ours run as they usually
    do, parallel included, as that is what a team relies on.
  - If only our run with a cache differs, in a cop that runs in Ruby, RuboCop runs once more in parallel. If its own
    answer for the cop changes as well, the cop is left out by name.
  - A run that failed, changed files, or errors on both sides are never "the same". Cops with no offense to compare are
    counted.
  - A command is printed in short form only after it has shown the difference.
  - The report names a cop only if it is RuboCop's or from a list of public gems.

### D8. Proof

- **Fixtures recorded by running RuboCop's own specs** at the reference: source, config, full expected offenses. They
  are in the repository, so `cargo test` needs no Ruby. Gems with cops of ours have theirs beside them.
- **Small projects** with todo files, gems, directives and patched RuboCops, in `tests/fallback/projects.yml`.
  `script/fallback/compare.py` runs them, or any project, against RuboCop in every format, with an empty and a full
  cache. `cargo test` replays a recording of some.
- **Corpus runs** against real RuboCop on public repositories, with all cops on.
- **`tests/fixtures/known-differences.tsv`** fails on unlisted differences and on stale entries.
- **Nothing proved is not a pass.** A cop that never fired counts as unexercised. The harness has tests that it can
  fail.
- **Interpreted cops need positive controls.** `script/rubycop/controls.rb` runs the gems' cops on code that their own
  documentation calls bad, and lists by name those that found nothing or left each such file to RuboCop.
  `tests/rubycop/controls.tsv` has the last answer, so `--check` notices a cop that has less to show.
- **On Linux, every night** (`nightly.yml`): generated code with a fixed seed, the small projects, the oldest RuboCop,
  the takeover, own cops and the controls. Each is a job, so a failure doesn't hide others, and a release needs them
  green. Apart from those, a search with a new seed reports what it finds. Code that only RuboCop's parser rejects
  doesn't make it red.
- **Corrections count:** the comparison includes each offense's edits, in characters.
- **Performance gate:** exact callback counts per cop, in `tests/callbacks.rs`. `examples/bench.rs --built-in`
  counts each cop's instructions, for a person to read.
- **Large files:** `tests/growth.rs` lints code that repeats one shape, at two sizes, and fails if the work grows much
  faster than the code. Where RuboCop's own way has to, the shape's entry says why.

### D9. Performance budget

All 600 cops together may take four times read + parse + lower. That is 0.67% of it for each on average, but what a cop
may cost depends on its kind:

| A cop that | may cost |
|---|---|
| starts from a rare name or node | 0.5% |
| looks at calls, blocks or hashes that span lines (`multiline()`), or at tokens | 3% |
| looks at every call, string or name | 5% |

One above its row needs a reason. `Layout/LineLength` and `Layout/RedundantLineBreak` are far above theirs.

Being called costs 1% for every call, before the cop does anything. So narrow the interests before you speed up the
code. Offenses cost too: `Style/StringLiterals` is cheap with a config that fits the code, and among the costliest with
one that doesn't.

Measure instructions, with the sources loaded first, as `examples/bench.rs` does. They repeat from run to run where
times don't.

Tried or worked out, and not worth it:

| Idea | Why not |
|---|---|
| static dispatch in place of `dyn Cop` | the callbacks stay; names in `Interests` remove two thirds of them. Plugins couldn't use it |
| one cop at a time over lists of nodes | 2.7 times the instructions |
| an automaton over all cops' patterns | saves at most 9% of a run if it were free |
| one SIMD pass over the text, or a GPU | the text work that could move is about 1% of a run |
| `mmap` | 16% more instructions than reading into a buffer that is used again |
| other allocators, `panic=abort` | no gain on macOS, as buffers are used again. Linux wasn't measured |
| largest files first | slower than taking them in the order of their paths |
| a cache of native results | linting again costs about as much, as a hit still has to read the file |

### D10. Todo files are generated here

`--auto-gen-config` and `--regenerate-todo` write the file that RuboCop would write, byte for byte apart from the
timestamp, from one merged report of native cops and the child.

**Cops say which setting would have allowed what they found:** the largest value seen for a limit such as `Max`, or the
one style that all the code follows. So this is part of the cop API, and a cop isn't ported until it reports this as
RuboCop's does. It is recorded on every run, because a cached result has to carry it too.

**The sum is made at the end, in the order of the files**, as RuboCop's depends on that order: the first style seen
comes first when several fit, and the array cops compare each file with all before it. So each file keeps the cop's
notes (`cop/allowed.rs`), cut down to what can still matter. `tests/fixtures/todo.json` has RuboCop's own sums to
compare with. The child sends the same facts for its cops. When either side can't supply them, RuboCop generates the
whole file.

**Nothing is written until the end.** RuboCop changes `.rubocop.yml` and the todo file as it goes, and reads them again
when it inspects everything a second time for `Layout/LineLength`. Here both live in memory, where every read of config
finds them first, and the child gets the same texts. Then each is written beside its target and renamed, unless someone
else has changed it in the meantime.

**`--report-unused-todo-entries`** (`cli/audit.rs`) is a second, silent run over the files that the entries name, of
just those cops, with a todo file in memory that lacks the entries. RuboCop takes them out of each resolved config
instead, which differs if a path is also excluded elsewhere. RuboCop then runs the command from the start.

### D11. Autocorrect runs here

`-a` applies safe corrections, `-A` all of them, and `-x` all of the Layout department's. Files and report end up as
RuboCop would leave them, byte for byte. Where we can't be sure of that, RuboCop corrects the file.
`script/correct/compare.py` corrects copies of a directory with both tools and compares.

**Rounds** (`cli/lint.rs`). A file is linted, corrected in memory and linted again until nothing changes, and then
written once. What was corrected is reported as of its own round, the rest as of the last one.

**Merging** (`cop/fixer.rs`, `engine/correct.rs`). RuboCop merges the fixes of a cop's offenses, then the cops' in
registry order, and leaves out a cop whose fixes conflict with those before it, until the next round. An insertion
remembers the range that it was made for, which decides what nests in what. So fixes stay trees until the text is made.
`tests/correct/merges.jsonl` has random ones, with what RuboCop's corrector makes of them. Cops that are
`autocorrect_incompatible_with` each other, listed in `engine/incompatible.tsv`, don't correct in one round. Pairs with
cops of a gem are in `gems/GEM.tsv`.

**Which cops correct** follows `AutocorrectLogic`: not with `AutoCorrect: false` or `disabled`, and under `-a` not with
`Safe` or `SafeAutoCorrect` off. `contextual` holds back in editors only, so it is like `always`.

**Cops that run in Ruby** could correct in any round too. So native cops correct a file first, in memory. Then each
version of its text, the original included, is checked for the cops that we lack (D6): the cache knows the text, or
RuboCop wouldn't call them, or they run here and find nothing, or the child runs them on that text. If none of them has
a correction on any version, RuboCop's rounds would have been the same, and the file is ours. Offenses that they report
on the last version go into the report. When a first full run compares RuboCop with the cops' Ruby code, the corrected
versions wait for the outcome, as most cops run here afterwards.

**Redundant directives** go last, as in RuboCop's `add_redundant_disables`. Once nothing else changes, the stage that
judges them takes out those that it can, and all rounds start again on that text, until there is nothing to take out.
The child is asked about the new versions as well.

**RuboCop corrects a file**, whole and from the original text, when

- a cop that we lack has something to correct on some version, or fails;
- a cop of a gem or the project may do something else while it corrects, by the methods that its code calls;
- a directive switches on a cop that config has off;
- a cop's own fixes conflict, or a cop fails or hands over;
- a cop reports that corrects apart from its offenses, as `Lint/ScriptPermission` does with a `chmod`;
- the text comes back to what it was, or changes more than 200 times: the error is then RuboCop's to word;
- a correction makes the code invalid;
- the text isn't the file's bytes: `\r\n`, or an encoding other than UTF-8.

The child corrects these in memory and sends the new bytes. It is started as soon as a file is known to need it, before
our linter runs, because starting takes most of the time of a run after a small edit. `--profile` has the reasons.

**Writing.** A new file beside the old one is renamed over it, with signals held back in between. Links stay links, and
owner, mode and extended attributes stay. Where a new file can't have them all, or the old one has several names, the
text is written into the file itself. A file that has changed since it was read is left alone, with an error. Files are
written in the order of the report, so `--fail-fast` stops where RuboCop does.

**A cop that exists only in Rust** can't correct a file that is RuboCop's. That file is left alone, with an error.

**Writing a fix.** An edit can detach a heredoc's body, or swallow the next line, and still leave valid Ruby: that the
result parses proves little. A heredoc occupies two stretches of the file, and a node's own range covers only its
opening. So fix helpers that remove or move a node take the body along, and stop before the line break that ends the
terminator.

### D12. Nobody should have to search the web for a cop

- **`--explain COP`** works offline, without Ruby. RuboCop's part of the output stays equal to RuboCop's. Ours are the
  sections "In this project" and "What to type", and a `FILE` after the cop, which RuboCop accepts and ignores. The text
  for RuboCop's cops is built in, and a custom cop's is the comment in its Ruby source.
- **Which line of config decided** is found by reading the files again (`src/config/origin.rs`), only for an answer or
  an error that shows it, so that a normal run doesn't keep the lines.
- **A hint** about `--explain` ends a run with offenses: one line on stderr, only on a terminal, and not under `CI` or
  `-f quiet`.
- **`--docs COP`** prints links and takes short names. `--show-docs-url` is RuboCop's, and as strict, since scripts use
  it.
- **Errors** say what happened, where, and what to do next. A misspelled cop, option or setting names the nearest real
  one. RuboCop's words stay, and our lines come after them, starting with `  --> `.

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
- **The code is all that the cop runs** (`script/record/code.rb`): its file, and the methods and constants that it
  reaches in mixins, superclasses, correctors and helpers such as VariableForce, compared as syntax trees. Names decide
  what is reached, whoever they are called on, which finds too much rather than too little. Comparing whole files would
  be simpler, but a method added to a mixin would then cost every cop that includes it, whether called or not.
- **What all cops share rests on the answers alone**, since it changes with each release. That is the remaining risk:
  `cop/base.rb`, the runner, the parser gems and more, all listed in `SHARED` in `code.rb`.
- **No other version's fixtures are kept**, as one command gets its answers again.
- **Cops don't know versions.** A port follows the reference. Conditions for older behavior would double what each
  release asks of us, for versions that only get rarer.
- **Defaults and obsolete settings come from the project's gem**, through the loader that reads ours. The loader's own
  rules are the reference's, so the child compares each config we resolved with its own, for every cop, and if any
  setting differs RuboCop runs the whole command.
- **The child lists the files**, and says which config each has and which of our cops that config keeps from it. A file
  where we see it otherwise is RuboCop's alone. If that is so for all files, the results are right and nothing is gained, so a
  run and `--verify` report it as a bug of ours, and `compare.py` fails.
- **Files that mention `rubocop` are RuboCop's alone**, since directives have changed with most releases. For
  one, the engine hides an offense if a comment covers any of its lines, as RuboCop does since 1.90, where older ones
  look at the first line only.
- **Nothing is interpreted.** Cops in Ruby are read and called as in the reference, so RuboCop runs them all.
- **What RuboCop prints while it loads is passed on**, from the cache too: pending cops, obsolete settings.
- **Options that are not in all these versions hand over**, as do autocorrect, writing todo files and `--stdin`. Until
  the first result is printed, so does any doubt.

The gain on these versions is mostly the cache: a repeated run starts no Ruby. A first run takes about as long as
RuboCop alone, as the cops that changed since an older minor release run there, however many we port.

### D14. Gems that bring the program

`gem install rustycop` should take seconds and need no Rust. The program doesn't link Ruby, so one gem per platform is
for every Ruby from 2.7 on, and there is nothing to build again when a Ruby comes out.

| Platform | Needs |
|---|---|
| `arm64-darwin`, `x86_64-darwin` | macOS 11 |
| `x86_64-linux-gnu`, `aarch64-linux-gnu` | glibc 2.28 (Debian 10, RHEL 8), RubyGems 3.3.22 (in Ruby 3.2) |
| `x86_64-linux-musl`, `aarch64-linux-musl` | RubyGems 3.3.22 |

- **Anywhere else RubyGems takes the source gem**, as it does with an older RubyGems on Linux. That compiles the crate,
  and says so if there is no Rust.
- **One gemspec** makes both: `RUSTYCOP_PLATFORM` swaps the extension for the program, at the path where the extension
  would put it.
- **Linux is built in containers**, on runners of its own architecture, because a program needs at least the glibc that
  it was built with. Nothing is cross-compiled, so each gem can be tried where it was built.
- **Static musl programs would do for gnu as well**, with two gems fewer. But musl's allocator is known to be slow with
  many threads, which is how we run. Measure that before you merge them.

`.github/workflows/gems.yml` builds all seven gems and tries each where there is no Rust. `release.yml` calls it before
it publishes, so that no gem is pushed unless all of them have worked. [releasing.md](releasing.md) has the steps.

### D15. Claude hears of its offenses right after an edit, and at the end

`--claude-hook` takes an event of Claude Code on stdin and answers it (`cli/claude.rs`).
[claude-plugin.md](claude-plugin.md) has the plugin around it.

After an edit (`PostToolUse`):

- **It never starts Ruby**, which is what takes time. After one full run, little is left out without it. Before that, it
  says once per session what to do, rather than with each edit how much it leaves out.
- **It finds the last full run by directory and config**, not by environment: an editor has another `PATH` than a
  terminal.
- **Only what the edit brought in counts.** The file as it was, which the event has, is linted too. Offenses are the
  same if cop, message and line of code are, numbers in the message aside. Going by the lines of the edit would miss a
  variable whose last use went away. Without the old text, as for a new file, all offenses count.
- **Cops with `AutoCorrect: contextual` wait.** That is RuboCop's list for code that is being written, and its MCP
  server holds back the same.
- **It is context for Claude, not an error**: at most ten offenses, and one line for what `-a` corrects. It exits 0, or
  1 for trouble, which the user sees. 2 would go to Claude.
- **`.rubocop` counts, but never its `-a`.** The hook writes to no file: Claude's next edit would not match.

When Claude is done (`Stop`), the files that it edited get the full check:

- **The hook after an edit notes the file and its first text** under the session's id, outside the project
  (`cli/claude/session.rs`). Going by git would lint what the user changed. Without a note, `Stop` ends before it reads
  any config, as it comes with each turn, a mere question included.
- **We wait 8 s for RuboCop, and the hook's own timeout is 10 s.** Claude Code stops a hook at its timeout without a
  word to anyone. With our limit first, Claude hears what is known without RuboCop, and the user what is missing.
- **The notes go before the check, not after.** One that is cut off or fails would otherwise come again with each turn.
- **RuboCop doesn't run on the first text**, which is on no disk. What is known of it counts. For a cop that nobody ran
  on it, an offense is new if its line of code is.
- **One round.** With `stop_hook_active`, Claude goes on because of a hook already. Edits from then on are kept for the
  next turn's check.
- **`SubagentStop` and `Interrupt` get no answer.** A subagent's edits come with the id of its session, whose `Stop` has
  them; while one runs, `Stop` waits for a later one. After an interrupt Claude Code calls no `Stop`, and listens to no
  hook.

## What is next

1. **The rest of RuboCop's cops**, in batches grouped by shared helper. [port-order.tsv](research/port-order.tsv) ranks
   cops by their share of RuboCop's time, those that are ported included.
2. **Cops of plugin gems**: the rest of rubocop-rspec and rubocop-rails, each for the versions that were compared (D13).
   rubocop-performance is complete.
3. **A first run without Ruby** where the project's Ruby can't matter: the lockfile has pairs of versions that were
   compared, from rubygems.org; `plugins` names those gems alone; nothing has `require`, `inherit_gem`, ERB or `-r`; all
   enabled cops are native; and each gem's default config can be read. A digest of the installed gem's code has to say
   that nobody edited it, which Ruby says now: it starts once in each project with a plugin, even if all cops are ours,
   and no more after edits. Without plugins and with our cops alone, it doesn't start.
   Until then a file costs Ruby's reading, parsing and AST as soon as one of its cops is RuboCop's, and no port shortens
   that. Where that is most of a first run, as on discourse, the last cop ported for a file counts for more than all
   before it. Where hundreds of cops run in Ruby, as on mastodon, each port counts.
4. **A format that teaches**, chosen with `-f`: the code, the fix, and how to learn more. The default output stays
   RuboCop's.
