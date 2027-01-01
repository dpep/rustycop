# Sharing work between cops: where a run's time goes

Measured 2027-01-01 on an Apple M2 (4 + 4 cores), 210 native cops, at a7c46c8. Projects: mastodon (3,397 files,
6.1 MB, nearly every cop on) and discourse (11,039 files, 41.7 MB, about 22 cops on), each with its own config.
The load was 40 to 150 throughout. Trust instructions (a run repeats to about 5%, as opening files varies), then CPU
time, and wall times only as comparisons between interleaved runs.

## Conclusions

1. **Starting Ruby outweighs everything else.** After an edit to one file, 19 of 19 runs on mastodon started RuboCop:
   about 3 s of CPU, against 0.06 s for the native part. Ten cops cause it, and `Rails/DynamicFindBy` alone was needed
   for 199 of 200 edited files.
2. **With Ruby out of the way, the serial start and the path patterns come next**, not the cops. Prototypes
   take 31% off mastodon's wall time and 36% off discourse's, with the same JSON output.
3. **Cop bodies are 26% of a mastodon run and 7% of a discourse one**, spread thin. Magic comments are the one
   piece of repeated work above 3% of a run.
4. **No automaton, no SIMD pass over the source, no GPU.** Their upper bounds are below.

## A run, by what it costs

Runs of the whole project:

