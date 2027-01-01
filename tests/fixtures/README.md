# Fixtures

`rubocop/` holds RuboCop 1.93.0's answers to the examples in its own cop specs, one file per cop. The sources
come from those specs and are RuboCop's, under [its MIT licence](rubocop/LICENSE.txt).

They are generated: `script/record.sh <rubocop checkout at v1.93.0>` runs the specs and writes these files and
`docs/internal/research/cop-inventory.tsv`. Don't edit them; the runner checks each against the hash in
`rubocop/index.tsv`. A difference from RuboCop that we accept goes in `known-differences.tsv`, with a reason.

## Where an expectation comes from

The hook notes every source and config that a spec investigates. Each is then linted again by RuboCop outside its
spec: a fresh cop, no autocorrection, the parser that RuboCop's command line would choose, and only what the
fixture holds. That second answer is the one recorded. Where it differs from what the spec saw, and correcting, the
parser or a reused cop does not explain it, the example needs something a fixture doesn't hold, and it is listed in
`rubocop/omitted.tsv` instead.

Examples that RuboCop skips without the `rubydex` gem (its project index) are not recorded.

## Format

`defaults` is the cop's config in most examples. Each example has:

| Key | Meaning |
|---|---|
| `spec` | where it comes from, under `spec/rubocop/cop` |
| `ruby` | the target version. RuboCop parses below 3.3 with the parser gem, and from 3.3 with Prism |
| `file` | path relative to the project, `/project`. Absent: no path, so Include and Exclude don't apply |
| `config` | options that differ from `defaults`, and everything set for other cops and `AllCops` |
| `bare` | `defaults` don't apply: `config` is all there is |
| `prior` | other cops' offenses as `[cop, first line, last line]`, for `Lint/RedundantCopDisableDirective` |
| `source` | one string per line; the last is empty when the file ends in a newline. `{"hex": …}` if not UTF-8 |
| `offenses` | `at` is start line, start column, last line, last column and length, as `rubocop -f json` prints them. `edits` are `[begin_pos, end_pos, replacement]` |
| `corrected` | the source once the spec had applied corrections until none were left |
| `left` | offenses in `corrected`. Absent: none |

An option a cop reads that is in neither `config` nor `defaults` was absent for RuboCop too. In config values,
`{"$symbol": "x"}` is `:x`, `{"$regexp": "/x/i"}` is a regexp, and a key `:x` is a symbol.

## callbacks/

A few of RuboCop's own files, under the same licence, and how often each cop is called on them: see
`tests/callbacks.rs`.
