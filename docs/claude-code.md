# Claude Code

RustyCop can lint each Ruby file right after [Claude Code](https://code.claude.com/docs) edits it. Claude hears of the
offenses that its edit brought in, and fixes them while it is still at it. When Claude is done, the files that it edited
get a full check, RuboCop's part included.

Both look only at what Claude did: the files that it edited in this session, and of their offenses those that weren't
there before. `rustycop --changed` goes by git instead. It lints every file that differs from the last commit, your own
changes included, and reports all offenses in it.

[Install `rustycop`](../README.md#install), then add the plugin:

```sh
claude plugin marketplace add dpep/claude
claude plugin install rustycop@dpep
```

It brings the hooks for these checks, and a skill: how to fix offenses, allow one on purpose, change `.rubocop.yml`, and
shrink `.rubocop_todo.yml`. It is silent in a project without `.rubocop.yml`, so it can be on everywhere. If `rustycop`
is missing or too old, you hear how to get it, once per session.

Run `rustycop` once over the whole project. That run starts RuboCop, and the hook after an edit builds on what it found.

## After an edit

- **Only new offenses count.** What was in the file before the edit isn't mentioned.
- **Unfinished code is left alone.** An unused variable isn't mentioned, as the next edit may use it. The same goes for
  every cop that RuboCop sets to `AutoCorrect: contextual`. Syntax errors are.
- **It's silent** when there is nothing new, when the file is excluded or isn't Ruby, and in a project without
  `.rubocop.yml`.
- **It never changes a file**, and never starts RuboCop. What `rustycop -a` can correct is listed for the end.
- **It can miss something.** RuboCop doesn't confirm what it says, and cops that need RuboCop aren't asked. That is for
  the check at the end.

## When Claude is done

Claude Code calls `Stop` each time Claude ends its turn, also if it only answered a question.

- **It costs nothing if no Ruby file was edited** since the last check. Otherwise it can take some seconds, as it starts
  RuboCop where that has to confirm something or run a cop of its own.
- **It waits 8 seconds for RuboCop** at most. After that, Claude gets what is known without it, and you get the command
  for the full check.
- **Only the session's own edits count**, those of its subagents included. What was in a file before them isn't
  mentioned, and two sessions in one project don't hear of each other's files.
- **Claude gets one round** to fix what is left. Then it stops, whatever is still there.
- **It changes no file**, and a failure never keeps Claude from stopping: you see the message, Claude doesn't.
- **If you interrupt Claude**, there is no check. The next one has those edits too.

Edits that Claude makes by other means, such as `sed`, aren't noticed. Run `rustycop` before you commit, as always.

## Without the plugin

For the hooks alone, put this in the project's `.claude/settings.json`:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write",
        "hooks": [{ "type": "command", "command": "rustycop --claude-hook", "timeout": 5 }]
      }
    ],
    "Stop": [
      {
        "hooks": [{ "type": "command", "command": "rustycop --claude-hook", "timeout": 10 }]
      }
    ]
  }
}
```
