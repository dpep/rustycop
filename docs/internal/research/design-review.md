# Design review

**Verdict: build with changes.** The core idea is right: one parser-shaped tree per file, and cops as
subscribers to one scan over it. The `Cop` trait and the offense path are not ready. Seven changes should
land in the skeleton, because every ported cop would otherwise have to be edited later.

Evidence marked *run* was executed for this review; *source* was read in RuboCop 1.93.0; *static* is a
text or syntax count over its cop files, so treat it as approximate. Sketches are in `$SCRATCH/review`.

## The correctable flag

**D3's two claims cannot both hold.** The flag is not a property of a cop. It is the result of running the fix.

What `Cop::Base#add_offense` does, in order (*source*, `cop/base.rb`):

1. Return if this cop already reported this exact range.
2. If a directive covers any line of the range, mark it `disabled`. **The fix block does not run.**
3. Otherwise run the fix block, in every mode. An empty corrector counts as none.
4. Without `-a`, a non-empty corrector gives `uncorrected`, which is correctable. None gives `unsupported`.
   `AutoCorrect: false` also gives `unsupported`.

Consequences:

| Finding | Evidence |
|---|---|
| The flag varies within one cop | 13 of the 351 cops that fired on discourse and mastodon with all cops on (*run*) |
| A per-cop flag would be wrong on real output | 176 of 4,457 offenses in discourse's own config, all `RSpec/ExampleWording` (*run*) |
| Many more can decline | about 98 core files have a fix block with a top-level condition (*static*) |
| `-f json` prints the edits, not only the flag | 45,003 of 96,819 offenses carry a `correction` key; `cmp.py` does not compare it (*run*) |
| Fix blocks change later results | 15 core files call `ignore_node` inside one (*static*) |
| Some cops need the fix to decide whether to report | at least five verify by applying it and reparsing, such as `Style/RedundantParentheses` (*source*) |

Two runs show the third and fifth rows together. In `a ? (b ? (c ? 1 : 2) : 3) : 4`,
`Style/NestedTernaryOperator` reports twice: the first is correctable, the second is not, because the first
fix called `ignore_node`. In nested `if`s, `Style/SoleNestedConditional` marks the inner offense *not*
correctable. Put a `disable` on the outer one and the inner one becomes correctable, because the outer fix
never ran.

Running fixes always is cheap: they run once per offense, and discourse has 4,457 offenses in 11,039 files.

## Blocking changes

### 1. Run the fix when the offense is reported (D3)

Replace D3's text with:

> `cx.offense(at, message)` and `cx.offense_with_fix(at, message, |fixer, cx| ...)`. Reporting does three
> things in order: drop the offense if this cop already reported the same range; mark it suppressed if a
> directive covers any of its lines; otherwise run the fix at once, in every mode. `correctable` is true when
> the fix produced an edit and the cop's `AutoCorrect` is not disabled. No cop declares it. A cop is ported
> together with its fix. What comes later is *applying* fixes: merging, rewriting and repeating.

```rust
pub fn offense_with_fix(&mut self, at: impl Into<Span>, message: impl Into<Cow<'static, str>>,
                        fix: impl FnOnce(&mut Fixer, &mut Self));
```

The closure needs `cx`. `Discourse/Services/EmptyLinesAroundBlocks` records corrected nodes inside its fix,
and with the spike's signature that does not compile (E0500, *run*).

A fix that is not ported yet must say so per offense, and the harness must list it as a known difference.

### 2. Directives come before the scan (Shape)

The pipeline puts directives after the scan. Two things need them earlier:

- Change 1 needs to know whether an offense is suppressed before running its fix.
- `# rubocop:enable X` switches on a cop the config disabled, for that file (*source*, `team.rb`
  `opted_in_standby_cops`). One plan per config cannot express that.

```text
read -> parse -> lower -> directives -> pick plan (config, plus opted-in cops) -> scan
```

Cache the extra plans by config and opted-in set. Opted-in cops we lack go to the fallback for that file.

### 3. A cop is built from its config (D2)

D2 passes config only to `interests`, and `Cop` is immutable. So a cop must look up options by string on each
callback, and has nowhere to keep a compiled `AllowedPatterns` regex except per-file state. About 60 files read
another cop's config, which D2 does not mention.

```rust
pub struct CopDef {
    pub name: Cow<'static, str>,
    pub meta: CopMeta,          // Ruby and gem version limits, incompatible fixes, outside files read
    pub new: Arc<dyn Fn(&CopConfig) -> Result<Box<dyn Cop>, ConfigError> + Send + Sync>,
}
// CopConfig::for_cop(&self, name: &str) -> CopConfig reads another cop's options.

pub trait Cop: Send + Sync {
    fn interests(&self) -> Interests;
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {}
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {}
    fn on_leave<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {}
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {}
}
```

