# Keep calling rubocop

`rubocop` can hand its run to `rustycop`, so that scripts, hooks and habits stay as they are. Add the gem to the
project's Gemfile, next to `rubocop`:

```ruby
gem "rustycop", group: :development, require: false
```

Then ask for it in a file named `.rubocop`, next to `.rubocop.yml`:

```text
-r rustycop/takeover
```

If `.rubocop` is a directory in your project, ask in `.rubocop.yml` instead. `--stdin` then stays with RuboCop.

```yaml
require: rustycop/takeover
```

To try it alone, set `RUBOCOP_OPTS="-r rustycop/takeover"`.

- **Is it on?** On a terminal, each run starts with `rustycop: running in place of RuboCop.` JSON output has a
  `rustycop_version`.
- **One run without it:** `RUSTYCOP_TAKEOVER=off rubocop`.
- **Output and exit codes are RuboCop's.** Only error messages can be worded differently.
- **RuboCop still has to start**, which takes around half a second. `rustycop` itself saves that.
- **RuboCop goes on, and says why,** if the program is missing or doesn't know this version of RuboCop. It knows 1.88.0
  to 1.93.0. Versions before 1.93.0 need `bundle exec rubocop`.
- **RuboCop keeps** autocorrection, `--lsp`, `--debug`, a running `--server`, and tools that load it as a library, such as
  Ruby LSP, haml-lint or `RuboCop::RakeTask`.
- **Tools that call `rubocop`** see no difference, such as overcommit and guard-rubocop.
