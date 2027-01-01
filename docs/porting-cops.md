# Porting a cop

RuboCop 1.93.0 is the reference. A port is right when its offenses are RuboCop's: same positions, message,
severity, correctable flag and correction. Parts marked **(engine)** depend on an API that is still settling.

## Where things are

Take `Style/NilLambda`, with RuboCop checked out at `v1.93.0`:

| | |
|---|---|
| The Ruby | `lib/rubocop/cop/style/nil_lambda.rb`; its helpers in `lib/rubocop/cop/mixin/` |
| Its options | `config/default.yml` |
| Its specs | `spec/rubocop/cop/style/nil_lambda_spec.rb` |
| What RuboCop answers to them | `tests/fixtures/rubocop/Style/NilLambda.json`, described in [the fixtures README](../tests/fixtures/README.md) |
| Size, fix and mixins of every cop | [cop-inventory.tsv](internal/research/cop-inventory.tsv) |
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

   Exit status 3 means RuboCop has no offense for the cop there: that run proves nothing, so try another project.
   Real code rarely uses a style that isn't the default. `--config options.yml` compares one that isn't.
5. Run `./script/check.sh`.

## Done means

- The conformance run says `passed` for the cop.
- The corpus run has nothing missing and nothing extra, on at least one project where the cop fires. If it fires on
  none, say so when you report.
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
- Edits are compared as RuboCop prints them: in source order, whatever order the Ruby makes them in. `wrap` is two
  insertions, and an insertion at the edge of a replaced range stays an edit of its own **(engine)**.

**Tree**

- `on_send` does not see `a&.b`; look for `alias on_csend on_send`. Likewise `on_numblock` and `on_itblock`.
- `==` on nodes in Ruby compares structure, not identity and not text.
- Nearly all examples target Ruby 2.7, where RuboCop uses the old parser. That seldom matters: of 31,168 examples
  below 3.3, RuboCop itself answers 18 differently with Prism, 16 of them in `Lint/AmbiguousRegexpLiteral`, and
  another 35 are not valid Ruby 3.3.
