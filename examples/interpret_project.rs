//! How much of a project's linting the cops of an installed RuboCop can do here,
//! read from their source, in one scan and with the project's own config.
//!
//!     cargo run --release --example interpret_project -- DIR RUBOCOP_GEM [PLUGIN_GEM...]
//!
//! `THREADS` is how many to use, 1 by default. `CONFIG` names another config, and
//! empty means RuboCop's defaults. `NATIVE=first` takes a built-in cop where there is
//! one, and `NATIVE=only` nothing else. With `OFFENSES`, each offense is a line of
//! JSON, and so is each cop that leaves a file to Ruby. With `COPS`, each cop is a
//! line: its files, and those left to Ruby, with the reasons below.

use rustycop::rubycop::read_installed;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, rubocop, plugins @ ..] = &args[..] else {
        panic!("usage: interpret_project DIR RUBOCOP_GEM [PLUGIN_GEM...]");
    };
    let variable = |name: &str| std::env::var(name).ok();
    let started = Instant::now();
    let plugins: Vec<&Path> = plugins.iter().map(Path::new).collect();
    let mut refused = BTreeSet::new();
    let mut cops = Vec::new();
    for found in read_installed(Path::new(rubocop), &plugins).unwrap() {
        match found.cop {
            Ok(cop) => cops.push(cop.def()),
            Err(all) => {
                if variable("COPS").is_some() {
                    let all: Vec<String> = all.iter().map(ToString::to_string).collect();
                    eprintln!("refused\t{}\t{}", found.name, all.join("\t"));
                }
                refused.insert(found.name);
            }
        }
    }
    eprintln!(
        "{} cops run here, {} refused, read in {:.0?}",
        cops.len(),
        refused.len(),
        started.elapsed()
    );
    if let Some(mode) = variable("NATIVE") {
        let ours: BTreeSet<_> = cops.iter().map(|cop| cop.name.to_string()).collect();
        let mut ports = rustycop::testing::built_in_cops();
        if mode == "only" {
            ports.retain(|cop| ours.contains(&*cop.name) || refused.contains(&*cop.name));
            cops.clear();
        }
        cops.retain(|cop| !ports.iter().any(|port| port.name == cop.name));
        eprintln!("{} built-in cops", ports.len());
        cops.extend(ports);
    }
    let known: BTreeSet<String> = cops.iter().map(|cop| cop.name.to_string()).collect();
    // Of a cop, in files: where it is on, and where it went to Ruby.
    let mut by_cop: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut places: BTreeMap<(String, String), usize> = BTreeMap::new();
    // What each reason or missing cop costs, in files, and where it is alone.
    let mut costs: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let (mut files, mut freed, mut pairs, mut done, mut offenses) = (0, 0, 0, 0, 0);
    let shows = variable("OFFENSES").is_some();
    let threads = variable("THREADS").map_or(1, |threads| threads.parse().unwrap());
    let config = variable("CONFIG");
    rustycop::dev::lint_project(cops, dir, config.as_deref(), threads, |path, on, report| {
        files += 1;
        let handed: BTreeMap<&str, &str> = report
            .handed_over
            .iter()
            .map(|left| (&*left.cop, &*left.reason))
            .collect();
        let mut reasons = BTreeSet::new();
        for cop in on {
            let entry = by_cop.entry(cop.to_owned()).or_default();
            entry.0 += 1;
            pairs += 1;
            let why = match handed.get(cop) {
                Some(reason) => {
                    let place = (cop.to_owned(), (*reason).to_owned());
                    *places.entry(place).or_default() += 1;
                    if shows {
                        println!("{}", serde_json::json!([path, cop]));
                    }
                    let what = reason.split_once(": ");
                    what.map_or(*reason, |(_, what)| what).to_owned()
                }
                // The engine's own.
                None if matches!(cop, "Lint/Syntax" | "Lint/RedundantCopDisableDirective") => {
                    done += 1;
                    continue;
                }
                None if !known.contains(cop) => {
                    if shows {
                        println!("{}", serde_json::json!([path, cop]));
                    }
                    format!("all of {cop}")
                }
                None => {
                    done += 1;
                    continue;
                }
            };
            entry.1 += 1;
            reasons.insert(why);
        }
        freed += usize::from(reasons.is_empty());
        let alone = usize::from(reasons.len() == 1);
        for reason in reasons {
            let cost = costs.entry(reason).or_default();
            cost.0 += 1;
            cost.1 += alone;
        }
        for offense in report
            .offenses
            .iter()
            .filter(|o| !o.suppressed && known.contains(&*o.cop))
        {
            offenses += 1;
            if shows {
                let at = offense.at;
                let place = [at.start_line, at.start_column, at.last_line, at.last_column];
                let line = serde_json::json!([path, &*offense.cop, place, offense.message]);
                println!("{line}");
            }
        }
    })
    .unwrap();
    let share = |part: usize, all: usize| 100.0 * part as f64 / all.max(1) as f64;
    eprintln!(
        "{files} files, {} cops on, {offenses} offenses, {:.0?}\n\
         {:.1}% of {pairs} pairs of a cop and a file need no Ruby\n\
         {:.1}% of files need no Ruby",
        by_cop.len(),
        started.elapsed(),
        share(done, pairs),
        share(freed, files),
    );
    if variable("COPS").is_some() {
        for (cop, (on, left)) in &by_cop {
            println!("{cop}\t{on}\t{left}");
            for ((_, reason), files) in places.iter().filter(|((of, _), _)| of == cop) {
                println!("\t{files}\t{reason}");
            }
        }
    }
    let all_here = by_cop.values().filter(|(_, left)| *left == 0).count();
    eprintln!("{all_here} cops need it for no file");
    let mut costs: Vec<_> = costs.into_iter().collect();
    costs.sort_by_key(|(_, (files, _))| std::cmp::Reverse(*files));
    let shown = variable("SHOW").map_or(40, |count| count.parse().unwrap());
    for (reason, (files, alone)) in costs.iter().take(shown) {
        eprintln!("{files:>6} {alone:>6}  {reason}");
    }
}
