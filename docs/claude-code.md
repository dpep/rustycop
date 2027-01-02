# Claude Code

RustyCop can lint each Ruby file right after [Claude Code](https://code.claude.com/docs) edits it. Claude hears of the
offenses that its edit brought in, and fixes them while it is still at it. When Claude is done, the files that it edited
get a full check, RuboCop's part included.

## Set up

1. [Install `rustycop`](../README.md#install) where Claude Code can find it on its `PATH`, for instance with
   `gem install rustycop`.
2. Add the plugin:

   ```sh
   claude plugin marketplace add dpep/claude
   claude plugin install rustycop@dpep
   ```

3. Run `rustycop` once over the whole project. That run starts RuboCop, and the check after an edit builds on what it
   found.

The plugin brings the two checks, and a skill: how to fix offenses, allow one on purpose, change `.rubocop.yml`, and
shrink `.rubocop_todo.yml`. It is silent in a project without `.rubocop.yml`, so it can be on everywhere. If `rustycop`
is missing or too old, you hear how to get it, once per session.

## What it looks at

Only what Claude did: the files that it edited in this session, its subagents included, and only offenses that weren't
there before. Two sessions in one project don't hear of each other's files. It never changes a file.

It doesn't notice edits by other means, such as `sed`. So run `rustycop --changed` before you commit. That goes by git:
it lints every file that differs from the last commit, your own changes included, and reports all offenses in it.

## After an edit

- **It's quick**, as it never starts RuboCop.
- **It can miss something, or be wrong.** Cops that need RuboCop aren't asked, and RuboCop doesn't confirm what it says.
  That is for the check at the end.
- **Unfinished code is left alone.** An unused variable isn't mentioned, as the next edit may use it. The same goes for
  every cop that RuboCop sets to `AutoCorrect: contextual`. Syntax errors are.
- **It's silent** when there is nothing new, and when the file is excluded or isn't Ruby.

## When Claude is done

- **It costs nothing if no Ruby file was edited** since the last check. Otherwise it can take some seconds, as it starts
  RuboCop where that has to confirm something or run a cop of its own.
- **It waits 8 seconds for RuboCop** at most. After that, Claude gets what is known without it, and you get the command
  for the full check.
- **Claude gets one round** to fix what is left. Then it stops, whatever is still there.
- **A failure never keeps Claude from stopping.** You see the message, Claude doesn't.
- **If you interrupt Claude**, there is no check. The next one has those edits too.

## Without the plugin

For the checks alone, put this in the project's `.claude/settings.json`:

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
