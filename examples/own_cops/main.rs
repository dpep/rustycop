//! The program of a project with its own cops: rustycop, and one more plugin.
//! `cops.rb` has the classes through which RuboCop runs the same cops.

use rustycop::plugin::{Cop, CopDef, Cx, Interests, Node, Pattern, Plugin, Span};

static SLEEP: Pattern = Pattern::new("(send {nil? (const nil? :Kernel)} :sleep $(int $_))");

struct NoSleep {
    max: i64,
}

impl Cop for NoSleep {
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

struct TodoNeedsTicket;

impl Cop for TodoNeedsTicket {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for comment in cx.comments() {
            let text = cx.text(*comment);
            if let Some(at) = text.find("TODO")
                && !text[at..].contains("ACME-")
            {
                let start = comment.span.start + at as u32;
                cx.offense(Span::new(start, start + 4), "Name the ticket.");
            }
        }
    }
}

fn main() -> std::process::ExitCode {
    let plugin = Plugin::new("rubocop-acme", "1.0", include_str!("default.yml"))
        .cop(CopDef::new("Acme/NoSleep", |config| {
            let max = config.limit("Max")?;
            Ok(NoSleep { max })
        }))
        .cop(CopDef::new("Acme/TodoNeedsTicket", |_| Ok(TodoNeedsTicket)));
    rustycop::cli::main_with(vec![plugin])
}
