# When RuboCop releases a version

rustycop mirrors one RuboCop, the reference, named in `src/versions.rs`. Other versions are served by what was compared
with it, and the record of that is `src/versions.tsv`. DESIGN.md D13 has the reasons.

You need Ruby 3.4 and the network. All work happens in `target/versions`, which may be deleted at any time.

## See what changed

```sh
script/versions.py 1.94.0 --files paths.txt
```

`paths.txt` lists Ruby files of real projects, one per line; some thousands are plenty. They are asked about
as they are, and with some lines changed at random. Without the list only the specs' inputs are asked about.

The report starts with the cops that differ, those we have ported first, each marked with `*`. Under each
is the kind of difference and a spec or file that shows it. `other code` names what changed in the code that the cop
runs; if that is all, no input showed a difference, and you have to read the change. After that come cops that the
changelog names although nothing differs. Read those entries for the marked ones, since a spec may not show such a change. Most are about how
corrections of two cops get along.

This also puts the release in `src/versions.tsv`, so that projects on it use rustycop for what is the same. Check the
rest of a run there, and then commit the table:

```sh
cargo build --release
script/versions.py --try 1.94.0
```

`--try` runs small projects in every format. If RuboCop's insides moved, it is `src/fallback/shim.rb` that fails.

## Move the reference

1. Set the version in `src/versions.rs`, the gems in `script/record/Gemfile`, and `ruby-prism-sys` in `Cargo.toml` to
   match the prism gem. After that one, run `script/tree/generate_syntax.py`. `rg -l '1\.93\.0'` finds the other places
   that name the version, such as `lib/rustycop/takeover.rb`.
2. Copy `default.yml` and `obsoletion.yml` from RuboCop's `config` to `src/config/data`.
   `WRITE_DEFAULTS=1 cargo test compact` makes `default.txt` of it, which is what the program loads. Run
   `tests/config/cops.rb` for `cops.tsv` and `script/explain/docs.rb` for `docs.txt`, with the new RuboCop in the bundle.
3. `script/record.sh target/versions/1.94.0/rubocop` records the specs. The other recordings in `tests` name their
   command in their first lines.
4. `cargo test` now fails for the cops marked with `*`, and for what changed in config, directives and formats. Port the
   differences; don't keep the old behavior beside the new one.
5. Compare the older versions with the new reference, as the table is empty until then:
   `script/versions.py 1.93.0 1.92.3 ... --files paths.txt`. What the versions were asked before is used again.

## Change the comparison

`script/versions_test.py` checks what counts as the same code. Run it after changing `script/record/code.rb`.

## Add a cop

The comparison covers all of RuboCop's cops, ported or not, so a port that is right for the reference is used on every
version where the table has the cop. A port by itself changes nothing there. Examples that you wrote in
`tests/fixtures/ours` can: a version that answers one differently must lose its claim for that cop. Before they get to
main, ask the versions about them, which takes each a few seconds of CPU:

```sh
script/versions.py --examples
```

The gate prints a note with the cops whose examples were not asked about. It goes on, so that a branch can wait with
this until its last commit. Commit the table with the cops. A claim can only be added by a full comparison.

## When a gem with cops of ours releases a version

Its cops rest on two versions, so each pair is compared with the newest gem on the reference RuboCop, and the record is
`src/versions/rubocop-rspec.tsv`. Name the RuboCops that projects may have with it:

```sh
script/versions.py --gem rubocop-rspec 3.11.0+1.93.0 3.11.0+1.92.3 --files paths.txt
script/versions.py --gem rubocop-rspec --examples
```

If the report has nothing but `other code` for a cop, read that code in both versions. Where it was only written in
another way, add a line to `script/record/equivalent.tsv` with both hashes, which `target/versions/PAIR/code-*.json` has,
and the reason. Never do that for code that does something else, even if you find no input that shows it.

To move the reference, set the gem's version in `src/versions.rs` and `script/fuzz/Gemfile`, and run
`script/record_gem.sh rubocop-rspec <checkout>`. Then compare the older pairs again, as above.

## Add an older version

`script/versions.py 1.85.0 --files paths.txt`, and `--try`. If its specs fail while they are recorded,
`script/record/hook.rb` doesn't suit their helpers; the failure names the spec.

A version whose default format differs is left out of the table, as 1.86.1 is.
