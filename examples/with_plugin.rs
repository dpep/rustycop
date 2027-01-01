//! The program of a project with its own cops: rustycop, and one more plugin.

#[path = "../tests/plugin/discourse.rs"]
mod discourse;

fn main() -> std::process::ExitCode {
    rustycop::cli::main_with(vec![discourse::plugin()])
}
