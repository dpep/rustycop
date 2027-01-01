# Custom cops: what a plugin API must support

Question: how many real in-house cops can run without Ruby, and how many without writing Rust?

## Answer

148 cops read, from seven projects.

| Tier | Cops | Share |
|---|--:|--:|
| A. pattern only | 70 | 47% |
| B. pattern plus data conditions | 44 | 30% |
| **A+B: no Rust needed** | **114** | **77%** |
| C. real logic over the AST | 24 | 16% |
| D. outside world or Ruby | 10 | 7% |

- **With autocorrect, 111 (75%).** Three of the A/B cops have a fix that needs logic.
- **Range on judgement calls: 68% to 84%.** 14 A/B cops could be argued down, and 11 C/D cops argued up.
- **77% of cops is not 77% of projects.** Only one of the seven projects (mastodon, with one cop) is entirely A/B. The other six still need Rust or Ruby for at least one cop.
- **No cop needs Ruby in principle.** All 10 in D could be rewritten given file access, a clock, or a constant copied out of a gem.

Recommendation: build the declarative tier, with Rust plugins and RuboCop fallback for the rest. Don't build a scripting tier.

## How the sample was chosen

| Project | Commit or version | Cops | Rule |
|---|---|--:|---|
| rubocop-discourse | 4.6.0 | 31 | all |
| mastodon | corpus copy | 1 | all (`lib/linter/rubocop_middle_dot.rb`) |
| chatwoot | `1c3094e9` | 4 | all |
| openproject | `cb866a97` | 1 | all |
| zammad | `2b9796a2` | 36 | all |
| canvas-lms | `1c9f0bb8` | 37 | all |
| gitlab | `a6380c03` | 38 of 300 | paths sorted, every 8th starting from the first |

A path search of rails, forem and whitehall found no in-repo cop files. Homebrew has many, but they sit on its own `FormulaCop` base class, so they were left out as unrepresentative.

Limits:

- Three projects supply 70% of the cops. Another project could look different.
- GitLab is a sample. Its A+B share is 30 of 38 (79%), with a 95% interval of 64% to 89%.
- One person assigned the tiers.

## Tier definitions

