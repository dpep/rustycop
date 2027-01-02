# Fixtures

`rubocop/` holds RuboCop 1.93.0's answers to the examples in its own cop specs, one file per cop. The sources
come from those specs and are RuboCop's, under [its MIT licence](rubocop/LICENSE.txt).

They are generated: `script/record.sh <rubocop checkout at v1.93.0>` runs the specs and writes these files and
`docs/internal/research/cop-inventory.tsv`. Don't edit them; the runner checks each against the hash in
`rubocop/index.tsv`. A difference from RuboCop that we accept goes in `known-differences.tsv`, with a reason.

Each gem of `GEMS` in `src/versions.rs` has a directory with the same for its cops, in the version named there, under
the licence in it. `script/record_gem.sh GEM <checkout at that version's tag>` writes it. Its `default.yml` is the
gem's. Its `shared.json` has the sections of config that every example has, such as RSpec's `Language`. `config` has one
of them only where it differs.

## Where an expectation comes from

The hook notes every source and config that a spec investigates. Each is then linted again by RuboCop outside its
spec: a fresh cop, no autocorrection, the parser that RuboCop's command line would choose, and only what the
fixture holds. That second answer is the one recorded. If it differs from what the spec saw, the example needs something
that a fixture doesn't hold, and it is listed in `rubocop/omitted.tsv` instead. Differences that come from correcting,
from the parser or from a reused cop don't count.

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
| `suppressed` | the same for offenses that directives disable, in `ours/` only. Absent there: none |
| `allows` | what the cop noted of settings that would have allowed the code, in the words of `src/fallback/allowed.rb`. Absent: nothing |
| `corrected` | the source once the spec had applied corrections until none were left |
| `left`, `left_allows` | offenses and notes in `corrected`. Absent: none |

An option a cop reads that is in neither `config` nor `defaults` was absent for RuboCop too. In config values,
`{"$symbol": "x"}` is `:x`, `{"$regexp": "/x/i"}` is a regexp, and a key `:x` is a symbol.

## ours/

More examples, for what RuboCop's specs leave out: break the cop on purpose, and if no example notices, add one that
does. We write `COP.rb`, and `script/record.sh <rubocop checkout> --ours` has RuboCop answer into `COP.json`. That has
the format above, and its `spec` is the line in `COP.rb`.

Each example follows a line that starts with `#---`, which may set what isn't the default:
`#--- {"ruby": "2.7", "config": {"Max": 3}, "file": "lib/a.rb"}`. It can also have

- `others`: the config of other cops, by name
- `source`: code that an editor or git might change, as `"a\r\nb"`
- `why`: what the example is for

`ours-GEM/` has those for a gem's cops. `script/record_gem.sh` takes `--ours` too.

## todo.json

What RuboCop makes of several files in a row, by its own sums: a cop, the numbers of a few of its examples, and then the
options and the limits that a todo file would set. It checks that the notes of single files add up to the same.

## pattern/

NodePatterns and what rubocop-ast matches with them: see [its README](pattern/README.md).

## callbacks/

A few of RuboCop's own files, under the same licence, and how often each cop is called on them: see
`tests/callbacks.rs`.
