# Prior art: what to start with

What four Rust ports of RuboCop learned that changes a decision for rustycop. Detail is kept only where it does.

**How to read the evidence.** Paths such as `rbcop:src/runner.rs` are relative to that project's checkout (`$SCRATCH/prior/<project>`). `#123` is an rbcop issue or PR unless another project is named. *Verified* means we ran or read it ourselves. *Reported* means the project's own docs say so and we did not reproduce it.

| Project | Parser | Scope | Licence | Use it for |
|---|---|---|---|---|
| [rbcop](https://github.com/costajohnt/rbcop) 0.9.0 | patched Prism 1.9.0 | core plus the main plugins, autocorrect, RuboCop fallback | MIT | almost everything: 546 issues, most with a repro |
| [nitrocop](https://github.com/6/nitrocop) | stock Prism 1.x | core and plugins, large corpus | **none** | ideas and behaviour only, never code |
| [sonicop](https://github.com/owayo/sonicop) | tree-sitter, plus Prism and ported parser-gem tables | core, RuboCop 1.89.0 | MIT | harness design, and the cost of the wrong parser |
| [visualitypl/rustocop](https://github.com/visualitypl/rustocop) | patched Prism 1.9.0 | core and performance, own config format | MIT | walker, shared facts, spec oracle |

Three findings matter most:

1. **The unpatched `ruby-prism` 2.3.0 crate is enough.** What rbcop forked Prism 1.9.0 for is now in the crate, reachable from it, or only needed to imitate the old parser gem (section 2).
2. **The fallback is the speed limit.** One unported custom cop takes rbcop from 54-94x faster than RuboCop down to 4.2-4.7x ([#805], reported). The plugin API is therefore a performance feature.
3. **rbcop's slow warm run comes from one disabled cop**, not from cache pruning or rewriting (section 5).

## 1. Engine shape

| | Walk | Filtering | Parents | Per-file state |
|---|---|---|---|---|
| rbcop | one pre-order walk | node kind, then method name for calls | ancestor stack, plus several separately built parser-shaped views | `cx.state::<T>()`, type-erased |
| nitrocop | one pre-order walk | node kind | not supplied by the walker | cop's own problem; its docs warn about races on shared cops |
| sonicop | flat index, each cop queries `nodes_of(kind)` | kind lists | parent array in the index | locals: a cop is one function call per file |
| visualitypl/rustocop | one walk, enter and optional leave | `wants_node(kind)` | ancestor stack | `Fact<T>` slots on the source file |

Sources: `rbcop:src/runner.rs` and `src/cop.rs`, `nitrocop:src/cop/walker.rs`, `sonicop:src/rules/mod.rs` (`AstIndex`), `rustocop:src/cops/mod.rs` and `src/cops/walk.rs`.

**Recommendation: one indexed tree per file, in parser-gem shape, with one dispatching walk over it.**

- **Build an index, not just a stack.** Parent, children, subtree length and kind sit in flat arrays addressed by a `u32` node id. 286 of RuboCop's cop files use `.parent` or `each_ancestor` (verified by search), and cops also ask for the parent of a node that is not the current one, which a stack cannot answer. sonicop measured 84% of CPU re-deriving tree structure before it added this index (reported, `sonicop:AGENTS.md`).
- **Give the index RuboCop's shape.** Cops are written against the parser gem's tree: a block is the *parent* of its call, `begin` nodes appear for parentheses, `a += 1` contains no `send`. rbcop exposes raw Prism and grew at least five partial translations of it. Its `docs/known-gaps.md` says one shared tree would be better but is now a rewrite. Keep the Prism node reachable for the rare cop that needs it.
- **Never expose `ruby_prism::Node` in the plugin API.** In rbcop, a Prism bump breaks every plugin author.
- **Dispatch on kind, and on method name for calls, from the first commit.** 205 RuboCop cop files declare `RESTRICT_ON_SEND`. rbcop added name dispatch late ([#776]) after its benchmarks named it as the next lever.
- **Provide leave hooks.** Seven cops define `after_leaving_scope` and others use `after_send`, `after_class` or `after_block`. Without a hook, each port runs its own extra walk.
- **Call cops in registry order.** Evaluation order decides which of two same-range offenses or corrections wins.

**Trap, verified on 2.3.0.** `Visit`'s generic enter hooks skip children whose field has a concrete type. For a small `def` with `if/else` and `rescue`, the hooks never saw the `StatementsNode`, `ArgumentsNode` or `RescueNode`; overriding the typed methods did. nitrocop's walker relies on the hooks alone. Fill the index through the typed methods, and test it against a full node count.

**State.** Cops are immutable and shared across threads. The engine creates a typed state value per cop per file. Anything two cops need (tokens, variable analysis, comment map) is a lazily computed fact on the file. Before rbcop shared these, nine cops built the same tree, twelve built the tokens, and a file could be parsed three times ([#401]).

**Offsets**

- Use byte offsets everywhere inside. Convert to line and column only when reporting.
- RuboCop counts **characters**. Every `begin_pos + n` in a cop is character arithmetic. sonicop had two cops panic on lines that open with a multibyte character.
- One `Source` type owns the awkward cases: CRLF (RuboCop sees LF; corrections must write CRLF back), BOM ([#493], [#505], [#521]), `__END__`, and `# encoding: ascii-8bit`, where a column is a byte.
- Generate the display-width table from the `unicode-display_width` gem. sonicop's hand-written one drifted.

**Robustness.** Catch panics per cop, so do not build with `panic = "abort"`. Walk with an explicit stack or a large thread stack: deeply nested generated files overflowed worker stacks in both rbcop and sonicop.

## 2. Prism: no fork needed

rbcop's four patches (`rbcop:vendor/ruby-prism.patches`) against what `ruby-prism` 2.3.0 offers. We built two small programs against the released crate to check.

| rbcop patch on 1.9.0 | Need it? | 2.3.0 |
|---|---|---|
| Parse options: version, `partial_script`, locked encoding | yes | Built in: `Options` and `parse_with_options`. *Verified* |
| Token callback during parsing | yes | The C function `pm_parser_lex_callback_set` is linked but missing from the bindings. Declaring it `extern "C"` and driving `ruby-prism-sys` works unpatched; on our sample, token boundaries equal `Prism.lex` in Ruby. *Verified* |
| `NodeList::get(i)` in constant time | no | Still absent. Our index replaces it |
| Diagnostic id names | maybe | `pm_diagnostic_type` is in the sys crate. Only `Lint/Syntax` needs it |
| Tree rewrites (`_1`, heredoc ends, variable calls) | no | All imitate the parser gem below Ruby 3.3 |
| Renamed crate | no | Only exists because `[patch]` does not reach dependents |

- **`partial_script` is mandatory.** RuboCop's translation layer always sets it. Without it a top-level `yield` is a syntax error (verified).
- The token route above parses a second time, because the safe crate does not accept a parser we made. Do it lazily: 55 RuboCop cop files read tokens. If profiling says it matters, build both the tree and the tokens through the sys crate, or offer the callback upstream.
- Keep the callback declaration in one module with a test comparing it with known tokens. It depends on the C struct layout, so pin `ruby-prism-sys` exactly.
- 2.3.0 ships pregenerated bindings, so builds need no libclang, and it avoids the `links = "prism"` clash that hosts on 2.x hit with rbcop ([#858]).
- Our RuboCop reference resolves the `prism` gem to 2.3.0 as well. **Pin both to the same version** and bump them together, or syntax messages will drift.

sonicop shows the cost of another parser. On tree-sitter it needs fix-ups for local variables, `?x` literals and vertical tabs, plus two copies of Prism and the parser gem's ported LALR tables, and its remaining corpus differences are mostly parser recovery (`sonicop:CONFORMANCE.md`).

## 3. Config

Port RuboCop's `ConfigLoader` closely; don't design a new one. `rbcop:docs/rubocop-config-semantics.md` is the best written specification. About a fifth of rbcop's issues are config or YAML (114 of 546, sorted by title keywords, so approximate).

**Semantics that caused real bugs**

- **YAML is 1.1, as Psych reads it.** `yes`, `on`, `1e3` and `1_000` have surprising types ([#13]). About 25 issues between [#516] and [#574] ended with rbcop porting libyaml's scanner. Start with a libyaml-compatible parser and do not chase error wording.
- **Which file applies.** The nearest `.rubocop.yml` above each *file*, not above the working directory. The topmost config's `AllCops/Exclude` is still applied.
- **Path bases.** `Exclude` is made absolute against the config's directory. `Include` is not, but is rebased for inherited `.rubocop*` files. The base is the working directory if the config's name does not start with `.rubocop`. nitrocop missed about 23,000 offenses from 16 or more Rails cops this way, with an external config (reported).
- **Merge order.** Gems from `inherit_gem` come before `inherit_from`. Arrays replace unless `inherit_mode` says merge. `nil` unsets only in the final merge with defaults.
- **Departments.** Department settings merge shallowly into cops. Nested departments and plugins loaded only in a subdirectory leaked between directories ([#418]-[#431]).
- **`Enabled: pending`** is a third state that depends on `NewCops`. 163 of 613 entries in the 1.93.0 default config use it, so the unconfigured set is 394 cops.
- **Regexes are Ruby's.** `AllowedPatterns` needs lookaround, and a shared backtracking budget made results nondeterministic ([#171], [#324]).
- **Directives opt in.** `# rubocop:enable X` can switch on a cop the config disabled.
- **Symlinks.** Canonicalising paths broke matching on macOS, where `/tmp` is a symlink. Match the path as given.
- **ERB** ([#294]) and `require` need Ruby. Detect them, and run Ruby only then.

**Target versions.** With nothing configured, RuboCop 1.93.0 targets Ruby **2.7**, so "below 3.3" is a default and not an edge case. Rails comes from `TargetRailsVersion`, else `railties` in the lockfile, else 5.0. The locked Rack version also changes results: 4,457 against 4,406 offenses in our discourse runs.

**Gem lookup.** Read gem versions from the project's `Gemfile.lock`. rbcop asks plain `ruby`, which ignores Bundler. Run outside `bundle exec`, it found another installed `rubocop-discourse`, reported 21 missing cops instead of 27, and failed (verified).

**Performance.** rbcop's Include/Exclude matching, per cop per file, cost more than any cop: 9-16% of CPU until memoised, then 1-5% (reported, `rbcop:docs/benchmarks.md`). nitrocop found the same. Resolve each distinct config once into an enabled-cop table, group cops sharing an Include/Exclude list, and match each list once per file.

## 4. Directives

- Modes are `disable`, `enable`, `todo`, `push`, `pop`, and the `-next` forms; `push` takes signed arguments. Match RuboCop's regex literally, including its ASCII `\s`.
- **The registry must know cops we don't run.** If a name is unknown, its directive looks redundant and `-A` *deletes it from the user's code* ([#392], [#490], [#905], [#950]). Load names from every plugin's `default.yml`.
- **Plugins register their department too**, not just their cops. Otherwise `disable all` misses them ([#839], from an outside author).
- Redundancy runs last, after native cops *and* fallback results. Never report it for a cop that did not run, for `disable all`, or for a department containing such a cop.
- Record suppressed offenses as suppressed. Redundancy needs them, and so does the cache.

## 5. RuboCop fallback

rbcop starts `rubocop --except <native cops>` with a custom formatter and merges the results (`rbcop:src/cli/fallback.rs`). nitrocop prints the uncovered cops (`--rubocop-only`) for a second command. sonicop and visualitypl/rustocop do not run missing cops and print a notice.

### Why rbcop's warm run is slow

Measured: on discourse a warm rbcop run used about 50 s of CPU against RuboCop's 7 s.

**Cause: a single cop disables caching for all fallback results, even though it is disabled in config** ([#1001]).

1. `Discourse/RequestSpecStructure` overrides `external_dependency_checksum`, because it also depends on controller files. It is `Enabled: false` by default.
2. rbcop's formatter checks whether *any loaded cop class* overrides that method. If one does, rbcop caches nothing from the child.
3. Every run then re-lints every file with real RuboCop.

Checks:

- After the warm run, none of discourse's 11,039 cache entries held a Discourse offense, though RuboCop reported many. Mastodon, without that cop, had two entries per file.
- On 52 discourse files, removing that one method doubled the entries from 52 to 104, with identical output. An otherwise equal control stayed at 52.
- **Entries are not rewritten.** Their birth times are from the cold run and only modification times moved. rbcop touches an entry on each hit so that pruning is least-recently-used ([#778]).

A second defect is hidden behind it: with two entries per file, large projects exceed the 20,000-entry limit and prune themselves every run. That is fixed after 0.9.0 ([#1000]).

### Design

- Have the child report external checksums **only for enabled cops**, and put them in the key. RuboCop's own cache does this. Key per dependency group so that one cop cannot spoil the rest.
- On a full cache hit, don't start Ruby. Record the files the child loaded, and check their digests natively.
- Pass the child only files that match its cops' Include/Exclude.
- RuboCop needs its cache enabled to run in parallel. Give it a throwaway cache root ([#831]).
- **Detect reopened built-in cops.** If project code patches `Style/Foo`, the native version is wrong and the patched one must run ([#801], [#809], [#819]).
- Hand over stdin, exit status and `.rubocop` options explicitly. Each was a bug ([#812], [#811], [#414]).
- Fallback runs project Ruby. Offer a flag that forbids it, as rbcop does ([#771]), and list skipped cops in the JSON.
- **Gate:** a second run on an unchanged tree must inspect zero files in Ruby. The output is identical either way, so comparing output cannot catch it.

## 6. Cache

rbcop keeps one file per source file. Its key covers the build, options, path, mode, config and content (`rbcop:src/cli/cache.rs`).

- **Key on content, not modification time.** Include the binary's digest, target versions and locked gem versions. RuboCop's own key omits some of these.
- **One record per source file**, with separate native and fallback sections. This removes the double-count bug and lets either half be invalidated alone.
- **Project-wide facts break per-file caching.** Cops using a project index or `db/schema.rb` depend on other files. Declare that dependency in the cop's metadata and key those cops separately.
- Hash the binary with a fast hash: SipHash cost about 30 ms at startup ([#777], reported).
- Never write one large index unbuffered: sonicop's took 115 of 135 seconds on ruby/ruby (reported).
- Write to a temporary file and rename. Store suppressed offenses.
- **Ship without a native cache first.** visualitypl/rustocop has none and reports 371 ms for 1,793 files, against 775 ms for RuboCop warm. Caching *fallback* results is what pays.

## 7. Conformance harness

| Approach | Who | Strength | Blind spot |
|---|---|---|---|
| RuboCop's specs, parsed statically | rbcop | no spec environment needed | interpolation and helpers need an evaluator |
| RuboCop's specs, **executed** with recording hooks | sonicop, visualitypl/rustocop | sees the real source and config of every example | needs a RuboCop checkout |
| Real corpora, all cops on | all | ordinary code at scale | cannot show shapes RuboCop is silent on; default options only |
| Option variants and construct matrices | rbcop, nitrocop | non-default styles | generated code |
| Differential fuzzing | rbcop | odd syntax | long tail of trivia |

**Most bugs for the effort.** No project kept a clean measure. The best single data point is [#885]: flipping option values, plus two generated matrices of about 700 small files each, exposed 18 bugs in a day on code that already matched everywhere, with under a minute of RuboCop time per matrix. Executed specs come first anyway, because they are complete per cop; about 44% of sonicop's recorded cases expect *no* offense, which corpora cannot test. Fuzzing comes last: 147 rbcop issues mention it, many of them obscure syntax below Ruby 3.3.

### Recommended design

1. **Record by running.** Load a hook into RuboCop's own suite at `v1.93.0`. Capture source, file name, cop, config and target version at `expect_offense`, `expect_no_offenses`, and the lower-level investigate helpers. By reading specs instead of running them, sonicop missed 54 of 609 cops. The published gem has no `spec/` directory, so this needs a git checkout.
2. **Take expectations from RuboCop's output**, never from the annotation and never from ours. Compare full records as multisets: cop, start, end, message, severity, correctable.
3. **Commit the recordings**, so `cargo test` needs no Ruby. Re-record in CI and fail on a diff ([#728]).
4. **Keep a known-differences file** with a reason per entry. Fail on unlisted differences *and* on stale entries.
5. **Then corpora** (pinned public repositories, all cops on), **then variants and matrices**, then fuzzing.
6. **Test the harness.** It must fail on a missing binary, an empty report, or a cop that never fired. rbcop's gate once reported a match with no binary present ([#163]), passed on an empty reference ([#725]) and skipped three-part cop names ([#724]). Count a silent cop as *unexercised*, not as matching.
7. **Gate performance on instruction counts.** visualitypl/rustocop fails CI at 2%. Wall time is too noisy.

**Recording traps** from sonicop, where 54 of the first 65 failures were the harness's own: keep the example's file name (`.gemspec` matters), write `Enabled: true` explicitly, keep symbols as symbols in config, and disable newline translation.

**Licence.** RuboCop is MIT, so its spec sources may be redistributed. Ship its notice ("Copyright (c) 2012-26 Bozhidar Batsov" and the full MIT text) beside the fixtures, and say they derive from RuboCop 1.93.0. Do the same for a copied `default.yml` and for each plugin.

## 8. Porting workflow

**What made ports cheap:** one file per cop, recorded fixtures before the port, a tool that prints the parser-shaped tree, shared helpers named after RuboCop's, and a written list of traps (`rbcop:docs/porting-cops.md`; read it before porting).

**What produced wrong cops.** nitrocop classified 22 of its bugs: 36% tree shape, 36% logic, 27% config. A parser-shaped tree removes much of the first group, and recording the real config exposes the last. Recurring causes: comparing nodes by text instead of structure ([#604], [#616]), missing `numblock`/`itblock` forms ([#255], [#428]), missing `csend`, and Unicode against ASCII whitespace ([#279]). When RuboCop crashes on a file, the right answer is *no offense*.

**Hardest cops** by rbcop line count: `Style/RedundantFormat` 1,052, `Style/MethodCallWithArgsParentheses` 907, `Lint/DuplicateMethods` 899, `Layout/LineLength` 867, `Style/RedundantParentheses` 836, `Style/ConditionalAssignment` 710. Most of the bulk is autocorrect. `Lint/Syntax` leads by issue count, with 40 titles.

**Matchers.** RuboCop's cops contain 553 `def_node_matcher`/`def_node_search` lines in 282 files. rbcop translated each by hand. Support NodePattern directly, compiled at build time for built-ins and at load time for plugins: it speeds up porting and is the syntax cop authors already know.

### Order

Weights come from 2,218 discourse and mastodon files with every cop on. Of 83,758 core offenses, 24,894 come from the 394 default-on cops, and **20 cops account for 86% of those**.

**Caveat:** these projects already enforce many cops, so 242 default-on cops never fired, including most of Layout's spacing rules. Use the weights to order work, not to skip any.

**Helpers first, one owner:** source and tokens, parser-shaped index, NodePattern, config access (`ConfigurableEnforcedStyle`, used by 78 default-on cops; `AllowedMethods`, 18; `AllowedPattern`, 17), `RangeHelp` (134), comments, then `Alignment` (36) and `VariableForce` (6, but large).

**Then parallel batches.** Each lane owns its helper and its cops, so lanes don't collide. Each default-on cop is counted once.

| # | Batch | Cops | Offenses | Notes |
|---|---|---|---|---|
| 1 | String and percent literals | 16 | 6,929 | `Style/StringLiterals` alone is 6,106 |
| 2 | Trailing commas | 3 | 3,518 | 52 lines of Ruby plus one mixin; a good API proof |
| 3 | Metrics | 9 | 4,737 | code length, complexity, parameter lists |
| 4 | Alignment and indentation | 38 | 2,322 | depends on the `Alignment` helper |
| 5 | Documentation, line length, allowed names | 20 | 3,432 | includes `Style/Documentation`, `Layout/LineLength` |
| 6 | Modifiers and guard clauses | 4 | 809 | needs the line-length helper |
| 7 | Enforced-style cops | 43 | 1,186 | independent of each other; split freely |
| 8 | `RangeHelp`-only cops | 75 | 698 | split by department |
| 9 | Spacing, blank lines, heredocs | 20 | 72 | fire rarely here, but often on unformatted code |
| 10 | Variable analysis | 6 | 133 | one person, one helper |
| 11 | No shared helper | 110 | 499 | ideal for many small lanes |
| 12 | Rescue, comments, reparse, other | 50 | 559 | includes the hard `Style/ConditionalAssignment` |

Start with batch 2 end to end, to test the API and harness before scaling. Batches 1 to 5 then cover 84% of default-on offenses with 86 cops.

## 9. Parser differences

RuboCop runs cops on the parser gem's tree. For targets 3.3 and up that tree is *translated from Prism*; below 3.3 the old parser really runs.

| Source | RuboCop's tree | Raw Prism |
|---|---|---|
| `foo { }` | `block` is the parent of `send` | block is a child of the call |
| `foo { _1 }`, `foo { it }` | `numblock`, `itblock` | block with special parameters |
| `foo&.bar` | `csend`, not `send` | call with a flag |
| `/re/ =~ x` | `match_with_lvasgn` | match-write or call |
| `a.b += 1`, `a[0] \|\|= 1` | `op_asgn` around a `send` | dedicated write nodes ([#868]) |
| `(x)` | `begin` | parentheses node |
| `rescue`/`ensure` in a body | nested nodes | fields of one `BeginNode` |
| `A::B` | nested `const` | constant path |
| `- 1` | may fold into the integer | call ([#44], [#125]) |
| multi-line string, heredoc | `dstr` with one `str` per line | fewer parts |
| top level | parent is `nil` | `ProgramNode`, `StatementsNode` |

**Below 3.3, aim for valid code only.** At least 123 rbcop issue titles concern older targets, mostly *which syntax error* the parser gem reports. rbcop spends 3,500 lines on it and sonicop ported the parser's tables. Prism's oldest grammar is 3.3, so parse older targets with that, and add checks only for newer syntax that real projects might use by mistake. List the rest as a known difference.

## 10. Plugin APIs

| Project | State |
|---|---|
| rbcop | Works: a Rust crate exporting `Plugin { name, version, default_yml, cops }`, compiled into the author's own binary (`docs/custom-cops.md`) |
| nitrocop | A design for Lua cops in the repository. Not implemented: no Lua dependency or code |
| sonicop | Loads Ruby extensions to register names and config, but does not run their cops |
| visualitypl/rustocop | None |

**Works in rbcop:** the same trait as built-ins, a `default.yml`, and full support for directives, `--only` and the cache. The `expect_offense` test helper mirrors RuboCop's. One project ported 12 cops and went from 89 s to 1.6 s over 5,199 files (reported).

**Awkward for an outside author**

- They must build and distribute a binary for every platform, then point editors and hooks at it.
- The crate version is pinned exactly, and raw Prism types leak through.
- Node kinds are numeric constants, and there is no pattern matcher.
- Plugins cannot add a cop to an existing department ([#1006]).

**Nobody has shipped custom cops without a compiled binary.** That is rustycop's opening and its least proven part, so prototype it early. Whatever the format, a cop needs: declared kinds and method names, the parser-shaped tree, NodePattern, its config, typed per-file state, an offense with an optional correction, and declared external dependencies. Most custom cops should need only a pattern and a message.

## Decisions for rustycop

Ordered by how expensive each is to change later.

1. **Cops see our own parser-shaped tree, never `ruby_prism` types.** rbcop's several partial views are now "a rewrite" to unify.
2. **The tree is a flat per-file index with parents, children and kinds.** 286 RuboCop cop files look at parents; sonicop spent 84% of CPU without one.
3. **Cops are immutable; the engine owns typed per-file state and shared lazy facts.** rbcop [#401]; nitrocop's warning about races.
4. **Byte offsets inside, characters only when reporting, one `Source` type for CRLF, BOM and `__END__`.** [#493], [#505], [#521]; two sonicop panics.
5. **Dispatch by kind and method name, with enter and leave hooks, in registry order.** 205 cop files restrict by name; [#776] added it late.
6. **An offense carries an optional lazy correction, and the engine removes duplicates.** Order decides the winner; autocorrect follows lint.
7. **Cops, departments and defaults are runtime data, including cops we can't run.** `-A` deleted valid directives: [#392], [#905], [#839].
8. **NodePattern is part of the plugin API.** 553 matcher lines in 282 RuboCop files; rbcop translated them by hand.
9. **Cops declare dependencies beyond their own file.** [#1001], project-index cops, `db/schema.rb`.
10. **Use released `ruby-prism` 2.3.0, unforked, with `partial_script`, pinned with the gem.** Options and tokens verified on the stock crate.
11. **Parse targets below 3.3 with the 3.3 grammar and declare the syntax-error differences.** At least 123 rbcop issue titles.
12. **Port RuboCop's config loading closely, on a libyaml-compatible YAML 1.1 parser.** About 114 of rbcop's 546 issues.
13. **Resolve each config once, and match each Include/Exclude list once per file.** It cost rbcop 9-16% of CPU.
14. **Read gem versions from the lockfile.** Plain `ruby` lookup picked the wrong plugin in our run.
15. **Fallback keys include checksums of enabled cops only, in one cache record per file.** [#1001], [#1000].
16. **Gate: an unchanged second run inspects zero files in Ruby.** 50 s of CPU against RuboCop's 7 s, with identical output.
17. **Run the project's version when it patches a built-in cop.** [#801], [#819].
18. **Fixtures are recorded by executing RuboCop's specs, never hand-written, with a known-differences file that fails when stale.** sonicop missed 54 cops by reading them.
19. **The harness proves it can fail, and instruction counts gate performance.** [#163], [#724], [#725].
20. **Build helpers first, prove the API on the trailing-comma cops, then port by helper batch.** Batches 1 to 5 cover 84% of default-on offenses.

[#13]: https://github.com/costajohnt/rbcop/issues/13
[#44]: https://github.com/costajohnt/rbcop/issues/44
[#125]: https://github.com/costajohnt/rbcop/issues/125
[#163]: https://github.com/costajohnt/rbcop/issues/163
[#171]: https://github.com/costajohnt/rbcop/issues/171
[#255]: https://github.com/costajohnt/rbcop/issues/255
[#279]: https://github.com/costajohnt/rbcop/issues/279
[#294]: https://github.com/costajohnt/rbcop/issues/294
[#324]: https://github.com/costajohnt/rbcop/issues/324
[#392]: https://github.com/costajohnt/rbcop/issues/392
[#401]: https://github.com/costajohnt/rbcop/issues/401
[#414]: https://github.com/costajohnt/rbcop/issues/414
[#418]: https://github.com/costajohnt/rbcop/issues/418
[#428]: https://github.com/costajohnt/rbcop/issues/428
[#431]: https://github.com/costajohnt/rbcop/issues/431
[#490]: https://github.com/costajohnt/rbcop/issues/490
[#493]: https://github.com/costajohnt/rbcop/issues/493
[#505]: https://github.com/costajohnt/rbcop/issues/505
[#516]: https://github.com/costajohnt/rbcop/issues/516
[#521]: https://github.com/costajohnt/rbcop/issues/521
[#574]: https://github.com/costajohnt/rbcop/issues/574
[#604]: https://github.com/costajohnt/rbcop/issues/604
[#616]: https://github.com/costajohnt/rbcop/issues/616
[#724]: https://github.com/costajohnt/rbcop/issues/724
[#725]: https://github.com/costajohnt/rbcop/issues/725
[#728]: https://github.com/costajohnt/rbcop/issues/728
[#771]: https://github.com/costajohnt/rbcop/issues/771
[#776]: https://github.com/costajohnt/rbcop/issues/776
[#777]: https://github.com/costajohnt/rbcop/issues/777
[#778]: https://github.com/costajohnt/rbcop/issues/778
[#801]: https://github.com/costajohnt/rbcop/issues/801
[#805]: https://github.com/costajohnt/rbcop/issues/805
[#809]: https://github.com/costajohnt/rbcop/issues/809
[#811]: https://github.com/costajohnt/rbcop/issues/811
[#812]: https://github.com/costajohnt/rbcop/issues/812
[#819]: https://github.com/costajohnt/rbcop/issues/819
[#831]: https://github.com/costajohnt/rbcop/issues/831
[#839]: https://github.com/costajohnt/rbcop/issues/839
[#858]: https://github.com/costajohnt/rbcop/issues/858
[#868]: https://github.com/costajohnt/rbcop/issues/868
[#885]: https://github.com/costajohnt/rbcop/issues/885
[#905]: https://github.com/costajohnt/rbcop/issues/905
[#950]: https://github.com/costajohnt/rbcop/issues/950
[#1000]: https://github.com/costajohnt/rbcop/issues/1000
[#1001]: https://github.com/costajohnt/rbcop/issues/1001
[#1006]: https://github.com/costajohnt/rbcop/issues/1006