- **A.** One or more NodePatterns on the visited node. Messages are fixed or interpolate captures. The offense is on the node, a capture, or a named part such as the selector. Negation, parent checks (`^`) and "contains" (`` ` ``) count as pattern, because NodePattern has them.
- **B.** A, plus conditions from a closed vocabulary that a config file can state.
- **C.** Needs loops, recursion, state across nodes, or computed text or layout.
- **D.** Reads other files, a clock, a gem's constants, or patches RuboCop.

Tiers describe what the cop does, not how it was written. A cop that hand-codes `node.method_name == :rand` is A.

| Project | A | B | C | D | Total |
|---|--:|--:|--:|--:|--:|
| discourse | 19 | 6 | 4 | 2 | 31 |
| mastodon | 0 | 1 | 0 | 0 | 1 |
| chatwoot | 2 | 1 | 1 | 0 | 4 |
| openproject | 0 | 0 | 0 | 1 | 1 |
| zammad | 18 | 11 | 5 | 2 | 36 |
| canvas | 14 | 12 | 9 | 2 | 37 |
| gitlab (sample) | 17 | 13 | 5 | 3 | 38 |
| **All** | **70** | **44** | **24** | **10** | **148** |

## How the A/B claims were checked

I wrote all 114 A/B cops as rules: 145 NodePatterns plus conditions, run by a 60-line interpreter on rubocop-ast 1.54.0.

- Every rule passes at least one offending and one clean snippet, apart from one file-name rule that is checked by path. That is 336 checks.
- For the 25 discourse A/B cops I also ran the original next to the rule, on 815 sources: the snippets plus an even sample of discourse files. Offense counts matched on every source: 167 and 167.
- For the other projects I read the originals and did not execute them, so equivalence there is by reading. Some long name lists were shortened in the test rules.
- Messages, exact offense ranges and fixes were not tested.

The rules and scripts are in scratch at `customcops/mine`. They are not reproduced here because zammad and canvas are AGPL, and translated rules may count as derived work. **Don't copy them into this repo as examples or fixtures without checking that.**

## Autocorrect

| | A | B | C | D |
|---|--:|--:|--:|--:|
| Template fix (replace or insert text built from captures) | 9 | 7 | 3 | 2 |
| Fix needs logic | 1 | 2 | 4 | 1 |
| Declares autocorrect, supplies no fix | 1 | 0 | 0 | 0 |
| Dead code: old `autocorrect` method, never called | 4 | 0 | 1 | 0 |
| No fix | 55 | 35 | 16 | 7 |

Only 29 of 148 cops have a working fix. Template fixes need:

- replace, or insert before or after, aimed at the node, its parent, a capture, or a named part (`selector`, `name`)
- several edits in one fix
- `{capture}` source interpolation
- a small text substitution or a joined argument list (4 cops)

The dead ones define `autocorrect(node)` on `Base` without `extend AutoCorrector`. RuboCop 1.93 never calls that method, and a port must not "fix" it.

## The condition vocabulary for B

Ranked greedily: each row is the next condition that finishes the most cops.

| # | Condition | Cops using it | Newly unlocked | A+B total |
|--:|---|--:|--:|--:|
| | patterns alone | | | 70 |
| 1 | `within` / `not_within`: an ancestor matches a pattern; plus `nearest` of a kind | 18 | 12 | 82 |
| 2 | `path` / `not_path`, including file-level rules | 12 | 8 | 90 |
| 3 | `file_has` / `file_lacks`: a pattern matches elsewhere in the file | 6 | 6 | 96 |
| 4 | `namespace`: qualified enclosing class or module | 5 | 4 | 100 |
| 5 | `source`: regex on a capture's source text | 4 | 4 | 104 |
| 6 | file timestamp at or after N | 4 | 3 | 107 |
| 7 | text transforms in messages (regex group, strip, downcase) | 3 | 3 | 110 |
| 8 | config values (`cop_config` list or number) | 2 | 2 | 112 |
| 9 | comment text as a hook | 1 | 1 | 113 |
| 10 | a second pattern on the same node, sharing captures | 1 | 1 | 114 |

**The curve flattens after the third.** Ancestors, paths and file facts take the total from 70 to 96 (65% of all cops). The next three add 11, and the last four add 7. Two of the later ones are still worth having early: `source` is trivial to build, and config values are what let other teams reuse a rule.

`within` and `file_has` must share captures with the main pattern. Three cops need it, for example "a setter on this block's own argument". Without that they fall to C.

Each rule also needs its own severity: 34 of canvas's 37 cop files set one on `add_offense`.

## Which NodePattern features matter

| Feature | Sample (95 cops with patterns) | All of GitLab (214) |
|---|--:|--:|
| `...` | 70 | 169 |
| predicates, nearly all `nil?` | 59 | 160 |
| captures `$` | 38 | 99 |
| unions `{}` | 38 | 91 |
| `def_node_search` | 15 | 33 |
| any order `<>` | 12 | 35 |
| `#method` calls | 5 | 18 |
| repetition | 4 | 12 |
| parameters and constants | 4 | 14 |
| descend `` ` `` | 3 | 18 |
| negation `!` | 3 | 8 |
| unification `_x` | 2 | 13 |
| regex literals | 2 | 6 |
| parent `^` | 2 | 2 |
| `$...` | 1 | 20 |

53 sampled cops use no pattern at all. They test `method_name` by hand.

Unusual forms that appear in real cops:

- a type written as a symbol, `(:sym :enqueue)`
- `|` inside unions, and `(...)?`
- patterns built by string code (3 sampled cops)

Two limits I hit writing the rules:

- A name unified inside `<>` does not backtrack, so "one of the parameters is the receiver" needs condition 10.
- `$stdout` can't be written as a literal, and needs a regex.

Hooks: `on_send` is in 101 of 148 cops, then `on_class` 18, `on_block` 17, `on_csend` 11, `on_def` 10 and `on_defs` 9. Six hook `on_new_investigation`, and two run at the end of a file.

## Compiling the Ruby cop automatically

I wrote a static recogniser that parses a cop with Prism and refuses anything outside a whitelist. It shows what a compiler could accept. **It does not generate code, so treat these as upper bounds.**

- **L1:** literal patterns; handlers made of guards, boolean logic, simple node accessors, `add_offense`, and inlined private helpers.
- **L2:** L1 plus path functions, `each_ancestor` and other one-block searches, `cop_config`, and helper modules in the same repo.

| Set | L1 | L2 |
|---|--:|--:|
| discourse | 18/31 | 23/31 |
| zammad | 15/36 | 17/36 |
| canvas | 8/37 | 12/37 |
| chatwoot, mastodon, openproject | 2/6 | 2/6 |
| gitlab sample | 16/38 | 21/38 |
| **sample total** | **59/148 (40%)** | **75/148 (51%)** |
| all of GitLab | 124/300 (41%) | 169/300 (56%) |

Of the 75, 59 are tier A and 15 tier B. The other is a C cop, accepted because its searches are single-block.

Counting fixes too, 73 of 148 would compile. Most of them have no fix to compile: where a fix exists, L2 accepts both halves for 11 of 30 cops.

The skeletons:

1. `return unless m?(node); add_offense(node)`, or the same as a trailing `if`
2. several matchers ORed, or `[a, b].none?`
3. `m?(node) do |captures| ... add_offense(node, message: format(...)) end`
4. `NAMES.include?(node.method_name)` or `node.method_name == :x`, with no matcher
5. a guard on path, ancestor or `node.parent`, then 1 to 4

What blocks the rest:

- **Instance state**, mostly canvas's `@current_def` and `@tags` mixins.
- **`each` loops**, often only a walk that `within` would replace.
- **Ad hoc Ruby string and array methods.**

### Against hand-written rules

| | Auto-compile | YAML with NodePattern | rwr style (`$R.foo(*$A)`) |
|---|---|---|---|
| Share of the sample | up to 51% | 77% | not measured |
| Author's work | none | rewrite once | rewrite once, new notation |
| Existing patterns | reused | pasted in | retranslated |
| Specs | keep running on the Ruby file | need a fixture format | need a fixture format |
| Main risk | silent mismatch | two copies drift | different matching rules |

On rwr 0.8.0, its patterns read better but differ from `send` patterns in ways a migration would trip over:

- `$R.rand(*_)` misses a bare `rand(3)`, and `rand(*_)` misses `Kernel.rand`. NodePattern's `(send _ :rand ...)` takes both. 42 of the 114 rules use that any-or-no-receiver form, so each would need two rwr patterns.
- `describe(*_, type: :system)` does not match a call that has a block. A `send` pattern does.

**Use NodePattern in YAML first.** It covers more cops, and pasting the existing pattern is most of the migration. Auto-compile is worth building second, on the same rule engine: it should emit the YAML for a person to review, not run invisibly. The rwr style could come later as extra syntax.

## Shape differences a native matcher must translate

Node types in the sampled patterns, by number of cops: `send` 86, `nil?` 59, `const` 44, `sym` 30, `pair` 19, `block` 15, `hash` 12, `str` 8, `args` 6, `class` 6, `begin` 5, `arg` 4. So this is a short list, checked by printing both trees:

| Source | rubocop-ast | Prism |
|---|---|---|
| `f { }` | `block` wraps the `send` | the block is a child of `CallNode` |
| `f { _1 }`, `f { it }` | `numblock`, `itblock` | the same `BlockNode`, different parameters |
| `-> { }` | `(block (send nil :lambda) ...)` | `LambdaNode` |
| `a&.b` | `csend` | `CallNode` with a flag |
| `f(x: 1)` and `f({x: 1})` | both `(hash (pair ...))` | `KeywordHashNode` and `HashNode` |
| `f(&b)` | `block_pass` as the last argument | the call's `block` field |
| arguments | flat children of the `send` | wrapped in `ArgumentsNode` |
| `X`, `::X`, `A::X` | `const` with `nil`, `cbase` or a parent | `ConstantReadNode` or `ConstantPathNode` |
| `A::B = 1`, `a ∣∣= 1` | `casgn`, `or_asgn` | one class per target and operator |
| `(a)`; a multi-statement body; `#{}` | `begin` in all three | `ParenthesesNode`, `StatementsNode`, `EmbeddedStatementsNode` |
| a one-statement body | the bare statement | still a `StatementsNode` |
| `unless a` | `if` with branches swapped | `UnlessNode` |
| `def self.x` | `defs` | `DefNode` with a receiver |
| `"a" "b"` | `dstr` | `InterpolatedStringNode` |
| `__FILE__` | `str` | `SourceFileNode` |

Three consequences:

- **Parents change most.** `^` and `within` must walk the rubocop-ast tree: a call's parent is its `block`, and a lone statement's parent is the `def`.
- **Quirks must be kept.** `(send ...)` never matches `a&.b`, even when the cop aliases `on_csend`. `on_block` does not fire for `_1` or `it` blocks.
- **Predicates are API too.** The rules needed `root?` and `unless?` as well as `nil?`.

## Tier C and D: what API they need

| Need | Cops (some need several) |
|---|---|
| State over a class or file, some reporting at the end | 11 C, 1 D |
| Custom walk: loops or recursion over typed nodes | 11 C |
| Siblings, blank lines, comments and line text | 5 C, 1 D |
| Building or classifying text, sorting | 7 C |
| Other files: exists, glob, YAML, parse another source | 6 D |
| Clock | 1 D |
| A gem's constants | 2 D |
| Exempting a built-in cop | 1 D |

The first four are ordinary Rust on a typed AST with parent and sibling access, per-file state, and an end-of-file hook. Two needs are easy to miss:

- **Declared inputs.** Four sampled cops, and 14 of GitLab's 300, define `external_dependency_checksum` so the cache notices changes in other files. The API should take file access through a handle that records what was read.
- **Exemptions on built-in cops.** "Ignore matches of this pattern" in config would replace canvas's monkeypatch.

### Is a scripting tier justified?

**No.** 34 of 148 cops (23%) need code. In the six projects that have any, that is 1, 1, 6, 7 and 11 cops, plus 8 of the 38 sampled from GitLab (so roughly 30 to 110 of its 300). Most teams would port about ten cops once.

A scripting tier adds a second AST API to keep stable, a sandbox, and probably a speed cost on every visited node (not measured). It would still not serve D without file access.

What to do instead:

1. Ship the declarative tier with conditions 1 to 8.
2. Ship the Rust API that the built-in cops use, and run everything else through RuboCop.
3. Say in the output which cops caused the fallback. One unported cop keeps Ruby in the run, and users need to see which.

Revisit if teams with C cops refuse to build Rust. Then compile the same Rust API to wasm rather than embedding a new language.

## Borderline cases

**Argued down, A to B or C (4):** `no_dynamic_gsub_replacement` (recursion capped at depth 2), `forbid_default_scope` (regex over a printed tree, reread as a pattern), `strand_downstream_jobs`, `leading_trailing_whitespace` (joins string pieces).

**Argued down, B to C (10):** `no_net_http_settings_in_start_block`, `role_check_in_rule`, `predeploy`, `workflow_state_enum` (all turned inside out from a body walk), `polymorphic_associations`, `remove_column`, `ensure_spec_extension`, `parameter_values_proc`, `authorize_types`, `histogram_with_large_table`.

**Argued up, C to B (7):** `no_iteration_over_rspec_definitions`, `detect_translatable_string`, `no_high_cardinality_statsd_tags`, `add_foreign_key`, `set_replica_identity_in_separate_transaction`, `change_column_null`, `rename_table`.

**Argued up, D to A or B (4):** `no_skip_without_ticket` and `http_v2` (copy the constant out of the gem), `concat_array_literals` (an exemption rule), `add_preview_for_view_component` (one "sibling file exists" condition).

## Per-cop table

- **Patterns:** count, then features used. `...` is omitted. `pred?` is mostly `nil?`.
- **Conditions:** W within or nearest, P path, F file fact, N namespace, S source regex, T timestamp, X text transform, G config, C comment hook, V second pattern.
- **Edge:** the tier it could be argued into.
- **Auto:** whether the static recogniser accepts the detection half.

| # | Cop | Hooks | Patterns and features | Logic and context beyond the pattern | Fix | Tier | Conditions or need | Edge | Auto |
|--:|---|---|---|---|---|---|---|---|---|
| 1 | discourse: fabricator_shorthand | block | 2 `$` `pred?` `_x` | two matchers; compares two captures (`!_x`); reads a capture's source | template | A |  |  | L1 |
| 2 | discourse: no_add_reference_active_record_migrations | send | 4 `pred?` | four matchers ORed |  | A |  |  | L1 |
| 3 | discourse: no_chdir | send | 2 `pred?` | two matchers ORed |  | A |  |  | L1 |
| 4 | discourse: no_direct_multisite_manipulation | send | 1 `pred?` | one matcher |  | A |  |  | L1 |
| 5 | discourse: no_dynamic_gsub_replacement | send csend | 0 | receiver present, arity 2, argument type list; static-dstr check is recursive, written to depth 2 |  | A |  | A ? | no |
| 6 | discourse: no_iteration_over_rspec_definitions | send | 2 `#fn` `{}` | nearest ancestor among five kinds, rubocop-rspec language config, enumerator-method predicate |  | C |  | B ? | no |
| 7 | discourse: no_json_parse_response | send | 1 `{}` `pred?` | one matcher | dead code | A |  |  | L1 |
| 8 | discourse: no_mixing_multisite_and_standard_specs | block | 2 `{}` `pred?` | remembers the first top-level `describe` in the file and compares later ones |  | C |  |  | no |
| 9 | discourse: no_mocking_jobs | send | 2 `pred?` | two matchers ORed |  | A |  |  | L1 |
| 10 | discourse: no_net_http_settings_in_start_block | block | 1 `{}` `$` | walks the block body for setters on the block's own argument; message strips `=`. Inverted: setter inside a matching block, sharing a capture |  | B | W X | C ? | L1 |
| 11 | discourse: no_nokogiri_html_fragment | send | 1 `pred?` | one matcher |  | A |  |  | L1 |
| 12 | discourse: no_reset_column_information_in_migrations | send | 0 | method name only |  | A |  |  | L1 |
| 13 | discourse: no_system_spec_metadata | send | 3 `{}` `pred?` | picks the offending pairs from trailing hash; fix rebuilds the hash text | logic | A |  |  | L2 |
| 14 | discourse: no_time_new_without_args | send | 1 `pred?` | one matcher | dead code | A |  |  | L1 |
| 15 | discourse: no_tls_verification_bypass | const pair send csend | 4 `{}` `pred?` | three node kinds; parent is not a comparison |  | A |  |  | L1 |
| 16 | discourse: no_unsandboxed_pdf_reader | send csend | 1 `{}` `pred?` | one matcher |  | A |  |  | L1 |
| 17 | discourse: no_uri_escape_encode | send | 4 `pred?` | four matchers ORed |  | A |  |  | L1 |
| 18 | discourse: only_top_level_multisite_specs | block | 1 `{}` `pred?` | not at top level: parent and `root?` |  | A |  |  | L1 |
| 19 | discourse: plugins/call_requires_plugin | class | 1 `{}` `<>` `pred?` | finds the superclass's file on disk, parses it and runs itself on it |  | D | files |  | no |
| 20 | discourse: plugins/namespace_constants | casgn | 0 | no class/module ancestor |  | B | W |  | L2 |
| 21 | discourse: plugins/namespace_methods | def | 0 | no class/module ancestor |  | B | W |  | L2 |
| 22 | discourse: plugins/no_monkey_patching | send class | 2 `{}` `/re/` | file is `plugin.rb`; four messages |  | B | P |  | L2 |
| 23 | discourse: plugins/use_plugin_instance_on | send | 1 `pred?` | file is `plugin.rb` picks the message |  | B | P |  | L2 |
| 24 | discourse: plugins/use_require_relative | send | 1 `pred?` | one matcher |  | A |  |  | L1 |
| 25 | discourse: request_spec_structure | block numblock itblock | 3 `$` `#fn` `/re/` `*+?` `{}` | spec path must mirror a controller file that exists; cache checksum over a glob |  | D | files |  | no |
| 26 | discourse: services/empty_lines_around_blocks | class block | 2 `{}` `<>` `pred?` | file fact plus sibling and blank-line arithmetic; keeps corrected nodes between offenses | logic | C |  |  | no |
| 27 | discourse: services/group_keywords | class send | 1 `{}` `<>` `pred?` | file fact, right sibling, blank line between, ancestor chain of three kinds | logic | C |  |  | no |
| 28 | discourse: services/mutable_attribute_default | class send | 3 `{}` `<>` `pred?` `$` | class including `Service::Base` seen in the file; reads a capture's source | template | B | F |  | no |
| 29 | discourse: time_eq_matcher | send | 1 `pred?` `#fn` | symbol suffix and non-nil helpers, both writable in the pattern | dead code | A |  |  | L1 |
| 30 | discourse: use_safe_http_client | const send csend | 5 `{}` `pred?` | parent check; several shapes ORed |  | A |  |  | L1 |
| 31 | discourse: use_safe_zip_reader | send csend | 3 `{}` `pred?` `<>` `$` | any argument is a hash with `create: true`, negated |  | A |  |  | L1 |
| 32 | mastodon: rubocop_middle_dot | str | 0 | string is a quoted literal (not heredoc or word array); fix is a text substitution | template+text | B | S |  | no |
| 33 | chatwoot: attachment_download | send | 1 | one matcher; reported on the selector |  | A |  |  | L1 |
| 34 | chatwoot: custom_cop_location | send | 0 | any call whose source contains a string, outside one directory |  | B | S P |  | no |
| 35 | chatwoot: one_class_per_file | new_investigation | 0 | every class after the first, with name, superclass and ancestor exemptions |  | C |  |  | no |
| 36 | chatwoot: use_from_email | send | 1 | one matcher |  | A |  |  | L1 |
| 37 | openproject: add_preview_for_view_component | class | 0 | `File.exist?` on a path derived from the source path |  | D | files | B ? | no |
| 38 | zammad: active_record_reorder | send | 3 `$` | parent and grandparent checks | template | A |  |  | L1 |
| 39 | zammad: correct_migration_timestamp | new_investigation | 0 | file-level hook; path and basename regexes only |  | B | P |  | no |
| 40 | zammad: detect_translatable_string | str regexp send | 0 | ignored regions, sibling position, word count, seven source-text tests | template | C |  | B ? | no |
| 41 | zammad: enforce_in_modal | send | 0 | method name plus string prefix |  | A |  |  | no |
| 42 | zammad: ensures_time_zone_at_spec_top_level | send | 3 `$` `<>` | some ancestor matches a system-spec block |  | B | W |  | no |
| 43 | zammad: exists_condition | if while while_post until until_post | 1 `{}` `$` | recurses through `and`/`or`/`!`/parens in five kinds of condition | dead code | C |  |  | no |
| 44 | zammad: exists_date_time_precision | send | 6 `{}` `$` `<>` `%/CONST` | finds the block that binds the receiver, then four optional-argument fixes | logic | C |  |  | L2 |
| 45 | zammad: exists_db_strategy | send | 4 `$` `{}` `<>` | no ancestor matches |  | B | W |  | no |
| 46 | zammad: exists_reset_column_information | send investigatiend | 3 `$` | joins column changes against later calls at end of file; inflects table to class name |  | C |  |  | no |
| 47 | zammad: faker_unique | send | 1 `$` | one matcher plus a name test | template | A |  |  | L1 |
| 48 | zammad: forbid_calling_service_directly | send | 0 | receiver source prefix; parent is `.execute` |  | B | S |  | L1 |
| 49 | zammad: forbid_def_send | defs def | 0 | `def` and `self.` def by name |  | A |  |  | L1 |
| 50 | zammad: forbid_default_scope | block | 1 `$` | regex over the printed s-expression; means "no other receiverless call inside" |  | A |  | A ? | no |
| 51 | zammad: forbid_loofah_document | send | 1 `{}` `pred?` | one matcher |  | A |  |  | L1 |
| 52 | zammad: forbid_loofah_fragment | send | 1 `{}` `pred?` | one matcher |  | A |  |  | L1 |
| 53 | zammad: forbid_rand | send | 0 | method name only |  | A |  |  | L1 |
| 54 | zammad: forbid_redis_client | send | 1 `{}` `pred?` | one matcher |  | A |  |  | L1 |
| 55 | zammad: forbid_translatable_marker | send | 0 | method name only |  | A |  |  | L1 |
| 56 | zammad: forbid_unprocessable_entity | const | 1 `{}` `pred?` | one matcher on `const` | template | A |  |  | L1 |
| 57 | zammad: graphql_authorize_allow_public_access | defs def | 0 | qualified namespace prefix; body is or ends in `true` | template | B | N |  | no |
| 58 | zammad: graphql_authorize_disallowed | defs | 0 | qualified namespace prefix; method name |  | B | N |  | no |
| 59 | zammad: graphql_authorize_requires_permission | def defs | 0 | namespace; receiver must be one of the method's parameters | template | B | N V |  | no |
| 60 | zammad: graphql_authorized_requires_enabled_setting | def defs | 0 | namespace; body calls `Setting.get` and nothing else; fix joins one line per setting found | logic | B | N |  | no |
| 61 | zammad: graphql_csrf_skip_verification | defs def | 0 | namespace; body is or ends in `false` | template | B | N |  | no |
| 62 | zammad: graphql_forbid_sensitive_fields | send | 1 `pred?` `$` | symbol contains one of 19 substrings; message interpolates it |  | A |  |  | L1 |
| 63 | zammad: migration_ensure_integer_foreign_key | send | 0 | nearest class is `Migration[>=5.1]`, file timestamp at or after N; two cases | template | B | W T |  | no |
| 64 | zammad: migration_ensure_integer_primary_key | send | 0 | same helper as the foreign-key cop | template | B | W T |  | no |
| 65 | zammad: migration_scheduler_last_run | send | 1 `$` | hash lacks a key |  | A |  |  | L2 |
| 66 | zammad: migration_up_only | class | 0 | collects instance, class and `class << self` methods, modifiers included, and reasons over the set | template | C |  |  | no |
| 67 | zammad: prefer_models_all | send | 1 `$` `{}` `pred?` | one matcher | template | A |  |  | L1 |
| 68 | zammad: prefer_negated_if_over_unless | if | 0 | `unless?` only; declares AutoCorrector but supplies no fix | declared, none | A |  |  | L1 |
| 69 | zammad: qualify_shadowed_model | const | 0 | Ruby constant lookup against files on disk, with inflection | template | D | files |  | no |
| 70 | zammad: timezone_default | str | 0 | exact string under `Setting.get`, reported on the call |  | A |  |  | no |
| 71 | zammad: to_forbid_over_not_to_permit | send | 1 `pred?` `{}` | one matcher; two edits; renames `permit_*` to `forbid_*` | template+text | A |  |  | L1 |
| 72 | zammad: trigger_from_commit_hooks | send | 1 `$` | symbol prefix; fix appends `_commit` | template | A |  |  | L1 |
| 73 | zammad: update_copyright | new_investigation | 0 | today's year; comment text and layout | logic | D | clock |  | no |
| 74 | canvas: datafixup/eager_load | send | 0 | method name only; severity set per offense |  | A |  |  | L1 |
| 75 | canvas: datafixup/strand_downstream_jobs | send | 0 | hash lacks three keys, all keys symbols |  | A |  | A ? | no |
| 76 | canvas: lint/no_file_utils_rm_rf | send | 0 | receiver constant plus name |  | A |  |  | L1 |
| 77 | canvas: lint/no_high_cardinality_statsd_tags | send | 1 `pred?` | nested hash walk; recursion along the receiver chain |  | C |  | B ? | no |
| 78 | canvas: lint/no_sleep | send | 0 | path picks message and severity |  | B | P |  | no |
| 79 | canvas: migration/add_foreign_key | class send | 2 `$` `search` | table not created in the same class (symbol or string), enclosing def, class fact |  | C |  | B ? | no |
| 80 | canvas: migration/add_index | class send block | 8 `pred?` `$` `search` | the same plus nested index options, change_table blocks, report once per class |  | C |  |  | no |
| 81 | canvas: migration/change_column_null | class send | 2 `pred?` `search` | two class facts; second offense goes on the class |  | C |  | B ? | no |
| 82 | canvas: migration/change_column | send | 2 `pred?` | two names |  | A |  |  | L1 |
| 83 | canvas: migration/data_fixup | send | 1 `pred?` | `tag :postdeploy` in file |  | B | F |  | no |
| 84 | canvas: migration/delay | send | 0 | `tag :predeploy` in file picks the message |  | B | F |  | no |
| 85 | canvas: migration/execute | send | 1 `{}` | one matcher |  | A |  |  | L1 |
| 86 | canvas: migration/function_unqualified_table | send | 2 `search` `$` `#fn` | concatenates string pieces across descendants, then matches SQL |  | C |  |  | no |
| 87 | canvas: migration/id_column | send | 3 `pred?` `$` | not inside `down`; name ends in `_id` |  | B | W |  | no |
| 88 | canvas: migration/non_transactional | class send block | 13 `pred?` `$` `search` `^` | 27 statement and option combinations inside and outside `change_table` |  | C |  |  | no |
| 89 | canvas: migration/polymorphic_associations | send | 0 | nearest block is `create_table`/`change_table`; value is not an array of symbols |  | B | W | C ? | no |
| 90 | canvas: migration/predeploy | block send | 7 `pred?` `$` `search` | not inside `down`, tag absent; receiver is the `change_table` block's argument |  | B | W F | C ? | no |
| 91 | canvas: migration/primary_key | send | 0 | `id: false` in trailing hash |  | A |  |  | L2 |
| 92 | canvas: migration/remove_column | send | 0 | inside `up`/`change`; tag picks message and severity |  | B | W F | C ? | no |
| 93 | canvas: migration/rename_table | class send | 2 `pred?` `$` `search` `#fn` | compares new name with one extracted from a `DROP VIEW` elsewhere in the class |  | C |  | B ? | no |
| 94 | canvas: migration/root_account_id | def defs block | 11 `pred?` `$` `search` | decision tree over five options; last-line range; string interpolation |  | C |  |  | no |
| 95 | canvas: migration/set_replica_identity_in_separate_transaction | class send | 1 `search` `$` | table created in the same class (symbol or string) |  | C |  | B ? | no |
| 96 | canvas: migration/workflow_state_enum | def defs block send | 5 `pred?` `search` `$` | enclosing block or def has no matching constraint; not inside `down` |  | B | W | C ? | no |
| 97 | canvas: specs/ensure_spec_extension | send | 0 | not a spec file; `describe` at top level, one wrapping block allowed |  | B | P | C ? | no |
| 98 | canvas: specs/no_before_once_stubs | send | 0 | inside `before(:once)` |  | B | W |  | L2 |
| 99 | canvas: specs/no_disable_implicit_wait | send | 0 | method name only |  | A |  |  | L1 |
| 100 | canvas: specs/no_execute_script | send | 0 | method name only |  | A |  |  | L1 |
| 101 | canvas: specs/no_no_such_element_error | const | 1 | constant path, pattern built by string code |  | A |  |  | no |
| 102 | canvas: specs/no_selenium_web_driver_wait | const | 1 | constant path, pattern built by string code |  | A |  |  | no |
| 103 | canvas: specs/no_skip_without_date | if send hash | 0 | string lacks a date; not directly under `if`; also `skip:` hash pair |  | A |  |  | no |
| 104 | canvas: specs/no_skip_without_ticket | if send hash | 0 | same shape, but the regex comes from the `jira_ref_parser` gem |  | D | gem | A ? | no |
| 105 | canvas: specs/no_strftime | send | 0 | method name only |  | A |  |  | L1 |
| 106 | canvas: specs/no_wait_for_no_such_element | send | 0 | method name only |  | A |  |  | L1 |
| 107 | canvas: specs/prefer_f_over_fj | send | 0 | string lacks any of 32 jQuery selectors | dead code | A |  |  | no |
| 108 | canvas: specs/scope_helper_modules | def | 0 | no module, class or spec-group ancestor |  | B | W |  | L2 |
| 109 | canvas: specs/scope_includes | send | 0 | no module, class, def or spec-group ancestor |  | B | W |  | L2 |
| 110 | canvas: style/concat_array_literals | via super | 0 | prepends an exemption onto a built-in cop |  | D | rubocop | A ? | no |
| 111 | gitlab: active_model_errors_direct_manipulation | send | 4 `{}` | four shapes, 32 method names |  | A |  |  | L1 |
| 112 | gitlab: api/description_failure_response | block numblock itblock | 1 `` ` `` `pred?` | block lacks a descendant |  | A |  |  | L1 |
| 113 | gitlab: api/implicit_response_body | block numblock itblock | 2 `{}` `pred?` `!` `search` | tail expressions through if/case/rescue/ensure, then what ran before them |  | C |  |  | no |
| 114 | gitlab: api/parameter_values_proc | new_investigation lvasgn send csend | 4 `$` `_x` `{}` `pred?` `<>` | local variable assigned a proc earlier in the file |  | B | F | C ? | no |
| 115 | gitlab: avoid_becomes | send | 1 `{}` | one matcher |  | A |  |  | L1 |
| 116 | gitlab: capybara/testid_finders | send | 1 `$` `{}` `%/CONST` | message needs a regex group from a captured string and a name map |  | B | X |  | L1 |
| 117 | gitlab: database/avoid_inheritance_column | send | 1 `search` `!` | descendant search |  | A |  |  | L1 |
| 118 | gitlab: database/jsonb_size_limit | send csend | 2 `pred?` `<>` `$` `$...` `!` | hash option lacks a key |  | A |  |  | L1 |
| 119 | gitlab: destroy_all | send | 1 `{}` | one matcher |  | A |  |  | L1 |
| 120 | gitlab: gettext/leading_trailing_whitespace | send csend | 0 | first one or two arguments; joins static string pieces; strips a namespace |  | A |  | A ? | no |
| 121 | gitlab: gitlab/ai/order_constants | casgn | 2 `$` `pred?` | sorts constant names with a custom order |  | C |  |  | no |
| 122 | gitlab: gitlab/authz/role_check_in_rule | block numblock itblock | 1 `$` | walks the body of a `rule` block; inverted to "call inside a rule block" |  | B | W | C ? | no |
| 123 | gitlab: gitlab/avoid_feature_category_not_owned | send | 2 `pred?` `<>` | three directories, two editions |  | B | P |  | no |
| 124 | gitlab: gitlab/avoid_uploaded_file_from_params | send | 1 `pred?` | one matcher |  | A |  |  | L1 |
| 125 | gitlab: gitlab/direct_stdio | send csend | 1 `{}` `%/CONST` `pred?` | constant lists used as pattern arguments |  | A |  |  | L1 |
| 126 | gitlab: gitlab/event_store_doc_required | class | 0 | YAML sidecar per event, repo's own Ruby helpers, cache checksum |  | D | files |  | no |
| 127 | gitlab: gitlab/http_v2 | send | 1 | method list comes from the `gitlab-http` gem at load time | template+text | D | gem | A ? | no |
| 128 | gitlab: gitlab/lookbook/no_url_param_in_preview | new_investigation | 0 | comment text only |  | B | C |  | no |
| 129 | gitlab: gitlab/omniscient_class_methods | new_investigation def investigatiend defs | 0 | YAML baseline keyed by class, compared both ways at end of file |  | D | files |  | no |
| 130 | gitlab: gitlab/rails/safe_format | send | 1 `^` `%/CONST` | walks outward through `format`/`%` to choose range and arguments; rewrites tag pairs | logic | C |  |  | no |
| 131 | gitlab: gitlab/strong_memoize_attr | block numblock itblock | 2 `$` `pred?` | nearest def takes no arguments, no `self.` def; fix needs exit-point analysis | logic | B | W |  | no |
| 132 | gitlab: graphql/authorize_types | class | 1 `search` `pred?` `*+?` | class and superclass names against a list; class lacks a descendant |  | B | S | C ? | L2 |
| 133 | gitlab: graphql/old_types | send | 1 `pred?` `{}` `$` `*+?` | message chosen by captured constant (five rules) |  | A |  |  | no |
| 134 | gitlab: mcp/use_graphql_query_file | pair | 1 `{}` | one matcher on `pair` |  | A |  |  | L1 |
| 135 | gitlab: migration/add_timestamps | send | 0 | path only |  | B | P |  | L2 |
| 136 | gitlab: migration/click_house_alter_during_mutation | class | 2 `pred?` `$` `{}` | statement order through loops and helper methods; classifies SQL text | template | C |  |  | no |
| 137 | gitlab: migration/migration_record | class | 2 `search` | path and file timestamp; superclass is one of two, searched from the class |  | B | P T |  | L2 |
| 138 | gitlab: migration/prevent_single_statement_with_disable_ddl_transaction | begin | 2 | counts calls in each method |  | C |  |  | no |
| 139 | gitlab: migration/schema_addition_methods_no_post | send | 2 `pred?` | configured cut-off date against file timestamp; not inside `down` |  | B | W T G |  | no |
| 140 | gitlab: performance/active_record_subtransaction_methods | send | 0 | method name list |  | A |  |  | L1 |
| 141 | gitlab: qa/ambiguous_page_object_name | block numblock itblock | 1 | path; message lower-cases the constant's last segment |  | B | P X |  | no |
| 142 | gitlab: rails/strong_params | send | 2 `pred?` | parent checks; fix rewrites the parent's text | template+text | A |  |  | L1 |
| 143 | gitlab: rspec/avoid_wait_for_requests | send csend | 1 `pred?` `$` | two names; message interpolates it |  | A |  |  | L1 |
| 144 | gitlab: rspec/factories_in_migration_specs | send | 1 `search` `{}` `pred?` | descendant search, receiver absent or `FactoryBot` |  | A |  |  | L1 |
| 145 | gitlab: rspec/httparty_basic_auth | send | 1 `<>` `$` | three levels of unordered hash | template | A |  |  | L1 |
| 146 | gitlab: scalability/bulk_perform_with_context | send csend | 1 `*+?` | neither migration nor spec |  | B | P |  | L2 |
| 147 | gitlab: sidekiq/enforce_database_health_signal_deferral | class | 2 `` ` `` `pred?` | class has one descendant, lacks another |  | A |  |  | L1 |
| 148 | gitlab: usage_data/histogram_with_large_table | send | 2 `pred?` `` ` `` `{}` `$` | path; qualified constant is in a configured list |  | B | P G | C ? | L2 |