The registry then knows names and limits without building a cop, and YAML rules use the same type.

### 4. Two file hooks, and shared lifetimes (D2)

- **Split `on_file` into `on_start` and `on_end`.** Some 91 files define `on_new_investigation` and 8 define
  `on_investigation_end` (*static*). The design does not say which one `on_file` is. It matters because the
  first offense on a range wins, and 36 files mix a start hook with node hooks.
- **Tie the lifetimes of `Node` and `Cx`**, as above. With `Node<'_>` and `Cx<'_>`, the most common refactor
  fails to compile (*run*): moving the body into `fn check<'a>(node: Node<'a>, cx: &mut Cx<'a>)`.
- **Make `NodeId` public**, with `node.id()` and `cx.node(id)`. Per-file state is `'static`, so it cannot hold a
  `Node` (E0521, *run*).

### 5. Named source locations (D1)

D1 does not mention them, and about 410 cop files use `node.loc`. The most used are `end`, `selector`,
`begin`, `keyword`, `dot`, `operator`, `name`, `heredoc_end` and `else`. Without them, IndentationWidth, GuardClause,
HashAlignment and StringLiterals cannot be written.

```rust
pub fn loc(self, part: Part) -> Option<Span>;   // Part::{Keyword, Begin, End, Else, Selector, Dot, Operator, Name, HeredocBody, HeredocEnd, ..}
```

Read them on demand through the engine's private Prism pointer, or copy them for about 3% of parse. Define
the answer for nodes we invent. RuboCop's empty `args` has no range at all: 35,346 such nodes on mastodon.

### 6. Calls and leaving, spelled out in `Interests` (D2)

- **`sends` and `calls` are different.** RuboCop's `on_send` does not fire for `a&.b`. About 150 files hook only
  `on_send`; 101 hook both. Name them `sends(&[..])` and `calls(&[..])` (both kinds).
- **Leaving is its own subscription**, `leave(&[Kind::Class])`. Few cops need it, and the others should not pay.
- `kinds(&[Kind::Send])` should panic and point to `every_call()`, or the slow path has a quiet entrance.

### 7. A harder API proof (Build order, step 3)

Trailing commas use no tokens, no state, no shared facts and no other cop's config, so they would pass on an API
missing all of the above. Use these instead, each with its fix:

| Cop | What it proves |
|---|---|
| `Style/TrailingCommaInArguments` | the basic path |
| `Style/StringLiterals` | ignored regions, enforced style |
| `Layout/IndentationWidth` | locations, many kinds, other cops' config |
| `Lint/UselessAssignment` | variable scopes as a shared fact |
| `Style/GuardClause` | a fix that declines |
| `Style/NestedTernaryOperator` | a fix that changes the next offense |
| `Style/RedundantParentheses` | end-of-file reporting, apply and reparse |
| a token cop, such as `Layout/SpaceInsideParens` | tokens |
| `Discourse/Services/EmptyLinesAroundBlocks` | the outside author's view |

Then the ten costliest. Freeze the trait after those.

## Trying the API on real cops

Ten ports compile against the proposed signatures with a stub engine (`$SCRATCH/review/sketch/src/cops.rs`).
They test shape, not behaviour or speed.

| Cop | On the design as written | With the changes |
|---|---|---|
| `Style/TrailingCommaInArguments` | fine; `every_call` is unavoidable | same |
| `Layout/IndentationWidth` | no locations; other cops' config missing | one `match` on kind, clear |
| `Layout/HashAlignment` | same, plus skipping a hash its call handled | node ids in state |
| `Lint/UselessAssignment` | correctable wrong: its fix declines | loops over `cx.scopes()` in `on_start` |
| `Style/GuardClause` | correctable wrong; line length from another cop | fine |
| `Metrics/AbcSize` | fine: walks one subtree | same; about the same cost per `def` as any walk |
| `Style/StringLiterals` | no opening-quote location | small `Ignored` helper |
| `Style/NestedTernaryOperator` | correctable wrong | fix reads and writes state |
| `EmptyLinesAroundBlocks` (tier C) | does not compile | fix reads and writes state |
| `Style/RedundantParentheses` | cannot be written | needs `cx.parse(..)` and applying a `Fixer` to text |
| `Lint/RedundantCopDisableDirective` | cannot be written | should not be a `Cop`; see below |

