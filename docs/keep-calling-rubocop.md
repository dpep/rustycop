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
3. Add this to `.rubocop.yml`. If it has a `require` already, add `rustycop/takeover` to that.

   ```yaml
   require: rustycop/takeover
   ```

To try it alone, skip step 3 and set `RUBOCOP_OPTS="-r rustycop/takeover"` in your shell.

The line also works in a config that others inherit, from a file or a gem. Each project that inherits it needs the gem.
It doesn't count in the `.rubocop.yml` of a subdirectory, unless you run `rubocop` there, nor if `-c` names another
file.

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
- In a terminal, RustyCop adds the line above, notes on what RuboCop ran, and a hint about `rustycop --explain` after a
  run with offenses.
- JSON has the `rustycop_version`.

## What stays with RuboCop

- `--lsp`, `--debug`, `--init`, `--version`, `--diff` and `--disable-uncorrectable`.
- Autocorrection with RuboCop before 1.93.0.
- Runs that a RuboCop server answers.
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

The gain is in repeated runs. A first run is slow either way, as RuboCop runs the cops that RustyCop lacks. Their
results are cached. These are CPU seconds on one machine, for two open-source Rails apps:

| | mastodon | discourse |
|---|---|---|
| nothing changed, RuboCop alone | 10 | 14 |
| nothing changed, handed over | 1.6 | 3.4 |
| one file edited, RuboCop alone | 10 | 15 |
| one file edited, handed over | 3.0 | 3.6 |

RuboCop has to start before it can hand over, which takes around half a second. Running `rustycop` directly saves that.

## CI

While RustyCop is a preview, set `RUSTYCOP_TAKEOVER=off` in the job that guards merges. RuboCop then does that run
itself. The gem still has to be installed there. If CI skips Gemfile groups, check that it doesn't skip the one with
`rustycop`.

Run RustyCop next to it, in a job that isn't a required check:

```yaml
name: RustyCop
on:
  push: {branches: [main]}
  pull_request:
  schedule: [{cron: "0 3 * * *"}]
permissions: {contents: read}
env:
  RUBOCOP_CACHE_ROOT: ${{ github.workspace }}/tmp/rubocop_cache

jobs:
  lint:
    if: github.event_name != 'schedule'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: ruby/setup-ruby@v1
        with: {bundler-cache: true}
      - uses: actions/cache/restore@v6
        id: cache
        with:
          path: tmp/rubocop_cache
          key: rustycop-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Gemfile.lock', '.rubocop*.yml', '.ruby-version') }}-${{ github.sha }}
          restore-keys: rustycop-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Gemfile.lock', '.rubocop*.yml', '.ruby-version') }}-
      - run: bundle exec rustycop
      - uses: actions/cache/save@v6
        if: ${{ !cancelled() && github.ref == 'refs/heads/main' }}
        with:
          path: tmp/rubocop_cache
          key: ${{ steps.cache.outputs.cache-primary-key }}
```

In a container on Linux, RustyCop starts fewer RuboCop workers if memory is short: about 10 with 2 GB. To set the number
yourself, use `PARALLEL_PROCESSOR_COUNT`. `--profile` says how many ran. Where RuboCop does the run itself, it ignores
memory, so set the variable there.

Without `.ruby-version`, name the Ruby version in `ruby-version` of `setup-ruby`. Keep `tmp` out of git.

### Keep the cache between jobs

- **Only main writes it.** Pull requests restore it. The cache holds results, so whoever can write it can turn a red run
  green. That is so with RuboCop's cache too.
- **The key only decides how much is reused.** Results are looked up by the content of the files, config and gems, so an
  old cache is safe. A new commit takes the last one of main.
- **Keep the paths the same.** In another directory nothing is reused, and gems in another place start RuboCop once.
  New file times don't matter.
- It takes about 5 KB for each Ruby file.

### What to lint

- **Lint everything, not `--changed`.** That is for people and hooks. A change to one file can matter in others.
- **Jobs that share the work** can split it by directory. But only a run of the whole project lets RustyCop take on cops
  that are written in Ruby, so splitting can cost more than it saves.
- **Exit code 2 must fail the job.** It means that the code wasn't checked, such as when RuboCop can't start.
- **Cops that remember other files** need a run of their own, see [custom cops](custom-cops.md).

To go back, set `RUSTYCOP_TAKEOVER=off` for the job, or for all of CI. That needs no commit, and RuboCop has its own
results still if it used the same cache directory.

### Compare every night

[`--verify`](#check-it-on-your-own-code) compares the whole project with RuboCop. Add this to the same file:

```yaml
  verify:
    if: github.event_name == 'schedule'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: ruby/setup-ruby@v1
        with: {bundler-cache: true}
      - uses: actions/cache/restore@v6
        with:
          path: tmp/rubocop_cache
          key: rustycop-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Gemfile.lock', '.rubocop*.yml', '.ruby-version') }}-${{ github.sha }}
          restore-keys: rustycop-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Gemfile.lock', '.rubocop*.yml', '.ruby-version') }}-
      - run: bundle exec rustycop --verify
```

It restores the cache of the lint job, as that is part of what it checks. It never saves one.

## Other tools

Tools that run the `rubocop` command get the handover too. Our tests cover the command lines of overcommit and
guard-rubocop. Editor plugins are untested. To keep a tool on RuboCop, set `RUSTYCOP_TAKEOVER=off` in its environment.

## Check it on your own code

```sh
rustycop --verify                  # the whole project
rustycop --verify app lib          # or what you usually pass
```

This runs your RuboCop with RustyCop out of the way, then RustyCop with its cache as it is and without one. It compares
the exit code, the files, the errors, and each offense down to its correction. Offenses that directives disable count
too, with RuboCop 1.93.0.

| Exit code | Meaning |
|---|---|
| 0 | the same |
| 1 | something differs: each difference is listed, with commands that show it |
| 2 | it couldn't compare, as when RuboCop fails on its own |

- **It is slow.** RuboCop runs without its cache, and so inspects one file after the other. That is the only way in which
  its answer doesn't depend on chance if a cop remembers other files. If one finds something else when RuboCop works in
  parallel, `--verify` names the cop and leaves it out.
- **"The same" covers the cops that found something.** In a clean project most cops find nothing, and for those there was
  nothing to compare. It says how many, and `--verify-names` lists them.
- **A cache counts only if it has something.** The first run on a machine has nothing to check there, and says so.
- **No file of your project changes.** RustyCop's cache fills, as in any run.

In CI, give it [a job of its own](#compare-every-night) that doesn't block merges.

### If something differs

Set `RUSTYCOP_TAKEOVER=off` until it's fixed, or use `--cache false` if only the run with the cache differs. Then
[open an issue](https://github.com/dpep/rustycop/issues) with the file that this writes:

```sh
rustycop --verify --verify-report report.json
```

It has versions, the names of options and public cops, and what kind of difference there was. Source, messages, paths and
the names of your own cops stay out: those are `custom-1` and so on. Nothing is sent for you. If you can share the code
in question, add it to the issue.
