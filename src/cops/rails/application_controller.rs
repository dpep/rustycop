//! Adapted from rubocop-rails' `rails/application_controller.rb` (MIT, Copyright (c) 2012-26 Bozhidar
//! Batsov).

use crate::cops::support::enforce_superclass::{interests, is_base_of_another};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

const SUPERCLASS: &str = "ApplicationController";

pub(crate) fn def() -> CopDef {
    CopDef::new("Rails/ApplicationController", |_config| {
        Ok(ApplicationController)
    })
}

struct ApplicationController;

impl Cop for ApplicationController {
    fn interests(&self) -> Interests {
        interests()
    }

    fn on_node<'a>(&self, base: Node<'a>, cx: &mut Cx<'a>) {
        if is_base_of_another(base, "ActionController", SUPERCLASS) {
            let message = "Controllers should subclass `ApplicationController`.";
            cx.offense_with_fix(base, message, |fixer, _| fixer.replace(base, SUPERCLASS));
        }
    }
}
