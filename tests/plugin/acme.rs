//! Cops for the tests of `rustycop::testing`, one of which does everything wrong.

use rustycop::plugin::{Arg, Cop, CopDef, Cx, Interests, Node, Pattern, Plugin};

const DEFAULTS: &str = "Acme/NoSleep: {Enabled: true, Max: 1}\nAcme/Broken: {Enabled: true}\n";

pub(crate) fn plugin() -> Plugin {
    Plugin::new("rubocop-acme", "1.0", DEFAULTS)
        .cop(CopDef::new("Acme/NoSleep", |config| {
            let max = config.limit("Max")?;
            Ok(NoSleep { max })
        }))
        .cop(CopDef::new("Acme/Broken", |_| Ok(Broken)))
}

static SLEEP: Pattern = Pattern::new("(send nil? :sleep (int $_))");

struct NoSleep {
    max: i64,
}

impl Cop for NoSleep {
    fn interests(&self) -> Interests {
        Interests::patterns(&[&SLEEP])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if SLEEP
            .captures::<i64>(node)
            .is_some_and(|time| time > self.max)
        {
            cx.offense(node, "Wait for what you need.");
        }
    }
}

static CALL: Pattern = Pattern::new("(send nil? $_)");
static NAMED: Pattern = Pattern::new("(send nil? %name)");

struct Broken;

impl Cop for Broken {
    fn interests(&self) -> Interests {
        Interests::new().every_call()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.name().unwrap_or_default() {
            "conflict" => cx.offense_with_fix(node, "No.", |fixer, _| {
                fixer.replace(node, "a");
                fixer.replace(node, "b");
            }),
            "tokens" => drop(cx.tokens()),
            "captures" => drop(CALL.captures::<(Node, Node)>(node)),
            "capture" => drop(CALL.captures::<Node>(node)),
            _ => drop(NAMED.with(&[("nam", Arg::Name("x"))]).matches(node)),
        }
    }
}
