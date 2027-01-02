# RustyCop development conventions

A drop-in RuboCop replacement in Rust.

## Where to read

| For | Read |
|---|---|
| anything structural | [DESIGN.md](docs/internal/DESIGN.md). Keep it in step with the code, in the same commit |
| a cop | [porting-cops.md](docs/porting-cops.md); for one outside this repo, [custom-cops.md](docs/custom-cops.md) |
| fixtures, and what records them | [tests/fixtures/README.md](tests/fixtures/README.md) |
| a new version of RuboCop or of a gem | [rubocop-releases.md](docs/internal/rubocop-releases.md) |
| the hooks and the skill in `claude/` | [claude-plugin.md](docs/internal/claude-plugin.md) |
| a release of ours | [releasing.md](docs/internal/releasing.md) |

## Principles, in the order they win arguments

1. **Right before fast.** RuboCop 1.93.0 is the reference. A difference is a bug, or an entry with a reason in
   `tests/fixtures/known-differences.tsv`.
2. **Never skip silently.** A cop we can't run goes to RuboCop or is named in the output.
3. **One API.** Built-in cops get nothing that plugin authors don't: they import only `crate::plugin` and
   `cops::support`.
4. **The easy way to write a cop is the fast way.** Slow choices are spelled out.

## Traps

- RuboCop counts characters; we store bytes. Convert only when reporting.
- `on_send` does not fire for `a&.b`: `sends()` and `calls()` differ on purpose.
- Fixes run on plain lint runs, because the correctable flag depends on them.
- `ruby-prism-sys` is pinned to the version of the prism gem that the reference RuboCop loads. Move both together.
- Only `src/tree` may name Prism.
- rubocop-ast redefines methods of `Node` in its subclasses: `a.b = 1` is an `assignment?`, and `multiline?` asks a
  block only about its braces. `Node::is_assignment` and `Node::is_multiline` follow it. `Kind::ASSIGNMENTS` and
  `Interests::multiline()` don't.

## Working here

- `./script/check.sh` is the gate: format, clippy, tests. Run it as its own command and read its exit status.
- To see whether code compiles: `cargo check --all-targets`.
- Fixtures come from running RuboCop, never from our own output or by hand.
- This repo is public. No private paths, names or code. Nothing copied from nitrocop (no licence) or from
  AGPL projects' cops. Code adapted from MIT projects carries attribution.

## Improving how we work

At milestones, and whenever something is slow or comes up twice, look at the process itself: what do we wait for, redo,
or find out too late? Measure before changing anything; the cause is often not the obvious one. Fix it where everyone
benefits (the gate, a script, a doc), not with a private workaround.
