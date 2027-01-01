# rustycop development conventions

A drop-in RuboCop replacement in Rust. Read [docs/internal/DESIGN.md](docs/internal/DESIGN.md) before changing
anything structural; keep it in step with the code, in the same commit.

## Principles, in the order they win arguments

1. **Right before fast.** RuboCop 1.93.0 is the reference. A difference is a bug, or an entry with a reason in
   the known-differences file.
2. **Never skip silently.** A cop we can't run goes to RuboCop or is named in the output.
3. **One API.** Built-in cops import only `crate::plugin` and `cops::support`.
4. **The easy way to write a cop is the fast way.**

## Traps

- RuboCop counts characters; we store bytes. Convert only when reporting.
- `on_send` does not fire for `a&.b`: `sends()` and `calls()` differ on purpose.
- Fixes run on plain lint runs, because the correctable flag depends on them.
- `ruby-prism` is pinned to the version of the prism gem that the reference RuboCop loads. Move both together.
- Only `src/tree` may name Prism.
- rubocop-ast redefines methods of `Node` in its subclasses: `a.b = 1` is an `assignment?`, and `multiline?` asks a block only
  about its braces. `Node::is_assignment` and `Node::is_multiline` follow it. `Kind::ASSIGNMENTS` and `Interests::multiline()` don't.

## Working here

- `./script/check.sh` is the gate: format, clippy, tests. Run it as its own command and read its exit status.
- To see whether code compiles: `cargo check --all-targets`.
- Fixtures come from running RuboCop, never from our own output or by hand.
- This repo is public. No private paths, names or code. Nothing copied from nitrocop (no licence) or from
  AGPL projects' cops. Code adapted from MIT projects carries attribution.

## Improving how we work

From time to time, and whenever something feels slow or comes up twice, stop and look at the process itself: what do we
wait for, redo, or find out too late? Measure before changing anything, as the cause is rarely the obvious one. Fix it
for everyone, in the gate, a script or a doc, and not with a workaround of your own.