| | wall | CPU | G instructions |
|---|---:|---:|---:|
| mastodon, cold, with Ruby | 40.6 s | 100 s | 122 |
| mastodon, one file edited, all files linted | 5.9 to 8.2 s | 4.8 s | 15.5 |
| mastodon, one file edited, only that one linted | 6.0 s | 3.0 s | 3.8 |
| mastodon, nothing changed (Ruby doesn't start) | 0.42 s | 1.8 s | 11.3 |
| mastodon, `--no-fallback` | 0.29 s | 0.86 s | 4.8 |
| discourse, `--no-fallback` | 0.9 to 1.25 s | 2.6 s | 16.5 |
| one file, `--no-fallback` | 0.06 s | 0.06 s | 0.5 |

Phases with `--no-fallback`, as a share of instructions, eight threads:

| Phase | mastodon | discourse | |
|---|---:|---:|---|
| Config | 8.0% | 2.5% | serial, 50 ms in every run |
| Finding files | 8.2% | 14.9% | serial |
| Choosing cops | 1.2% | 1.1% | serial |
| File sizes, for the order of work; handing reports over | 2.8% | 2.5% | mostly serial, before the first file |
| Reading files | 18.4% | 19.1% | 250,000 instructions per file, in the kernel |
| Parsing, lowering, tokens | 15.6% | 32.0% | |
| Directives | 2.3% | 2.3% | |
| **Include and Exclude** | **12.7%** | **15.7%** | |
| Scan: set up | 2.1% | 0.2% | plans for files whose directives switch cops on |
| Scan: `on_start` | 10.9% | 3.5% | scopes included |
| Scan: nodes, dispatch included | 15.3% | 4.8% | |
| Scan: `on_end`, offenses | 1.4% | 0.7% | |
| Building the plan | 0.4% | 0.1% | 3 ms |
| Output | 0.4% | 0.2% | |

Parse to lower to tokens is 100 : 30 : 23 (`examples/bench.rs`). Scopes are 13 to 15% of the parse.

With the cache warm, a mastodon run takes 11.3 G instructions instead of 4.8. Most of the rest was
`route::may_apply`, which matched the paths of every cop to ask about one, for each cop with an external checksum.

## The costliest cops

Mastodon with its own config, calls timed one by one, dispatch left out. All 193: 1.37 G.

| Cop | M instr | of cop bodies | per call |
|---|---:|---:|---:|
| Style/MagicCommentFormat | 110 | 8.0% | 32,220, per file |
| Lint/ShadowedArgument (the first to ask for scopes, so it pays for them) | 65 | 4.7% | 18,960, per file |
| Layout/ExtraSpacing | 56 | 4.1% | 16,352, per file |
| Style/CommentAnnotation | 51 | 3.7% | 14,838, per file |
| Layout/EmptyLineAfterMagicComment | 48 | 3.5% | 14,124, per file |
| Style/Encoding | 45 | 3.3% | 13,069, per file |
| Layout/IndentationWidth | 36 | 2.7% | 685 |
| Style/TrailingCommaInArguments | 35 | 2.6% | 183 |
| Lint/MisplacedMagicComment | 33 | 2.4% | 9,634, per file |
| Lint/Void | 32 | 2.4% | 1,433 |
| Style/NestedParenthesizedCalls | 32 | 2.3% | 166 |
| Naming/VariableNumber | 30 | 2.2% | 343 |
| Layout/SpaceBeforeFirstArg | 29 | 2.1% | 150 |
| Style/HashSyntax | 24 | 1.7% | 1,180 |
| Style/MethodCallWithoutArgsParentheses | 23 | 1.7% | 119 |

On discourse three cops are 70% of the bodies: ShadowedArgument, that is scopes (466 M), Void (204 M) and
HashSyntax (149 M).

**`bench --built-in` misleads for `Lint/CopDirectiveSyntax`.** It says 113% of read + parse + lower on mastodon; in a
real run the cop takes 9 M instructions. Without plugins, every `Rails/...` in a directive is an unknown cop, and
looking for similar names is slow. Name the plugins in the bench's YAML: then it says 5%.

**The budget (D9).** All 210 cops cost 298% on discourse and 301% on mastodon without that cop's 113%, of the 400%
meant for 600. That uses RuboCop's defaults, where discourse has 400,000 offenses.

## 1. Sharing work between cops

Samples inside the scan, mastodon with its config. The scan is 29% of a run's CPU samples.

| | of the scan | of a run |
|---|---:|---:|
| Cops' own code | 30% | 8.7% |
| Regexes, mostly magic comments and `CommentAnnotation` | 13% | 3.9% |
| Dispatch | 11% | 3.3% |
| Reading the tree: children, names, arguments | 11% | 3.2% |
| Scopes, shared already | 6% | 1.8% |
| Allocation | 6% | 1.8% |
| Magic comments, regexes aside | 4% | 1.2% |
| Alignment | 3% | 1.0% |
| Lines of offsets, text of lines | 2% | 0.6% |
| Columns | 2% | 0.5% |
| Tokens | 1% | 0.3% |

- **Worth it: magic comments.** Seven cops read the same leading comments: 251 M instructions, 5.2% of a mastodon run
  and 0.3% of a discourse one. A shared fact (`cx.magic_comments()`) is also easier to use than what the cops do now.
  `MagicCommentFormat`'s 110 M are its own regexes, so sharing the parse saves up to 3%, and a cheap test before
  those regexes the rest.
- **Not worth it:** everything else in the table that several cops repeat is under 1.1% of a run.

## 2. SIMD

- Making `Source` (UTF-8, ASCII, `\r\n`, line starts) takes 17 M instructions for mastodon: 0.35% of a run.
- The cops that go over the text byte by byte (`TrailingWhitespace`, `LineLength`, `AsciiIdentifiers`,
  `IndentationStyle` and smaller ones) are about 1% of a run together.
- So one pass that finds all interesting bytes for all cops could save about 1%, before its own cost. The cops
  that are expensive per file look at tokens, scopes or comments, which bytes don't rule out.
- Tried: `memmem` instead of `str::contains` for the word `rubocop`. That phase costs the same, as its time goes to the few
  files that have directives: `disable all` makes an owned name and a SipHash entry for each of some 950 cops.
- The one place where `memmem` pays is path patterns, below.

## 3. GPU

No. A file is 0.8 KB at the median (mastodon), 3.7 KB on average (discourse). All text work that could move is about 1% of a
run, some 8 ms of CPU on mastodon, in 3,397 pieces. Files take 250,000 instructions each to open, which a GPU doesn't
change. Starting a device was not measured; with 8 ms to gain it doesn't need to be.

## 4. Combined matching, and threads

- **Dispatch costs about 60 instructions per callback**, the scan of nodes aside: 2.9 M callbacks are 3.7% of a mastodon
  run, 1.4 M are 0.5% of a discourse one. (`bench --together` has an "idle" row: the same interests, no bodies.)
- **Calls that end quickly** (cops under 250 instructions per call) are 5.5% and 0.6%. An automaton that knew all
  candidates for free could so save at most 9% and 1.1%. Its own work at each node and the calls that
  do go on come off that. About half would be left, and each cop would have to state its conditions.
- **The same saving, cheaper:** four cops ask for every call and look for arguments or parentheses first. Their
  bodies are 2.5% of a run. An interest such as "calls with arguments" drops most of those callbacks.
- **Batches by kind** were measured before (`performance.md`): 2.7 times the instructions.
- **Within a file there is nothing to run in parallel.** The largest file is 1.5% of mastodon's bytes and 1.2% of discourse's.

Threads, best of 4, load 40 to 50, so read the trend only:

| Linting, without what comes before | 2 | 4 | 6 | 8 | ms before it |
|---|---:|---:|---:|---:|---:|
| mastodon | 1.7x | 2.8x | 3.4x | 3.5x | 116 of 323 |
| discourse | 1.6x | 2.6x | 3.3x | 3.8x | 401 of 876 |
| mastodon, prototypes | 1.6x | 3.3x | 4.0x | 4.3x | 90 of 232 |
| discourse, prototypes | 1.9x | 3.3x | 4.4x | 5.3x | 189 of 513 |

What limits it, in order: the serial start (36 to 46% of the wall time); opening files, which contends in the kernel; and
slow cores. Waiting for the lock around plans shows in samples, but not holding it while a plan is
built changed less than the noise.

## Prototypes

Interleaved, 5 to 9 runs; `-f json` is identical in all of them. All five are built since.

| | instructions | CPU | wall, best |
|---|---:|---:|---:|
| `g` `m`: path patterns, mastodon | -14% | -9% | -10% |
| `g` `m`: path patterns, discourse | -14% | -7% | -10% |
| `g` `m` `s` `w`, mastodon | -18% | -12% | -31% |
| `g` `m` `s` `w`, discourse | -16% | -21% | -36% |
| `r`: ask about one cop, mastodon with a warm cache | -34% | -24% | -26% |
| all of them, mastodon with a warm cache | -42% | -26% | -19% |

- `g` (`config/glob.rs`): before matching a glob, look for its longest literal between two wildcards. `head` and
  `tail` are tested already, but they say little for `<project>/**/spec/models/**/*`. The first version took the longest literal
  of all, which was the project's own path, and saved nothing.
- `m` (`config/selection.rs`): a mask of cops per list of patterns, instead of asking each of some 950 cops about its lists.
- `s` (`cli/lint.rs`): no `stat` of each file on the main thread. They were for starting with the largest file. The
  risk is a large file at the end, 1.5% of the work at most here.
- `w` (`config/discovery.rs`): directories are listed in parallel, level by level. Finding discourse's files went from 600 ms to
  140. It takes more CPU time in the kernel, 400 ms instead of 180.
- `r` (`fallback/route.rs`): `may_apply` matches the lists of the one cop it is about.

## What to build

| | | Saves | Size | Risk |
|---|---|---|---|---|
| 1 | Run the cops here that make edits start Ruby: DynamicFindBy, MinitestAssertions, LeakyLocalVariable, DuplicateAssociation first | 3 s of CPU for at least 62% of edits | 4 cops, 6 more for nearly all | results, as for any port |
| 2 | `r`, built | 24% of CPU with a warm cache | 15 lines | low |
| 3 | `g`, `m`, built | 7 to 9% of CPU | 50 lines | low |
| 4 | `s`, `w`, built | about a quarter of the wall time of a native run | 70 lines | low |
| 5 | Read and look up a file once for both sides of the fallback | up to 13% of a warm run, not tried | medium, `fallback/mod.rs` | medium |
| 6 | Config: 50 of the 63 to 74 ms of a one-file run. Parsing YAML is 21% of it, plugin defaults 36%, scanning gems 14% | not tried | needs a design | a stale cache |
| 7 | `cx.magic_comments()` | up to 4%, or 0.3% | 7 cops | low |

Edited files that need RuboCop, by cop, of 200: DynamicFindBy 199, MinitestAssertions 105, LeakyLocalVariable 105,
DuplicateAssociation 80, RSpecRails/HttpStatus 20, FindEach 16, UnusedRenderContent 15, CollectionLiteralInLoop 12,
PluckInWhere 9, ExampleLength 4. The last six add up to 76, so without the first four at least 124 files (62%)
need no Ruby. The edit was a comment at the end of the file.

## Rejected

| Idea | Upper bound or result |
|---|---|
| Automaton over all cops' patterns | 9% and 1.1% if it were free |
| One SIMD or Aho-Corasick pass to skip cops | about 1% |
| GPU | about 1% |
| Sharing lines, columns, alignment, tokens | 1.0% each at most |
| A faster dispatcher | 3.7% and 0.5% if dispatch were free. Look again at 600 native cops |
| `openat`, or paths relative to the project, to open files faster | no difference, or 5 to 9% slower |
| `memmem` for `rubocop` | no difference |
| Not holding the lock while building a plan | below the noise |

## To reproduce

```sh
cargo build --release --bin rustycop --example bench
/usr/bin/time -l rustycop --no-fallback -f json   # a run: compare two binaries in turn, and their output
bench --together < PATHS                          # the cops
```

The phases, and the cops' calls one by one, were counted with probes that aren't in the tree: they read the thread's
instruction counter where the table has a row.

Not measured: Linux, a quiet machine, and how much of the 3 s of Ruby is loading and how much is inspecting.
