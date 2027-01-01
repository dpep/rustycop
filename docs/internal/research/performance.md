# Performance: budget and engine design

Measured 2026-12-31 on an Apple M2 (4 performance + 4 efficiency cores, 24 GB), macOS 26.4,
Rust 1.101, ruby-prism 2.3.0. Spike: `$SCRATCH/spike`. rbcop is 0.9.0 with its RuboCop fallback off.

## Conclusions

1. **The floor is very low.** Reading and parsing takes 38 ms of CPU per 1,000 files on discourse and
   25 ms on mastodon. rbcop retires **13x** (discourse) and **40x** (mastodon) as many instructions.
2. **A parser-shaped arena is cheap: build it.** Lowering Prism into one flat tree in RuboCop's shape
   costs 14% of the parse in instructions (19% in time), about 4 ms per 1,000 files.
3. **Dispatch is not irrelevant at 600 cops.** With empty cop bodies it costs about as much as the
   parse. 65% of that comes from the 46 cops that ask for every call. The lever is narrow
   subscriptions, not a cleverer dispatcher.
4. **Trait objects are fine.** Generated static dispatch saves about 1.5 ns per callback. That is worth
   about 12 ms per 1,000 files, and outside cops could not use it.
5. **Compiled patterns cost the same as hand-written closures** once both go through the index. 50
   rules add 3 ms per 1,000 files; trying all 50 at every node takes 28 times the instructions.
6. **After that, cop bodies decide the speed.** They are 55% of rbcop's CPU. No real cop was ported
   in this spike, so the body budget below is a target, not a result.

## Budget

CPU ms per 1,000 files, one thread on a performance core. Discourse averages 3.7 KB per file,
mastodon 1.8 KB.

| Phase | discourse | mastodon | Target |
|---|---:|---:|---:|
| Read | 15 | 13 | 15 |
| Parse | 22 | 11 | 22 |
| Lower to the arena | 4 | 2 | 5 |
| Collect tokens during the parse | 1.4 | 0.9 | 2 |
| Include/Exclude, one glob set per config | 1.6 | not measured | 2 |
| Scan nodes and resolve call names | 2 | 1 | 2 |
| Dispatch 600 cops, empty bodies | 22 | 12 | 15 |
| Cop bodies, 600 cops | not measured | not measured | 145 |
| **Total** | | | **about 210** |

- The target is **5x the read + parse + lower floor** (42 ms on discourse). On discourse that is
  2.3 s of CPU on one thread and about 0.6 s of wall time on this machine, plus startup, discovery and
  output. rbcop takes 2.7 s with only 137 cops active.
- It leaves **0.24 ms per cop per 1,000 files**, or about 3.3 M instructions. rbcop averages about 12 M
  on mastodon (827 cops) and 28 M on discourse (137 cops). So bodies must be roughly 4x cheaper than
  rbcop's. That is plausible given the causes below, but it is the riskiest number here.
- Test it early: port the ten costliest cops first and check them against the budget.

## The floor

Single thread, best of 4 to 7, interleaved. Instruction counts repeat to 0.1% when sources are preloaded.

| Cumulative | discourse Ginstr | CPU ms | 8-thread wall ms | mastodon Ginstr | CPU ms | 8-thread wall ms |
|---|---:|---:|---:|---:|---:|---:|
| stat only | 0.16 | 17 | 6 | 0.05 | 4 | 2 |
| read | 1.96 | 163 | 84 | 0.55 | 44 | 22 |
| + parse | 5.32 | 418 | 122 | 1.05 | 85 | 31 |
| + walk | 5.48 | 461 | not measured | 1.08 | 93 | not measured |
| + lower to arena | 5.78 | 466 | 131 | 1.13 | 93 | 31 |
| rbcop, all its cops | 71.8 | 14,600 (8 threads) | 2,660 | 42.3 | 6,750 (8 threads) | 1,070 |

The walk row comes from an earlier, slightly busier run. Compare instructions across tools, not CPU
time: rbcop's CPU time includes slow efficiency cores.

- Walking the directory tree for `.rb` files takes 72 ms on one thread and 40 ms on eight for discourse.
- **Reading, not parsing, limits the parallel floor.** Eight threads speed reading up 2x and use 3x the
  CPU. Opening files is kernel work that contends.
- Prism 2.3 parses and frees in 3.3 G instructions. Prism 1.9, which rbcop uses, takes 6.1 G.

## Where rbcop's time goes

Sampled at 1 ms from a build with symbols whose output matched the release exactly. Shares are of
9,283 busy worker samples on discourse.

| Share | Phase |
|---:|---|
| 55% | cop callbacks on nodes |
| 13% | building the active-cop list, dispatch tables and facts for each file |
| 12% | parse and free |
| 9% | read |
| 8% | walker and dispatch |
| 3% | everything else |

