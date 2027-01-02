# RustyCop

A fast [RuboCop](https://github.com/rubocop/rubocop) replacement in Rust. It reads your existing config, works with your existing cops, and prints the same output.

**This is an early preview.** Try it and compare it with RuboCop, but don't put it in a merge gate yet.

## Install

In the Gemfile, in the same group as `rubocop`:

```ruby
gem "rustycop", require: false
```

Or on its own, with `gem install rustycop` or `cargo install rustycop --locked`.

The gem comes ready-built for macOS and Linux, on ARM and x86-64. Elsewhere, and with `cargo`, it compiles on your machine, which takes a recent [Rust toolchain](https://rustup.rs) and a C compiler.

If your `Gemfile.lock` was written on a Mac and CI runs Linux, add its platform: `bundle lock --add-platform x86_64-linux-gnu`.

## Use

Run `rustycop` where you would run `rubocop`:

```sh
rustycop
rustycop -a app/models
rustycop --changed                # only the files that differ from the last commit
rustycop --explain GuardClause    # what a cop does, and why it is on or off here
```

It reads the same `.rubocop.yml`, todo files, cops from gems and `rubocop:disable` comments, and has the same exit codes. Options and formats that it doesn't have itself, such as `--lsp` or `-f junit`, run your project's RuboCop. `rustycop --help` lists what it has.

### Or keep typing `rubocop`

`rubocop` can hand its run to RustyCop, so that nothing changes for your team, scripts, hooks and CI. Add this to `.rubocop.yml`:

```yaml
require: rustycop/takeover
```

Output and exit codes stay the same. If RustyCop can't run, RuboCop carries on and says why. `RUSTYCOP_TAKEOVER=off` turns it off.

[Keep calling rubocop](https://github.com/dpep/rustycop/blob/main/docs/keep-calling-rubocop.md) has the details: what stays with RuboCop, versions, speed and CI.

### Claude Code

A plugin for [Claude Code](https://code.claude.com/docs) lints what Claude edits, after each edit and when it is done. [Set it up](https://github.com/dpep/rustycop/blob/main/docs/claude-code.md).

## How it works

- **Most of RuboCop's cops run natively.** Each file is parsed once, these cops share one pass over it, and files run in parallel.
- **RuboCop runs the rest**, so your project needs it in its bundle. The results are cached: a repeated run with no changes doesn't start Ruby. The first run has to wait for RuboCop, so don't expect that one to be much faster.
- **RuboCop 1.93.0 is the reference.** 1.88.0 to 1.92.3 work too, with fewer native cops. With any other version, RuboCop runs the whole command.

## Custom cops

Yours work as they are. Write new ones in Ruby, as you would for RuboCop, or in Rust if they have to be as fast as the built-in ones. The plugin API for Rust is unstable. The [custom cops guide](https://github.com/dpep/rustycop/blob/main/docs/custom-cops.md) covers both.

## When the output differs

If RustyCop and RuboCop disagree, that's a bug. Please [open an issue](https://github.com/dpep/rustycop/issues) with:

- the smallest piece of Ruby that shows it, and the config for that cop
- what each tool printed
- the output of `rustycop -V` and `rubocop -V`

`rustycop --verify` looks for such differences in [your own code](https://github.com/dpep/rustycop/blob/main/docs/keep-calling-rubocop.md#check-it-on-your-own-code).

## License

[MIT](https://github.com/dpep/rustycop/blob/main/LICENSE.txt). Not affiliated with RuboCop.