**Joining forces.** `VariableForce` is the only force, used by eight cops. A lazy fact replaces it, as D2 says.
It must return `&'a [Scope<'a>]` rather than a borrow of `cx`, so that a cop can report while looping. Plugins should
be able to read the fact. Letting plugins define facts can wait.

**`RedundantCopDisableDirective` is not a cop.** It reads every cop's offenses, suppressed ones and the
fallback's included, after everything else. Don't add a hook for it. Amend the brief: "`Lint/Syntax` and
`Lint/RedundantCopDisableDirective` are engine stages that report under a cop name." Two named exceptions are
honest; a hook that exposes every offense to every plugin is not worth it.

## RuboCop behaviours to write down

- **Duplicates never cross cops.** D2's reason for registry order is wrong. The first range wins *within one cop*;
  later, offenses equal in line, column, cop, message and severity are merged, then sorted (*source*). Registry order
  matters for merging corrections, and there it is the order of cops, not of callbacks.
- **Suppression uses every line of the offense**, not only the first.
- **Infinite loops.** RuboCop keeps a checksum of each rewritten source, and stops on a repeat or after
  `MAX_ITERATIONS`. Under `-a` it runs the correcting cops first, and the rest only once nothing changed.
- **`ignore_node` covers contained ranges**, and extends to the end of a heredoc. Port it once, in `cops/support`.
- **`==` on nodes is structural** in RuboCop. Don't implement `PartialEq` on `Node`. Offer `is(other)` and
  `same_code(other)`. rbcop's #604 and #616 came from this.
- **`--auto-gen-config`** depends on cops reporting the limit that would pass (`self.max =`) and the style they
  saw. Send it to RuboCop for now.

## The five questions

1. **Presence bits or `Nil` records?** Presence bits. Explicit records would add 25% more nodes (133,594 on top of
   526,043 on mastodon, *run*), and every `children()`, `parent()` and scan would have to skip them. But replace
   `slot(i)` with an iterator, `slots()`. Finding slot `i` walks siblings, so a loop over `slot(i)` is quadratic on
   the large arrays and hashes that real files contain.
2. **One `on_node` or typed hooks?** One `on_node`. IndentationWidth handles about twenty kinds, and a `match` reads
   better than twenty methods. The risk is a kind matched but not subscribed, which is silent. Recorded fixtures catch it.
3. **One crate or two?** One. rbcop, with 1,136 cop files and 176,000 lines in a single crate, takes 2.0 s to
   re-check and 5.4 s to rebuild after editing one cop, and 35 s to build from scratch in debug (*run*; release was not
   timed). A plugin binary links the engine whichever way it is split. What a second crate would buy is
   enforcement of "one API", and a test buys that for less: fail if anything in `src/cops/` imports
   from the crate other than through `rustycop::plugin` and `cops::support`.
4. **Over-built?** See below.
5. **Regrets at 400 cops?** Changes 1, 3 and 4. Each alters the signature or body of nearly every cop.

## Cut from the first release

- **YAML conditions past the first three.** `within`, `path` and `file_has` take coverage from 70 to 96 of 148 cops.
  Keep `source`, which is trivial. Defer `namespace` and config values.
- **A published plugin API.** Ship it, marked unstable, until the proof cops and one batch are done.
- **The instruction-count gate.** Start with exact callbacks per cop; it catches the expensive mistake.
- **`--completions`.**

Move **fallback** ahead of YAML rules: it makes the tool usable, and rules do not.

## Non-blocking

- **Say what `-a` does before it exists.** Run real RuboCop for the whole command and say so on stderr. The same
  rule covers any flag we lack.
- **Severity per offense.** 34 of canvas's 37 cop files set one. Add `cx.report(Offense { at, message, severity }, fix)`
  under the two short methods.
- **Our own small token enum.** Cops ask for "left paren" or "comma", not Prism's token names.
- **Compare `correction` in the harness**, with offsets in characters.
- **Depth limit.** Say what happens past it: that file goes to the fallback.

## Checked and fine

- Parser-shaped preorder tree, and never exposing Prism.
- `dyn Cop`, one linear scan, and dispatch by kind and name.
- Immutable cops with `cx.state::<T>()`. The borrow rules are liveable once the fix receives `cx`.
- Shared lazy facts in place of forces.
- Porting RuboCop's config loader, the fallback cache key, and no native cache.
- Fixtures recorded by running RuboCop's specs.

## One settled decision to revisit

**"Lint first; autocorrect ported afterwards" splits in the wrong place.** Lint output already depends on the
fixes: the flag, the JSON edits, and at least five cops' decisions to report. Split instead between *computing* a
fix, which belongs with the cop, and *applying* it, which can wait.
