# Claude Code

`rustycop` can lint each Ruby file right after [Claude Code](https://code.claude.com/docs) edits it. Claude hears of the
offenses that its edit brought in, and fixes them while it is still at it.

Put this in the project's `.claude/settings.json`:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write",
        "hooks": [{ "type": "command", "command": "rustycop --claude-hook", "timeout": 10 }]
      }
    ]
  }
}
```

Then run `rustycop` once over the whole project. That run starts RuboCop, and the hook builds on what it found.

- **Only new offenses count.** What was in the file before the edit isn't mentioned.
- **Unfinished code is left alone.** An unused variable isn't mentioned, as the next edit may use it. The same goes for
  every cop that RuboCop sets to `AutoCorrect: contextual`. Syntax errors are.
- **It's silent** when there is nothing new, when the file is excluded or isn't Ruby, and in a project without
  `.rubocop.yml`.
- **It never changes a file**, and never starts RuboCop. What `rustycop -a` can correct is listed for the end.
- **It can miss something.** RuboCop doesn't confirm what it says, and cops that need RuboCop aren't asked. Run `rustycop`
  before you commit, as always.
