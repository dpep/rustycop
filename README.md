# rustycop

A fast [RuboCop](https://github.com/rubocop/rubocop) replacement in Rust. It reads your existing config and works with your existing cops.

**This is an early preview.** Try it and compare it with RuboCop, but don't put it in a merge gate yet.

## Install

As a gem:

```sh
gem install rustycop
```

Or in a Gemfile:

```ruby
gem "rustycop", group: :development, require: false
```

As a crate:

```sh
cargo install rustycop --locked
```

The gem comes ready-built for macOS and Linux, on ARM and x86-64. Elsewhere, and as a crate, it compiles on your machine, which takes a recent [Rust toolchain](https://rustup.rs) and a C compiler.

If your `Gemfile.lock` was written on a Mac and CI runs Linux, add its platform: `bundle lock --add-platform x86_64-linux-gnu`.

## Use

Run `rustycop` where you would run `rubocop`:

```sh
rustycop
rustycop app/models --only Style/StringLiterals
rustycop --format json
rustycop --explain GuardClause    # what a cop does, and why it is on or off here
```

It reads the same `.rubocop.yml`, todo files, cops from gems and `rubocop:disable` comments. It prints the same output and has the same exit codes. Options and formats that it doesn't have itself, such as `--lsp` or `-f junit`, run your project's RuboCop. `rustycop --help` lists what it has.

## Keep typing `rubocop`

You don't have to change a command to use it. There are two ways to run it:

- **`rustycop`** is the fastest.
- **`rubocop`, which hands its run to RustyCop**, changes nothing for your team, scripts, hooks and CI.

The second takes two lines. In the Gemfile, in the same group as `rubocop`:

```ruby
gem "rustycop", require: false
```

And in [`.rubocop.yml`](https://docs.rubocop.org/rubocop/latest/configuration.html):

```yaml
require: rustycop/takeover
```

- **It's opt-in.** Without that second line, `rubocop` is just RuboCop.
- **Output and exit codes stay the same.** Only error messages can be worded differently, and a terminal shows a line that says RustyCop is running.
- **RuboCop carries on** if the program is missing or can't run, and says why.
- **`RUSTYCOP_TAKEOVER=off` turns it off**, for one run or for good.

With nothing changed since the last run, it took less than half of RuboCop's CPU time on two open-source Rails apps. First runs are slow either way: see [the measurements](https://github.com/dpep/rustycop/blob/main/docs/keep-calling-rubocop.md#speed).

[Keep calling rubocop](https://github.com/dpep/rustycop/blob/main/docs/keep-calling-rubocop.md) has the setup in full, versions, CI and what stays with RuboCop.

## Claude Code

A plugin for [Claude Code](https://code.claude.com/docs) lints what Claude edits, right after each edit and again when it is done. [Set it up](https://github.com/dpep/rustycop/blob/main/docs/claude-code.md).

## How it works

- **Most of RuboCop's cops run natively.** Each file is parsed once, all native cops share one pass over it, and files run in parallel. `rustycop --explain COP` says who runs a cop.
- **RuboCop runs the rest**, your custom cops included. The results are cached, so a repeated run with no changes doesn't start Ruby.
- **Your project needs RuboCop in its bundle.** The first run has to wait for it, so don't expect that one to be much faster.
- **RuboCop 1.93.0 is the reference.** 1.88.0 to 1.92.3 are supported too, with fewer native cops. With any other version, RuboCop runs the whole command.
- **`-a`, `-A` and `-x` correct files natively where they can.** A file that a cop without a native version may correct goes to RuboCop, and the result is the same. Corrected files are replaced in one step, and never if they changed in the meantime.

## Custom cops

Write them in Ruby, as you would for RuboCop. The ones you have need no changes. On RuboCop 1.93.0, `rustycop` can also run such a cop itself, once the two have agreed on your whole project. RuboCop still confirms what it finds.

There is also a plugin API for cops in Rust. It's unstable, so expect it to change. The [custom cops guide](https://github.com/dpep/rustycop/blob/main/docs/custom-cops.md) covers both.

## When the output differs

If `rustycop` and RuboCop disagree, that's a bug. Please [open an issue](https://github.com/dpep/rustycop/issues) with:

- the smallest piece of Ruby that shows it, and the config for that cop
- what each tool printed
- the output of `rustycop -V` and `rubocop -V`

## License

[MIT](https://github.com/dpep/rustycop/blob/main/LICENSE.txt). Not affiliated with RuboCop.
