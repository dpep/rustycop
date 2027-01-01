# Custom cops

A cop of your own can be a few lines of YAML: a [NodePattern](https://docs.rubocop.org/rubocop-ast/node_pattern.html),
which is what RuboCop's cops use, and a message. If you have the cop in Ruby, paste its pattern. What a pattern can't
say is written [in Rust](#when-to-write-rust).

`rustycop` does not read rule files yet. Until it does, run them from a checkout of this repository:

```sh
cargo run --release --example rules -- rules.yml                  # each cop on its own examples
cargo run --release --example rules -- rules.yml ~/app < files    # all cops on files of ~/app
```

`files` has a path on each line, relative to `~/app`.

## A first rule

```yaml
Acme/NoSleep:
  message: "Don't sleep in tests; use `travel_to`."
  pattern: "(send {nil? (const nil? :Kernel)} :sleep ...)"
  path: "spec/**/*_spec.rb"
  examples:
    bad:
      - sleep 5
      - Kernel.sleep(0.1)
    good:
      - travel_to(now) { visit "/" }
      - robot.sleep 5
```

The name is `Department/Name`. The offense is at the node that the pattern matches. The examples are the rule's tests:
each `bad` one must give an offense and no `good` one may.

To see what code looks like to a pattern, write it as a `bad` example. When nothing matches, the failure shows the
tree:

```text
rules.yml:7:9: no offense: `pattern` matches nothing in this code, which is
  (send nil :sleep
    (int 5))
```

## From a Ruby cop

This is a cop of rubocop-discourse (MIT, Copyright (c) 2019 Civilized Discourse Construction Kit, Inc.), without its
module lines:

```ruby
class NoDirectMultisiteManipulation < Base
  MSG = "Use `type: :multisite` example setting instead of modifying `Rails.configuration.multisite`."

  def_node_matcher :multisite_setter?, <<-MATCHER
    (send (send (const nil? :Rails) :configuration) :multisite= _)
  MATCHER

  def on_send(node)
    return unless multisite_setter?(node)
    add_offense(node, message: MSG)
  end
end
```

And as a rule:

```yaml
Discourse/NoDirectMultisiteManipulation:
  message: "Use `type: :multisite` example setting instead of modifying `Rails.configuration.multisite`."
  pattern: "(send (send (const nil? :Rails) :configuration) :multisite= _)"
  path: "**/spec/**/*"
  examples:
    bad: "Rails.configuration.multisite = true"
    good: "Rails.configuration.multisite"
```

| In Ruby | In the rule |
|---|---|
| `MSG`, `format(MSG, name: …)` | `message`, with `{1}` or `{_name}` in it |
| `def_node_matcher`, `on_send`, `on_block`, `RESTRICT_ON_SEND` | `pattern`. Its outermost term decides which nodes are tried, so name the methods there |
| `add_offense(node.loc.selector)`, `add_offense(argument)` | `at: selector`, `at: 1` |
| `node.each_ancestor(:class).any?` | `within: class` |
| `Include`, `Exclude` in `default.yml` | `path`, `not_path` |
| `return if name =~ /…/` | a regexp in the pattern, or `source` |
| `corrector.replace(node, "…")` | `fix: "…"` |
| a matcher that calls another, `#helper?` | `define` |
| `if … elsif` with another message each | a list of rules |

## Keys

### `message`, `pattern` and `severity`

`message` and `pattern` are required. A `pattern` may be a list, of which any one is enough. `severity` is `info`,
`refactor`, `convention`, `warning`, `error` or `fatal`; `Severity` in the config wins over it.

In `message` and `fix`, `{…}` is replaced with source code:

| | |
|---|---|
| `{1}` | the first `$` capture, as written in the code. A captured symbol or string is its text, and an absent child is nothing |
| `{_name}` | what `_name` in the pattern stands for |
| `{node}` | the whole match |
| `{1.selector}`, `{node.selector}` | a part of a node |
| `{word}` | the group `(?<word>…)` of a `source` regexp |

Braces around anything else are only text. Where code has to have a brace that looks like one of these, write `\{`.

The parts are RuboCop's locations: `keyword`, `begin`, `end`, `else`, `selector`, `dot`, `operator`, `name`,
`heredoc_body`, `heredoc_end`, `question`, `colon`, `double_colon`, `in`, `assoc` and `assignment`.

### `at`

Where the offense is, if not at the whole node: a number, a `_name`, either with a part, or a part of the node.

```yaml
Acme/NoDebugger:
  message: "Remove `{2}`."
  severity: error
  pattern: "(send $_ ${:byebug :pry})"
  at: selector
  examples:
    bad:
      - code: binding.pry
        at: pry
        message: "Remove `pry`."
      - byebug
    good: binding.irb
```

### `within` and `not_within`

A pattern that some node around the match has, or that none has. It may use the main pattern's `_name`s, and its
captures as `%1`, `%2`. This one is rubocop-discourse's too, shortened:

```yaml
Discourse/NoNetHttpSettingsInStartBlock:
  message: "`{setting}` set inside the `start` block only applies to reconnections."
  pattern: "(send (lvar _http) ${:use_ssl= :open_timeout= :verify_mode=} _)"
  within: "(block (send (const _ :HTTP) :start ...) (args (arg _http) ...) _)"
  source:
    1: "/(?<setting>.+)=/"
  examples:
    bad:
      - code: "Net::HTTP.start(host) { |http| http.use_ssl = true }"
        message: "`use_ssl` set inside the `start` block only applies to reconnections."
    good:
      - "Net::HTTP.start(host) { |http| other = http; other.use_ssl = true }"
```

### `source`

Regular expressions that captures have to match, by capture. They are Ruby's. A list means any of them. Named groups
can be used in `message`, `fix` and `at`.

### `path` and `not_path`

Globs, or lists of them, that mean what `Include` and `Exclude` mean in `.rubocop.yml`: relative to its directory, and
`**/` for any depth.

### `file_has` and `file_lacks`

A pattern that some node in the file matches, or that none does.

```yaml
Acme/FreezeInRactors:
  message: "`{_name}` is read by a Ractor: freeze it."
  pattern: "(casgn nil? _name {array hash str})"
  file_has: "(const nil? :Ractor)"
  examples:
    bad: "NAMES = %w[a b]; Ractor.new { NAMES }"
    good: "NAMES = %w[a b]"
```

### `define`

Patterns to use in the others as `#name`. One can use those above it, and take arguments as `%1`.

```yaml
Acme/OneMoney:
  message: "Compare money in one currency."
  define:
    cents: "(send _ {:cents :fractional})"
    call_of: "(send _ %1)"
  pattern: "(send {#cents #call_of(:to_f)} {:== :< :>} {#cents #call_of(:to_f)})"
  examples:
    bad:
      - price.cents > other.fractional
      - price.to_f == other.cents
    good: price > other
```

### `fix`

A text replaces the node. For anything else, give one or a list of `replace` and `with`, `insert` and `before` or
`after`, and `remove`. They take what `at` takes.

```yaml
Acme/PluckIds:
  message: "Use `ids`."
  pattern: "(send _ :pluck $(sym :id))"
  at: selector
  fix:
    - replace: selector
      with: ids
    - remove: begin
    - remove: 1
    - remove: end
  examples:
    bad:
      - code: users.pluck(:id).sort
        fixed: users.ids.sort
```

If something a fix names is absent in the code, such as the parentheses of a call without any, there is no fix.

### `examples`

`bad` and `good` are an example or a list of them. An example is code, or a mapping with `code` and:

| | |
|---|---|
| `path` | the file it is in. Without one, `path` and `not_path` of the rule don't apply |
| `at` | the source the first offense has to be at |
| `message` | the message it has to have |
| `fixed` | the code once every fix is made |

A cop without a `bad` example fails its tests.

### Several messages

A cop may be a list of rules. The first that applies to a node is the only one.

```yaml
Acme/Time:
  - message: "Use `Time.current`."
    pattern: "(send (const nil? :Time) :now)"
    fix: Time.current
    examples:
      bad:
        - code: a = Time.now
          fixed: a = Time.current
  - message: "`Time.{1}` ignores the time zone."
    pattern: "(send (const nil? :Time) ${:at :parse :strptime} ...)"
    examples:
      bad: Time.parse(text)
      good: Time.zone.parse(text)
```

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

YAML has habits of its own: quote a pattern that has `#`, or that starts with `{`, `[`, `!` or a backtick. A `|` block
needs no quotes, and a pattern may have `# comments`.

## Speed

A rule is only tried on nodes that the outermost term of its pattern allows. `(send _ {:foo :bar} ...)` is tried on
calls of those two methods. `(send ...)` and `(send _ #any? ...)` are tried on every call, and `_` or `!send` on every
node; those get a warning. Conditions are only looked at once the pattern matches, and `file_has` once for a file, unless
it refers to the match.

## When to write Rust

Write it in Rust if the cop

- counts, compares lengths, or looks a name up in a table;
- needs to know about local variables, comments or whitespace;
- reports something about several nodes together, such as an order or a duplicate;
- builds its fix by a computation, or moves code.

The same patterns work there. One is compiled on first use, and `captures` gives what it captured as the types asked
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