Cutting across those: 16% in malloc and free, and 4% re-validating UTF-8 on every name access.

**Structural causes**

1. **Cops subscribe to every call.** 51 of the 137 active cops see over 900,000 nodes each. They make
   95% of all callbacks and take 75% of cop time (timer overhead inflates that share). 28 are RSpec
   cops that want a few names such as `describe` and `it`.
   In rbcop 56% of call cops declare no names. In RuboCop itself only 15% do (69 of 453).
2. **Per-file setup repeats per-config work.** Running a single cop still costs 29 G instructions on
   discourse, five times the floor.
3. **Strings are re-derived** from Prism at each access, and validated each time.

**Why it does not scale.** The reported 4.2 s wall was mostly machine load: quiet, it is 2.7 s. The rest:

- 0.38 s is serial: discovery and config resolution, before any worker starts.
- The machine tops out near 4.2x. Our spike, which shares almost nothing between threads, goes from
  732 ms on one thread to 204 on four and 174 on eight. Efficiency cores add little.
- It is not lock contention or scheduling. Workers were idle in 13 of about 9,300 samples.

## Dispatch designs

Subscriptions come from real cops, not an invented mix. Bodies are one or two loads and a rare hit.
"rbcop" is its 1,072 subscription lists. "RuboCop" is read from the Ruby source of 963 cops (core,
Rails, RSpec, Performance), including hooks from mixins.

CPU ms over discourse, sources preloaded, parse included:

| Design | Subscriptions | 0 | 100 | 600 | 963 | Callbacks at 600 |
|---|---|---:|---:|---:|---:|---:|
| (a) `dyn`, table per kind | rbcop | | 515 | 1,615 | | 461 M |
| (b) `dyn`, kind + call name | rbcop | | 397 | 959 | | 265 M |
| (c) generated static, kind + name | rbcop | | 481 | 566 | | 265 M |
| (b) on the parser-shaped arena | RuboCop | 304 | 348 | 546 | 742 | 86 M |

- **Marginal cost:** 0.4 ms per cop over 11,039 files, or 0.037 ms per 1,000 files.
- **Narrow subscriptions beat static dispatch.** Declaring names as RuboCop does removes 68% of the
  callbacks. Static dispatch leaves the callbacks and makes each one cheaper.
- **Resolve a name once per distinct constant in a file**, then index an array. This used the same
  time as hashing at each call, within noise, but gives patterns and cops an integer to compare.
- **Linear scan against recursion:** 546 and 551 ms. Choose the scan for simplicity and stack safety:
  dispatch cannot overflow on deep trees. The lowering pass still recurses and needs a depth limit.
- **One cop at a time over per-kind node lists:** 2.7x the instructions of the node-first scan. Rejected.
- **Skipping files with no candidate nodes:** not worth it for full runs, since 70% of nodes have a
  subscriber at 600 cops. Not measured for `--only`.

### Ergonomic price

| Design | For a cop author |
|---|---|
| (a) | Simplest, but every call cop is slow by default. |
| (b) | One extra declaration, which RuboCop authors already write as `RESTRICT_ON_SEND`. |
| (c) | Needs code generation and a rebuild. Built-ins and plugins would use different paths, which the brief rules out. |
| Prism tree + ancestor stack | No parent for any node but the current one, and no parser shape. |
| Arena | Nodes are `Copy`; parent and children work on any node. |

## The arena, tested

The prior-art lane's claim holds: cops should see our own tree and never Prism's types.

The spike lowers calls with blocks to `block(send ...)`, elides single statements, flattens arguments,
restructures `begin`/`rescue`/`ensure`, and splits `a += 1` into a target and a value. Checked against
RuboCop's own tree over all of mastodon: **573,523 nodes against 573,809**, with identical counts for
63 of 77 types. What remains is mostly naming (`erange`, `defined?`) and multi-line strings split per
line.

| | discourse | mastodon |
|---|---:|---:|
| Lowering, share of parse instructions | 14% | 14% |
| Lowering, share of parse time | 19% | 19% |
| Copying every token location as well | +3% of parse | +3% of parse |

- **Memory:** 333 nodes per file on average and 32,065 in the largest. At the spike's 40 bytes that is
  13 KB on average and 1.3 MB at most, per worker, because buffers are reused. Prism's own tree
  averages about 46 KB per file.
- **Layout:** preorder, with the index after each subtree. That gives children, descendants and "is
  inside" without child lists. Keep hot fields in 24 bytes and the Prism pointer in a side array.
- **Against walking Prism directly:** dispatching 600 cops (rbcop's lists) took 14.5 G instructions on a
  stack walk of Prism's tree and 16.2 G on an index. That is about 10% for real parent access, before
  counting the trees cops stop rebuilding.
- **Gotcha:** the crate's `Visit` hooks skip children with a fixed type (statements, arguments,
  parameters). Generate the lowering from Prism's `config.json` instead.

