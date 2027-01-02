//! Adapted from RuboCop's `style/global_vars.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/GlobalVars", |config| {
        let allowed = config.names("AllowedVariables");
        Ok(GlobalVars { allowed })
    })
}

struct GlobalVars {
    allowed: Vec<String>,
}

impl Cop for GlobalVars {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Gvar, Kind::Gvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = node.name() else {
            return;
        };
        if !BUILT_IN.contains(&name) && !self.allowed.iter().any(|allowed| allowed == name) {
            let at = node.loc(Part::Name).unwrap_or(node.span());
            cx.offense(at, "Do not introduce global variables.");
        }
    }
}

const BUILT_IN: [&str; 71] = [
    "$:",
    "$LOAD_PATH",
    "$\"",
    "$LOADED_FEATURES",
    "$0",
    "$PROGRAM_NAME",
    "$!",
    "$ERROR_INFO",
    "$@",
    "$ERROR_POSITION",
    "$;",
    "$FS",
    "$FIELD_SEPARATOR",
    "$,",
    "$OFS",
    "$OUTPUT_FIELD_SEPARATOR",
    "$/",
    "$RS",
    "$INPUT_RECORD_SEPARATOR",
    "$\\",
    "$ORS",
    "$OUTPUT_RECORD_SEPARATOR",
    "$.",
    "$NR",
    "$INPUT_LINE_NUMBER",
    "$_",
    "$LAST_READ_LINE",
    "$>",
    "$DEFAULT_OUTPUT",
    "$<",
    "$DEFAULT_INPUT",
    "$$",
    "$PID",
    "$PROCESS_ID",
    "$?",
    "$CHILD_STATUS",
    "$~",
    "$LAST_MATCH_INFO",
    "$=",
    "$IGNORECASE",
    "$*",
    "$ARGV",
    "$&",
    "$MATCH",
    "$`",
    "$PREMATCH",
    "$'",
    "$POSTMATCH",
    "$+",
    "$LAST_PAREN_MATCH",
    "$stdin",
    "$stdout",
    "$stderr",
    "$DEBUG",
    "$FILENAME",
    "$VERBOSE",
    "$SAFE",
    "$-0",
    "$-a",
    "$-d",
    "$-F",
    "$-i",
    "$-I",
    "$-l",
    "$-p",
    "$-v",
    "$-w",
    "$CLASSPATH",
    "$JRUBY_VERSION",
    "$JRUBY_REVISION",
    "$ENV_JAVA",
];
