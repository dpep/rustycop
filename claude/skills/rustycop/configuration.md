# rustycop: exceptions, config and the todo file

All of this works the same in RuboCop, whose docs have more:
[directives](https://docs.rubocop.org/rubocop/latest/usage/source_code_directives.html),
[configuration](https://docs.rubocop.org/rubocop/latest/configuration.html),
[todo files](https://docs.rubocop.org/rubocop/latest/usage/auto_gen_config.html).

**Loosening a rule is the user's decision**: switching a cop off, a higher `Max`, a new `Exclude`, another style, a
regenerated todo. Do it when asked, or propose it and wait. Tightening a rule, such as taking out a todo entry that your
fix made needless, is part of the fix.

## Keep a line on purpose

Always name the cop with its department, and give the reason after `--`. Take the narrowest form that fits:

```ruby
VALUES = "a b" # rubocop:disable Style/StringLiterals -- copied from the spec

# rubocop:disable-next Metrics/MethodLength, Metrics/AbcSize -- one flat list reads best
def routes
end

# rubocop:disable Layout/LineLength -- a table
ROWS = [].freeze
MORE = [].freeze
# rubocop:enable Layout/LineLength
```

- `disable-next` covers the whole statement below it. It needs a line of its own and no blank line after it.
- `todo` and `todo-next` do the same as `disable` and `disable-next`, for what should be fixed later.
- `disable-next` and `todo-next` need RuboCop 1.90. Before that, put `disable` at the end of the `def` line.
- Lint the file afterwards. A directive that hides nothing, or is misspelled, is an offense itself.
- `--display-suppressed` shows what directives hide. `--ignore-disable-comments` lints as if there were none.

## See what is in force

```sh
rustycop --explain Style/StringLiterals     # on or off, the settings, and the file and line that say so
rustycop --show-cops Style/StringLiterals   # all of its options, as YAML
rustycop --show-cops 'Style/*Quotes*'       # when you don't know the name
rustycop -L                                 # the files that get linted
```

Look before you change something, and again after it. A misspelled cop or style stops the run with exit code 2. A
misspelled option only gets a warning on stderr.

## Change a cop

In `.rubocop.yml`:

```yaml
Style/StringLiterals:
  EnforcedStyle: double_quotes   # --explain lists the choices
Metrics/MethodLength:
  Max: 20
Style/Documentation:
  Enabled: false
Style/GuardClause:
  Exclude:
    - 'lib/legacy/**/*'
```

- Change the entry that is there, rather than adding a second one for the same cop.
- `Style: {Enabled: false}` switches a department off. A cop with its own `Enabled: true` stays on.
- After a change of style, `rustycop --only Style/StringLiterals -f offenses` says how much code it affects.
- **New cops** are off and get announced until the config decides: `NewCops: enable` or `disable` under `AllCops`, or
  `Enabled` for each of them.

## Lists replace, they don't add up

An `Exclude` or `Include` replaces the one from RuboCop's defaults, a parent file or the todo file:

- `AllCops: Exclude` without the defaults has `vendor` and `node_modules` linted.
- An `Exclude` for a cop in `.rubocop.yml` drops the cop's list in the todo file, and those offenses are back.

To add to the list, have them merged:

```yaml
inherit_mode:
  merge:
    - Exclude
```

Files named on the command line are linted even if `AllCops: Exclude` has them, unless you add `--force-exclusion`.

## Config from elsewhere

```yaml
inherit_gem:
  our-style: rubocop.yml
inherit_from:
  - .rubocop_todo.yml
```

The file's own settings win, then `inherit_from` with the last one first, then `inherit_gem`. Don't edit a gem's file:
override it here. A `.rubocop.yml` in a directory replaces the one above it for the files there. To build on it, it
needs `inherit_from: ../.rubocop.yml`.

## The todo file

`.rubocop_todo.yml` lists old offenses, so that new ones stand out.

### After a fix: take out what is no longer needed

```sh
rustycop --report-unused-todo-entries app/models/user.rb
```

It checks the whole todo file, whatever file you name, and lists `Exclude` entries whose file has no such offense any
more. It never adds any. Exit code 1 means that there are some, or other offenses. It needs RuboCop 1.90 and takes some
seconds.

1. Delete the entries on the list that your work resolved. When an `Exclude` is empty, delete the cop's whole section
   with the comments above it.
2. Run it again. Your entries are gone from the list, and there is no new offense.

Tell the user of entries that were stale before, rather than mixing them into your change.

It doesn't judge the other kinds of entries, `Max`, `EnforcedStyle` and `Enabled: false`, and an older RuboCop doesn't
have it. There, if you think that you have fixed all offenses of a cop:

1. Delete the cop's section.
2. Run `rustycop --only Metrics/MethodLength` on the whole project.
3. If there are offenses left, put the section back. A lower `Max` that fits what is left is fine.

### Regenerating takes in everything

`rustycop --regenerate-todo` writes the whole file again, with every offense that there is now. **That also hides what
your edits just broke**, and it may turn a list of files into another `EnforcedStyle` or back. So only when the user
asks or agrees:

1. First run `rustycop` and fix what is new.
2. Run `rustycop --regenerate-todo`. It repeats the options that the file's header names.
3. Read `git diff .rubocop_todo.yml`. Each added entry is a rule that got looser. Show the user those.

Never combine it with `--only`: the file would then have those cops and lose all others.

`rustycop --auto-gen-config` makes the first todo file, and adds it to `.rubocop.yml`. That is the user's call too.
