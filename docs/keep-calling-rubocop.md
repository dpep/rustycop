# Keep calling rubocop

`rubocop` can hand its run to RustyCop. Your team, scripts, hooks and CI go on running `rubocop`, and get RuboCop's
output and exit codes.

RustyCop is an early preview, so leave it off where a run decides what gets merged: see [CI](#ci).

## Set up

1. Add the gem to the Gemfile, **in the same group as `rubocop`**:

   ```ruby
   gem "rustycop", require: false
   ```

2. Run `bundle install`. On macOS and Linux that needs nothing else. Other systems compile the program, which takes
   [Rust](https://rustup.rs) and a C compiler.
3. Add this to [`.rubocop.yml`](https://docs.rubocop.org/rubocop/latest/configuration.html), or `rustycop/takeover` to
   the `require` that is there:

   ```yaml
   require: rustycop/takeover
   ```

The line also works in a config that others inherit, from a file or a gem. One line there switches on all the projects
that use it, and each of them needs the gem. Two places don't count: a `.rubocop.yml` in a subdirectory, unless RuboCop
is run there, and `.rubocop.yml` itself when `-c` names another file.

To try it alone, do steps 1 and 2, and set `RUBOCOP_OPTS="-r rustycop/takeover"` in your shell instead of step 3.

## Check that it's on

Run `bundle exec rubocop` in a terminal. The first line is:

```text
rustycop: running in place of RuboCop.
```

Scripts and CI don't get that line. There, run `bundle exec rubocop -f json`: `metadata` has a `rustycop_version` if
RustyCop did the work.

## Turn it off

| For | Do this |
|---|---|
| one run | `RUSTYCOP_TAKEOVER=off bundle exec rubocop` |
| one person | `export RUSTYCOP_TAKEOVER=off` in the shell's profile |
| everyone | remove `rustycop/takeover` from `.rubocop.yml`, and then the gem |

## What differs

- Error messages, such as for an unknown option, can be worded differently.
- In a terminal, RustyCop adds the line above, and a hint about `rustycop --explain` after a run with offenses.
- JSON has the `rustycop_version`.

## What stays with RuboCop

- Autocorrection with RuboCop before 1.93.0, and `--diff` and `--disable-uncorrectable`. Otherwise RustyCop corrects.
- `--lsp`, `--debug`, `--init`, `--version`, and runs that a RuboCop server answers.
- Programs that load RuboCop as a library, such as Ruby LSP, haml-lint and `RuboCop::RakeTask`.
- Cops that RustyCop doesn't have, your own included. It starts RuboCop for those and merges the results.

If the program is missing or can't start, RuboCop does the run and says why. The gem itself has to be installed, though:
without it, RuboCop can't load `rustycop/takeover` and exits with 2, even with `RUSTYCOP_TAKEOVER=off`.

## Versions

| RuboCop | What happens |
|---|---|
| 1.93.0 | RustyCop takes over |
| 1.88.0 to 1.92.3 | RustyCop takes over with fewer native cops, and only under `bundle exec rubocop` |
| any other | RuboCop does the run and says why |

## Speed

The gain is in repeated runs. First runs are slow either way, as RuboCop runs the cops that RustyCop lacks. Their
results are cached. These are CPU seconds, measured with a prototype on one machine, for two open-source Rails apps:

| | mastodon | discourse |
|---|---|---|
| nothing changed, RuboCop alone | 5.4 | 14.6 |
| nothing changed, handed over | 2.4 | 5.2 |
| one file edited, RuboCop alone | 6.0 | 13.8 |
| one file edited, handed over | 5.5 | 7.7 |

It gets faster as more cops are ported. RuboCop still has to start before it can hand over, which takes around half a second.
Running `rustycop` directly saves that.

## CI

While RustyCop is a preview, set `RUSTYCOP_TAKEOVER=off` in the job that guards merges. RuboCop then does that run
itself. The gem still has to be installed there. If CI skips Gemfile groups, check that it doesn't skip the one with
`rustycop`.

## Other tools

Tools that run the `rubocop` command get the handover too. The command lines of overcommit and guard-rubocop are part of our
tests. Editor plugins haven't been tried. To keep a tool on RuboCop, set `RUSTYCOP_TAKEOVER=off` in its environment.

## If something looks wrong

1. Run the same command again with `RUSTYCOP_TAKEOVER=off` and `--cache false`.
2. Run it with `--cache false` only.
3. If the two differ in anything but [the above](#what-differs), that's a bug. Please
   [open an issue](https://github.com/dpep/rustycop/issues) with both outputs, the code and the config.

Leave `RUSTYCOP_TAKEOVER=off` set until it's fixed.
