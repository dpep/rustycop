# Custom cops

Write them in Ruby, as for RuboCop. `rustycop` loads them from the same `require` and `plugins` in `.rubocop.yml`, and
nothing in them has to change. RuboCop's [guide](https://docs.rubocop.org/rubocop/development.html) and its specs apply.

## How a Ruby cop runs

RuboCop runs it at first. Meanwhile `rustycop` reads the cop's source and runs it on the same files. Once both agree on
your whole project, later runs need Ruby only for files where the cop finds something, as RuboCop confirms that, and for
code that `rustycop` can't judge.

```sh
rustycop --explain Acme/NoSleep    # who runs the cop, and why
rustycop --profile                 # the cops that still needed RuboCop, and for how many files
```

A cop keeps clear of Ruby more often if it

- looks at the node it is given, its children and its ancestors, and not at other files;
- names the methods it is for in `RESTRICT_ON_SEND`;
- describes code with `def_node_matcher`.

## Where patterns trip people up

A pattern matches here exactly when it does in rubocop-ast 1.54.

- **`send` is not `a&.b`.** That is a `csend`; `call` is either.
- **`nil` is the value, `nil?` an absent child.** `foo` is `(send nil? :foo)`, and `(send nil :foo)` is `nil.foo`.
- **All children count.** `(send nil? :puts)` has no argument. Add `...` for any number, or `_` for one.
- **A block is around its call.** `foo { }` is `(block (send nil? :foo) (args) nil?)`, and the `send` in it is matched
  on its own. With `_1` it is a `numblock`, with `it` an `itblock`; `any_block` is all three.
- **A body of one statement is that statement.** Two or more are in a `begin`.
- **`"a"` is a `str` but `"a#{b}"` a `dstr`.** `{str dstr}` is any string literal.
- **`%w[a b]`, `[a, b]` and `["a"]` are all `array`.** `foo(a: 1)` and `foo({ a: 1 })` both have a `hash`.
- **Any order, `<a b>`, takes the first fit.** There is no going back: of two terms that both fit a child, the first
  one gets it.
- **`^x` is the parent, and `` `x `` any node below.** The second looks at the whole subtree: prefer a path.
- **`_name` twice means the same code twice.** `_` alone is anything.

## Cops in Rust

For a cop that has to be as fast as the built-in ones. It is compiled into a program of your own, which is `rustycop` with
one more plugin: see [examples/with_plugin.rs](../examples/with_plugin.rs).

A cop in Rust uses the same patterns. One is compiled on first use, and `captures` gives what it captured as the types asked
for:

```rust
use rustycop::plugin::{Cop, Cx, Interests, Node, Pattern};

static SPLIT: Pattern = Pattern::new("(send $!nil? :split (str $_))");

struct SplitChars;

impl Cop for SplitChars {
    fn interests(&self) -> Interests {
        Interests::patterns(&[&SPLIT])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((text, separator)) = SPLIT.captures::<(Node, &str)>(node) else {
            return;
        };
        if separator.is_empty() {
            cx.offense_with_fix(node, "Use `chars`.", |fixer, _| {
                fixer.replace(node, format!("{}.chars", text.source()));
            });
        }
    }
}
```

Ask for an `Option` where the pattern lets an absent child through, and a `Vec` for `$...`. `SPLIT.matches(node)` is
without captures. `#helper?` is a function or pattern given to `Pattern::with_functions`, and `%name` a value given to
`with`:

```rust
use rustycop::plugin::{Arg, Node, Pattern};

static CALL: Pattern = Pattern::new("(send nil? %banned ...)");

fn is_banned(node: Node, banned: &[&str]) -> bool {
    CALL.with(&[("banned", Arg::Names(banned))]).matches(node)
}
```
