---
name: rustycop
description: Lint and correct Ruby with the `rustycop` CLI, a fast RuboCop replacement that reads the same `.rubocop.yml`. Use to check the Ruby files you changed, to correct offenses, to find out what a cop wants and why it is on here, to keep a line on purpose, or to change `.rubocop.yml` and `.rubocop_todo.yml`. Use it where you would run `rubocop`, in a project that has rustycop.
---

# rustycop

Takes `rubocop`'s options and gives its output and exit codes, faster. What agents
need most is below; RuboCop's [guide for agents](https://docs.rubocop.org/rubocop/latest/usage/ai_agents.html) has more, and
holds here but for the options that this page says to do without.

## When to run what

```sh
git diff --name-only --diff-filter=d -z HEAD -- '*.rb' | xargs -0r rustycop --force-exclusion   # what you changed
rustycop -a app/models/user.rb       # correct what is safe to correct
rustycop -f offenses                 # the whole project: a count per cop
rustycop --only Style/For            # then one cop at a time
rustycop --explain Style/For         # what a cop wants, and why it is on or off here
```

- **While you edit**, leave linting to the hooks if there are any. They tell you of your own edits only.
- **Name new files yourself**: git doesn't list those it doesn't track yet.
- **When the edits are done**, run `-a` on the files you changed, read them again, and fix what is left by hand. Not in
  between: it rewrites files that you are about to edit.
- **Don't use `-A` unless asked.** It may change what the code does.
- **`--no-fallback` never starts Ruby**, so it always answers fast. It names the cops that it couldn't run. Use it for a quick
  look, not as the last check.

A run can take some seconds, as cops that exist only in Ruby start RuboCop. The next run knows the results. `--changed`,
`--max-offenses-per-cop` and `--server` always start RuboCop, so do without them.

## Exit codes

- **0**: no offenses, or none left after `-a`
- **1**: offenses, or a file or cop that failed; stderr has the failures
- **2**: no result, because of an option, the config or a missing RuboCop; stderr says what to do

## Reading results

`-f emacs` prints a line per offense: `path:line:column: severity: [Correctable] Cop/Name: message`. For a script, `-f json`
has `files[].offenses[]` with `cop_name`, `message`, `correctable` and `location.start_line`. `summary.cops_not_run` is there
only if some cops didn't run.

## Don't silence a cop to get rid of an offense

- Fix the code. If the message is unclear, run `--explain`.
- Where the code is right as it is, switch the cop off for that line only, with the reason after `--`, and tell the user:
  `# rubocop:disable Style/For -- twice as fast here`
- Loosening `.rubocop.yml` or `.rubocop_todo.yml` is the user's decision. Don't regenerate the todo file on your own: it takes
  in every new offense, your own included.
- If you have fixed what a todo entry was for, take the entry out.

**Before you write a directive for more than a line, change the config or touch the todo file, read
[configuration.md](configuration.md).**
