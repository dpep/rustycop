//! Arguments, formatters and exit codes.

use std::process::ExitCode;

/// RuboCop's exit code for an operational error.
const ERROR: u8 = 2;

pub fn main() -> ExitCode {
    eprintln!("rustycop: not implemented yet");
    ERROR.into()
}
