//! Runs cops written in Ruby over files, without Ruby.
//!
//!     cargo run --release --example ruby_cops -- COP.rb... [-- OTHER.rb...] < PATHS
//!
//! The others are files that the cops use, as `script/rubycop/loaded.rb` lists
//! them. `CONFIG` names a JSON file with cop names, `AllCops` and their options.
//!
//! Prints a line of JSON for each cop and file with offenses, and for each that
//! would be handed to Ruby. `script/rubycop/lint.rb` has RuboCop's answers in the
//! same form, and `script/rubycop/compare.py` compares them. What keeps a cop from
//! running here is on stderr.

use rustycop::plugin::{CopConfig, Map, Value};
use rustycop::testing::{LintError, Reported, lint};
use serde_json::{Value as Json, json};
use std::io::BufRead;

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let count = paths.iter().position(|path| path == "--");
    let files: Vec<(&str, String)> = paths
        .iter()
        .filter(|path| *path != "--")
        .map(|path| (&**path, std::fs::read_to_string(path).unwrap()))
        .collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (*a, &**b)).collect();
    let (files, others) = files.split_at(count.unwrap_or(files.len()));
    let sections = match std::env::var("CONFIG") {
        Ok(path) => map(&serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()),
        Err(_) => Map::new(),
    };
    let mut cops = Vec::new();
    for found in rustycop::rubycop::read(files, others) {
        match found.cop {
            Ok(cop) => {
                eprintln!("{}: runs, {:?}", found.name, cop.interests());
                for escape in cop.escapes() {
                    eprintln!("    may need Ruby at {escape}");
                }
                let config = CopConfig::from_sections(cop.name(), sections.clone());
                cops.push((cop.def(), config));
            }
            Err(refusals) => {
                eprintln!("{}: needs Ruby", found.name);
                for refusal in refusals {
                    eprintln!("    for {refusal}");
                }
            }
        }
    }
    for path in std::io::stdin().lock().lines() {
        let path = path.unwrap();
        let Ok(source) = std::fs::read(&path) else {
            continue;
        };
        for (cop, config) in &cops {
            let report = match lint(cop, config, Some(&path), source.clone()) {
                Ok(report) => report,
                Err(LintError::Source(_)) => break,
                Err(err) => panic!("{err}"),
            };
            let mut line = json!({ "cop": cop.name, "path": path });
            if let Some(left) = report.handed_over.first() {
                line["ruby"] = left.reason.clone().into();
            } else {
                let seen = report.offenses.iter().filter(|o| !o.suppressed);
                let offenses: Vec<Json> = seen.map(offense).collect();
                if offenses.is_empty() {
                    continue;
                }
                line["offenses"] = offenses.into();
            }
            println!("{line}");
        }
    }
}

fn map(json: &Json) -> Map {
    let pairs = json.as_object().unwrap().iter();
    let mut map = Map::new();
    for (name, json) in pairs {
        map.insert(name, value(json));
    }
    map
}

fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Bool(*value),
        Json::Number(number) => match number.as_i64() {
            Some(value) => Value::Int(value),
            None => Value::Float(number.as_f64().unwrap()),
        },
        Json::String(text) => Value::Str(text.clone()),
        Json::Array(values) => Value::List(values.iter().map(value).collect()),
        Json::Object(_) => Value::Map(map(json)),
    }
}

fn offense(offense: &Reported) -> Json {
    let at = offense.at;
    let mut json = json!({
        "at": [at.start_line, at.start_column, at.last_line, at.last_column, at.length()],
        "severity": offense.severity.name(),
        "message": offense.message,
        "correctable": offense.correctable,
    });
    if let Some(correction) = &offense.correction {
        let edits = correction.edits.iter();
        let edits = edits.map(|edit| json!([edit.at.begin_pos, edit.at.end_pos, edit.replacement]));
        json["safe"] = correction.safe.into();
        json["edits"] = edits.collect::<Vec<_>>().into();
    }
    json
}