## Declarative tier

Rules of five common shapes (bare call, constant receiver, call chain, block of a call, hash argument),
each as a compiled matcher and as a closure. Both found the same 116,577 matches. G instructions over
discourse beyond the lowering:

| Rules | Dispatch | Compiled pattern | Closure |
|---:|---|---:|---:|
| 50 | kind and name index | 0.36 | 0.30 |
| 50 | root kind only | 4.9 | 4.7 |
| 50 | every rule at every node | 10.0 | 8.0 |
| 200 | kind and name index | 0.8 | 0.6 |
| 600 | kind and name index | 2.0 | not measured |

**They should share the dispatch index.** Derive a rule's kinds and names from its pattern's root, and
make the rule an ordinary cop. Warn when a pattern's root cannot be narrowed.

## Other choices

| Choice | Result | Decision |
|---|---|---|
| mmap or read | mmap costs 16% more instructions and 20% more time | read into a reused buffer |
| Allocator | system, mimalloc and jemalloc within 1%, because buffers are reused | system on macOS; not measured on Linux or musl, where rbcop reports a large gain |
| Work distribution, 8 threads | rayon 158 ms, largest-first 173, unsorted queue 171, fixed chunks 216 | rayon over path-ordered files |
| LTO and codegen units | fat LTO with one unit: 5% faster at 600 cops | fat for releases, thin for development |
| `panic=abort` | no faster than fat LTO | keep unwinding |
| `catch_unwind` per callback | 0 to 6 instructions, at most 0.4 ns | isolate each callback |
| Line index | 1.5 ms per 1,000 files | lazy |
| UTF-8 check | 0.3 ms per 1,000 files | once per file, then hand out `&str` |
| Tokens | during the parse: 9% more instructions; a second parse: 100% | use Prism's lex callback, only when an enabled cop wants tokens |
| Include/Exclude | 86 default pattern lists hold 47 unique globs; one set takes 0.19 G, per-cop matching 1.25 G | one set per config, one bit per cop |
| Plan per file | rebuilding tables for 600 cops took 11.6 G, twice the floor (the spike also rebuilds its name map, so read this as an upper bound) | build once per resolved config |

Why rayon wins is a guess: its ranges keep threads in different directories, which would reduce
contention on opens. Only the timing was measured.

**Config per directory.** discourse has 1,457 directories holding Ruby files. At 1.5 us per `stat`,
probing each costs about 2 ms. Cache by directory and share one plan between directories that resolve
alike. Resolution and merging were not measured.

**Result cache.** A content-keyed hit still has to read the file, which is most of the parallel floor.

- At the target budget a hit saves about 46 ms of wall time per 1,000 files. **A cache saves 0.1 s at
  about 2,000 files** and under 0.5 s on discourse.
- rbcop's warm run takes 0.9 s against 2.7 s cold, and its first cached run is slower (4.2 s, under load).
- **Ship without one for native cops.** Cache results for cops handed to real RuboCop, where each miss
  costs Ruby time.
- If native caching is added later, key on size and mtime first: a `stat` pass takes 6 ms of wall time.

## Recommended design

| Part | Justified by |
|---|---|
| Parser-shaped preorder arena per file | 14% of parse, 99.95% node agreement with RuboCop |
| Linear scan dispatching `dyn Cop` | 2.8 ns per callback; same speed as recursion |
| Kind table plus call names | 1,615 to 959 ms at 600 cops |
| `every_call()` spelled out in the API | 46 cops cause 65% of callbacks |
| One plan per resolved config | rebuilding per file costs up to twice the floor |
| Patterns compile to ordinary cops | same cost as closures, same index |
| Worker-owned reusable buffers | allocator choice stops mattering |
| `catch_unwind` per callback | at most 0.4 ns |

These signatures compile as written, with a sample cop and a pattern cop behind `dyn`
(`$SCRATCH/sig/src/lib.rs`).

