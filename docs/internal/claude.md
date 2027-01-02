# Claude Code integration: what is next

The hooks after an edit and at the end are there (D15 in [DESIGN.md](DESIGN.md)). [`claude/`](../../claude) is a draft
of a plugin that brings both, and the skill:

- `hooks/hooks.json` has the settings that [docs/claude-code.md](../claude-code.md) has to paste. It does nothing where
  there is no `rustycop`. The hook itself is silent in a project without `.rubocop.yml`, so the plugin can be on
  everywhere.
- `skills/rustycop/SKILL.md` is what Claude reads when a task is about linting. `configuration.md` beside it comes with
  the plugin too. Claude reads it only for exceptions, config and the todo file.
- `version` is the crate's, which a test checks. Claude Code updates a plugin when its version changes, so users get the
  skill along with the release that has the options it names, not with each commit.

To try it, `claude --plugin-dir claude` loads it for one session and installs nothing. `claude plugin validate --strict
claude` checks it.

The next pieces, in order of use:

**A marketplace** for the plugin. An entry in one that exists can point here with a `git-subdir` source and the path
`claude`, or this repository gets its own `.claude-plugin/marketplace.json`. Then docs/claude-code.md starts with the
install command. Who has pasted the settings takes them out again, or each hook runs twice. A command that writes the
settings would have to merge JSON that the user owns, to save one paste.

**Options that agents use on every run**, as
[RuboCop's page for agents](https://docs.rubocop.org/rubocop/latest/usage/ai_agents.html) has them. These hand the whole
command to RuboCop for now:

- `--changed` is a filter on the files found, from `git diff` and `git ls-files` with RuboCop's arguments. What takes
  care is the optional value, a revision or a path, and a run where a plugin adds files: that list needs the filter too.
- `--max-offenses-per-cop` is a counter in `cli/report.rs`, which sees files in order, and a line on stderr. What it
  holds back still counts for the exit status.
- `--display-only-safe-correctable` is a filter beside `--display-only-correctable`. For Ruby cops, `Corrections`
  already says which are safe.
- `--display-only-failed` is for `-f junit` only, which is RuboCop's. It stays there.

Each is small, and needs a comparison with RuboCop like any other option. `--explain`, `--display-suppressed` and
`--display-only-correctable` are native.

**Left out on purpose:**

- *A command that shrinks the todo file.* `--report-unused-todo-entries` lists the stale entries, and never adds one. It
  is RuboCop's for now; once `--changed` and the others are native, this is the next one for agents. It judges `Exclude`
  only, not `Max`, `EnforcedStyle` or `Enabled: false`.
- *A time budget, or a choice of cops.* What takes time is starting Ruby, not the number of cops. Without Ruby,
  everything that is known fits.
- *A daemon, or an MCP server* as RuboCop has. Loading config takes 20 ms. It would be worth it if that grew.
- *A hook for `Bash`*, which can change files too. The full check before a commit finds those.
