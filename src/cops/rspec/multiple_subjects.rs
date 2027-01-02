//! Adapted from rubocop-rspec's `rspec/multiple_subjects.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

const MSG: &str = "Do not set more than one subject per example group";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/MultipleSubjects", |config| {
        Ok(MultipleSubjects {
            language: Language::new(config)?,
        })
    })
}

struct MultipleSubjects {
    language: Language,
}

impl Cop for MultipleSubjects {
    fn interests(&self) -> Interests {
        let groups: Vec<&str> = self.language.example_groups.iter().collect();
        Interests::new().plain_blocks_of(&groups)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.send_node().is_some_and(is_on_rspec) {
            return;
        }
        let mut subjects = self.language.in_scope(node, &self.language.subjects);
        subjects.pop();
        for subject in subjects {
            cx.offense_with_fix(subject, MSG, |fixer, cx| {
                let Some(call) = subject.send_node().filter(|call| call.is_method("subject"))
                else {
                    return;
                };
                if !call.has_arguments() {
                    fixer.remove(by_whole_lines_with_newline(cx, subject));
                } else if let Some(selector) = call.selector() {
                    fixer.replace(selector, "let");
                }
            });
        }
    }
}
