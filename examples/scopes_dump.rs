//! Prints our variables in the format of `script/scopes/dump.rb`, to compare them.
//!
//!     cargo run --release --example scopes_dump -- [--digest] RUBY_VERSION FILE...
//!
//! `-` reads the paths from stdin.

use rustycop::dev::{Ast, ParseError, RubyVersion, Source, dump_scopes};
use std::io::{BufRead, Write};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let digest = args.first().is_some_and(|arg| arg == "--digest");
    if digest {
        args.remove(0);
    }
    let version = args.remove(0);
    let (major, minor) = version.split_once('.').expect("a version such as 3.4");
    let version = RubyVersion(major.parse().unwrap(), minor.parse().unwrap());
    if args == ["-"] {
        let paths = std::io::stdin().lock().lines();
        args = paths.map(Result::unwrap).collect();
    }

    let mut ast = Ast::default();
    let mut out = std::io::stdout().lock();
    for path in args {
        let bytes = std::fs::read(&path).unwrap();
        let text = match Source::new(&path, bytes) {
            Err(err) => format!("!unreadable {err:?}\n"),
            Ok(source) => match ast.parse(source, version, false) {
                Ok(()) => dump_scopes(&ast),
                Err(ParseError::Syntax(_)) => "!invalid\n".into(),
                Err(ParseError::TooDeep) => "!too deep\n".into(),
            },
        };
        if digest {
            let lines = text.lines().count();
            writeln!(out, "{} {lines} {path}", crc32(text.as_bytes())).unwrap();
        } else {
            write!(out, "# {path}\n{text}").unwrap();
        }
    }
}

/// As Ruby's `Zlib.crc32`.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
        })
    })
}