```rust
/// Parser-gem node types. `repr(u8)` so dispatch is an array index.
#[repr(u8)] pub enum Kind { Send, Csend, Block, Def, /* about 125 */ }
pub struct NodeId(u32);
/// A name some enabled cop or pattern asked about; NONE for every other name.
pub struct Sym(u16);

/// 24 bytes. Children of `i` are `i + 1`, then each child's `next`, up to `i.next`.
struct NodeRec { start: u32, end: u32, parent: u32, next: u32, name: u32, kind: Kind, flags: u8 }

pub struct Ast<'s> {
    src: &'s str,
    nodes: Vec<NodeRec>,
    prism: Vec<*const ()>,        // engine-private, for rare fields
    lines: OnceCell<Vec<u32>>,
    tokens: Vec<Token>,
}

/// Copy, 16 bytes, no Prism types.
pub struct Node<'a> { ast: &'a Ast<'a>, id: NodeId }
impl<'a> Node<'a> {
    pub fn kind(self) -> Kind;
    pub fn range(self) -> Range<u32>;
    pub fn source(self) -> &'a str;
    pub fn parent(self) -> Option<Node<'a>>;
    pub fn ancestors(self) -> impl Iterator<Item = Node<'a>>;
    pub fn children(self) -> impl Iterator<Item = Node<'a>>;
    pub fn as_send(self) -> Option<Send_<'a>>;   // receiver(), args(); one view per kind
}

pub struct Interests { /* kinds, call names, every_call, tokens */ }
impl Interests {
    pub fn kinds(self, k: &[Kind]) -> Self;
    pub fn calls<S: AsRef<str>>(self, names: &[S]) -> Self;
    pub fn every_call(self) -> Self;
    pub fn tokens(self) -> Self;
}

pub trait Cop: Send + Sync {
    fn name(&self) -> &str;
    /// Asked once per resolved config, so names may come from configuration.
    fn interests(&self, cfg: &CopConfig) -> Interests;
    fn on_node(&self, node: Node<'_>, cx: &mut Cx<'_>) {}
    fn on_file(&self, cx: &mut Cx<'_>) {}
}
impl<'a> Cx<'a> {
    pub fn config(&self) -> &'a CopConfig;
    pub fn state<T: Default + 'static>(&mut self) -> &mut T;   // per cop, per file
    pub fn offense(&mut self, at: Node<'_>, message: impl Into<String>);
    pub fn offense_with_fix(&mut self, at: Node<'_>, message: impl Into<String>, fix: impl FnOnce(&mut Fixer));
}

/// Built once per resolved config, shared by every file that resolves to it.
pub struct Plan { cops: Vec<(Arc<dyn Cop>, CopConfig)>, by_kind: Vec<Box<[u16]>>, by_name: Vec<Box<[u16]>>, needs_tokens: bool }
/// One glob-set match per path gives one bit per cop.
pub struct CopMask(Box<[u64]>);
/// A declarative rule: its interests come from the pattern's root.
pub struct PatternCop { name: String, pattern: Pattern, message: String }
```

For the foundation lane to settle:

- `Interests` needs a block filter, `blocks_of(&["describe", "it"])`. 46 RSpec cops hook blocks, and
  the block's call is its first child, so the name lookup already works.
- The spike did not check `CopMask` on each callback in the `dyn` designs. Measure it when it lands.
- Analyses that several cops need (variables, comments) belong on the file as lazy facts. rbcop's
  history shows nine cops building the same variable tree before it shared one.

## Tried, did not pay

- mmap, alternative allocators, `panic=abort`, and recursion over the arena.
- Static dispatch: 41% faster at 600 cops with rbcop's subscriptions, but slower than (b) at 100.
- One cop at a time over node lists: 2.7x the instructions.
- Sorting files largest first: 9% slower than rayon.
- Compiler flags for Prism (`-O3`, CPU tuning): no change beyond noise.

## Regression guard for CI

Gate on **instructions relative to the parse**, in one process over preloaded sources. In the spike,
`lower / parse` was 1.140 and `600 cops / parse` was 1.99, both repeatable to 0.1%.

1. Commit a fixture corpus of about 200 files with a mix of sizes.
2. A bench binary loads it into memory and runs parse, lower, dispatch with empty cops, and all built-in
   cops, on one thread.
3. Count instructions for each and divide by the parse. Fail on a rise above 3% for lower and dispatch,
   and above 5% for all cops.
4. Print callbacks per node and instructions per cop, and fail any cop over budget. Callback counts are
   exact, need no special hardware, and catch the most expensive mistake: a cop that asks for every call.

**Preload the sources.** With reads included, one sweep drifted by 1 G instructions (18%) under load
with no code change.

Hosted Linux runners often lack hardware counters. Valgrind's instruction count is the likely
substitute, but it was not tried here. Start with the callback counts, which work anywhere.

## Method and limits

- Modes were interleaved within each run and the best is reported. Load ran from 4 to 29, partly from
  macOS photo analysis. Dispatch, profile, allocator and token figures come from the last, quiet runs
  (load 4 to 7, spread mostly under 5%).
- Early timings overlapped another lane's builds and were retaken.
- The pattern table and the Prism-against-index comparison use instructions from busier runs.
- Synthetic cops report almost nothing. Message formatting, offense sorting, directives and output
  were not measured.
- The spike parses with Prism's defaults, not RuboCop's target-version options.
- One machine, one OS. Nothing here was run on Linux.
