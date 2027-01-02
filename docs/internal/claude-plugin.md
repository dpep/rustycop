# The Claude Code plugin

[`claude/`](../../claude) is the plugin: the hooks after an edit and at the end, and the skill. What the hooks do and
why is D15 in [DESIGN.md](DESIGN.md), and [docs/claude-code.md](../claude-code.md) is for users.

- `hooks/hooks.json` has the same hooks as the settings in docs/claude-code.md, which a test checks. The
  hook is silent in a project without `.rubocop.yml`, so the plugin can be on everywhere.
- `hooks/rustycop.sh` runs it. If `rustycop` is missing (status 127, as from rbenv's shim too) or doesn't know the
  option (2, which would go to Claude), it tells the user how to get it. That is a `systemMessage`, which Claude doesn't
  see.
- `skills/rustycop/SKILL.md` is what Claude reads when a task is about linting. `configuration.md` beside it comes with
  the plugin too. Claude reads it only for exceptions, config and the todo file.
- `version` is the crate's, which a test checks. Claude Code updates a plugin when its version changes, so users get the
  skill along with the release that has the options it names, not with each commit.

To try it, `claude --plugin-dir claude` loads it for one session and installs nothing. `claude plugin validate --strict
claude` checks it.

## The marketplace entry

The plugin is in the marketplace `dpep` ([dpep/claude](https://github.com/dpep/claude)) from 0.0.3 on. Its entry goes
into the `plugins` of `.claude-plugin/marketplace.json` there, once that release is out:

```json
{
  "name": "rustycop",
  "source": { "source": "git-subdir", "url": "https://github.com/dpep/rustycop.git", "path": "claude" },
  "description": "Lints the Ruby that Claude writes, via RustyCop (github.com/dpep/rustycop), a fast RuboCop in Rust. Claude hears of new offenses right after an edit, and gets a full check when it is done. Skill plus two hooks; needs the rustycop binary."
}
```

There is no `ref`, so the entry stays as it is from one release to the next. But then a new install gets the skill of
`main`, also if the program is the last release. Until that is solved, the skill and the hooks may only name what is
released, and what is waiting stands here:

- *`--verify`*, for after `## When to run what` in SKILL.md: If an offense seems to be missing or wrong, and the user
  wants to know whether RuboCop agrees, run `rustycop --verify FILE`. It starts RuboCop more than once, so don't run it
  on the whole project unasked.

The way out is a branch `released`, which the last job of `release.yml` moves to the tag, and `"ref": "released"` in the
entry. A `ref` with the version would need a commit in the marketplace for each release, which is easy to forget.

To try an entry, put it into a marketplace of your own, a directory with a `.claude-plugin/marketplace.json`. Point
`url` to your checkout (`file://…`) and `ref` to your branch. With a `CLAUDE_CONFIG_DIR` of its own, nothing of yours
changes:

```sh
export CLAUDE_CONFIG_DIR=/tmp/claude-trial
claude plugin marketplace add /path/to/the/marketplace
claude plugin install rustycop@its-name
claude plugin details rustycop
```

## Left out on purpose

- *A command that shrinks the todo file.* `--report-unused-todo-entries` lists the stale entries, and never adds one.
  Claude deletes them. It judges `Exclude` only, not `Max`, `EnforcedStyle` or `Enabled: false`.
- *A time budget, or a choice of cops.* What takes time is starting Ruby, not the number of cops. Without Ruby,
  everything that is known fits.
- *A daemon, or an MCP server* as RuboCop has. It would save loading the config, which is too fast to matter.
- *`--display-only-failed`*, the one option on [RuboCop's page for
  agents](https://docs.rubocop.org/rubocop/latest/usage/ai_agents.html) that isn't native. It is for `-f junit` only,
  which is RuboCop's.
- *A hook for `Bash`*, which can change files too. The full check before a commit finds those.
