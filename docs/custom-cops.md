# Custom cops

Write them in Ruby, as for RuboCop. RustyCop loads them from the same `require` and `plugins` in `.rubocop.yml`, and
nothing in them has to change. RuboCop's [guide](https://docs.rubocop.org/rubocop/development.html) and its specs apply.

## How a Ruby cop runs

RuboCop runs it at first, and RustyCop runs it from its source on the same files. With RuboCop 1.93.0, once both agree
on your whole project, later runs need Ruby only

- for files where the cop finds something, as RuboCop confirms that;
- for code that RustyCop can't judge.

```sh
rustycop --explain Acme/NoSleep    # who runs the cop, and why
rustycop --profile                 # the cops that still needed RuboCop, and for how many files
```

A cop keeps clear of Ruby more often if it

- looks at the node it is given, its children and its ancestors, and not at other files;
- names the methods it is for in `RESTRICT_ON_SEND`;
- describes code with `def_node_matcher`.

## Cops that compare files

A cop that remembers other files, as one that wants every class name to be unique, is only right if one process sees them
all. RuboCop inspects files in parallel and caches results, and so does RustyCop. For such a cop, add `--cache false`:
both then inspect one file after the other.

Use that in a run of its own, with `--only Acme/UniqueClass`, and keep the cache on for the other cops. Without it, every
run costs as much as the first.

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
- **Any order, `<a b>`, takes the first fit.** Of two terms that both fit a child, the first one gets it.
- **`^x` is the parent, and `` `x `` any node below.** The second looks at the whole subtree: prefer a path.
- **`_name` twice means the same code twice.** `_` alone is anything.

## Cops in Rust

Start in Ruby. Move a cop to Rust when it has to be as fast as the built-in ones. It is compiled into a program of your
own, which is RustyCop with one more plugin, and it needs a [Ruby class](#the-ruby-class) for RuboCop.

```rust
use rustycop::plugin::{Cop, CopDef, Cx, Interests, Node, Pattern, Plugin};
use rustycop::testing::check;

static SLEEP: Pattern = Pattern::new("(send {nil? (const nil? :Kernel)} :sleep $(int $_))");

// Options only. Threads share it, so what a cop learns about a file goes in `cx.state()`.
struct NoSleep {
    max: i64,
}

impl Cop for NoSleep {
    // Which nodes to call it for. Narrow is fast.
    fn interests(&self) -> Interests {
        Interests::patterns(&[&SLEEP])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((time, seconds)) = SLEEP.captures::<(Node, i64)>(node) else {
            return;
        };
        if seconds > self.max {
            cx.offense_with_fix(node, "Wait for what you need.", |fixer, _| {
                fixer.replace(node, format!("wait_for({})", time.source()));
            });
        }
    }
}

const DEFAULTS: &str = "
Acme/NoSleep:
  Description: Wait for what you need, and not for time to pass.
  Enabled: true
  Max: 1
";

fn plugin() -> Plugin {
    Plugin::new("rubocop-acme", "1.0", DEFAULTS).cop(CopDef::new("Acme/NoSleep", |config| {
        let max = config.limit("Max")?;
        Ok(NoSleep { max })
    }))
}

// The cop's test, with what `.rubocop.yml` would say.
let report = check(&plugin(), "Acme/NoSleep", "", "sleep 5\n").unwrap();
let fix = report.offenses[0].correction.as_ref().unwrap();
assert_eq!(fix.edits[0].replacement, "wait_for(5)");

let report = check(&plugin(), "Acme/NoSleep", "Acme/NoSleep: {Max: 9}", "sleep 5\n").unwrap();
assert!(report.offenses.is_empty());
```

### The Ruby class

RuboCop runs the same cop through a class without code, which asks your program. That happens in `rubocop` itself, in
editors, and for files that `rustycop -a` leaves to RuboCop. **Plain RuboCop needs your program**: without it, or if it
lacks the cop, RuboCop stops and says so. Build it in CI and wherever else RuboCop runs.

[examples/own_cops](../examples/own_cops) has all four files. The program's `main` is
`rustycop::cli::main_with(vec![plugin()])`. The others are:

```ruby
# cops.rb
require "rustycop/cop" # From the rustycop gem.

Rustycop::Cop.program = File.expand_path("target/release/acme-rustycop", __dir__)

module RuboCop
  module Cop
    module Acme
      class NoSleep < Rustycop::Cop; end
    end
  end
end
```

```yaml
# default.yml, which `plugin()` includes with `include_str!`
Acme/NoSleep:
  Description: Wait for what you need, and not for time to pass.
  Enabled: true
  Max: 1
```

```yaml
# .rubocop.yml
require: ./cops.rb
inherit_from: default.yml

Acme/NoSleep:
  Max: 2
```

- The program starts once per file, for all Rust cops together. RuboCop's cache holds until the program changes.
- `RUSTYCOP_PROGRAM` names another program than the one in the code.
- `rustycop` runs the Rust cop and ignores the class, except in files that RuboCop has to inspect alone.
- Cops that come as a gem keep `default.yml` in the gem's `config/`. If the plugin has the gem's name, the gem's file
  counts for both, and a cop that the gem lacks is named.

### Patterns

A pattern is compiled on first use, and `captures` gives what it captured as the types asked for. Ask for an `Option`
where the pattern lets an absent child through, and a `Vec` for `$...`. `SLEEP.matches(node)` is without captures.
`#helper?` is a function or pattern given to `Pattern::with_functions`, and `%name` a value given to `with`:

```rust
use rustycop::plugin::{Arg, Node, Pattern};

static CALL: Pattern = Pattern::new("(send nil? %banned ...)");

fn is_banned(node: Node, banned: &[&str]) -> bool {
    CALL.with(&[("banned", Arg::Names(banned))]).matches(node)
}
```

### Lines, comments and tokens

A cop about text has no nodes to ask for. It looks at the file in `on_start`:

```rust
use rustycop::plugin::{Cop, Cx, Interests, Span, TokenKind};

struct SpaceBeforeSemicolon;

impl Cop for SpaceBeforeSemicolon {
    // `cx.comments()` and `cx.source().code_lines()` are always there. Tokens have to be asked for.
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for pair in cx.tokens().windows(2) {
            let gap = Span::new(pair[0].span.end, pair[1].span.start);
            if pair[1].kind == TokenKind::Semicolon && !gap.is_empty() {
                cx.offense_with_fix(gap, "Space before a semicolon.", |fixer, _| fixer.remove(gap));
            }
        }
    }
}
```

Positions are bytes. `cx.column` counts characters, as RuboCop does.

### Good to know

- A cop that needs no pattern names its calls: `Interests::new().calls(&["sleep"])` is also for `a&.sleep`, and
  `sends` is not. `kinds(&[Kind::Def])` asks for a type of node.
- Two edits in one fix that undo each other panic. A panic loses the offense, and is reported with the line of the cop.
- `cx.hand_over` is for cops that have a Ruby version too. In others it fails the run and names the cop.
- Without its class, a cop runs only in `rustycop`. A command that RuboCop has to run as a whole then fails and names
  the cop. So does `-a` for each file that only RuboCop can correct.
- `plugin::support` has the helpers of the built-in cops. They may change in any release, and the rest of `plugin` only
  with the version number.
- [Porting a cop](porting-cops.md) has the traps, and what RuboCop's methods are called here.
