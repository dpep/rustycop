//! Compares with what RuboCop recorded: see `tests/config/directives.rb`.

use super::redundant::Redundant;
use super::*;
use crate::config::{Config, CopSet, Map, Selection, Value, yaml};
use crate::source::Span;

fn load(text: &str) -> Map {
    match yaml::parse(text).unwrap().root {
        Value::Map(map) => map,
        _ => panic!("not a map"),
    }
}

fn lines(example: &Map, key: &str) -> Vec<String> {
    let list = example.get(key).unwrap().to_list();
    list.iter().map(Value::to_string).collect()
}

fn cops(config: &str) -> CopSet {
    let yaml = format!("AllCops:\n  TargetRubyVersion: 3.4\n{config}");
    CopSet::new(Config::from_yaml(&yaml).unwrap(), &Selection::default()).unwrap()
}

fn comments(example: &Map) -> Vec<Comment> {
    let comments = lines(example, "comments");
    let comments = comments.iter().map(|line| {
        let parts: Vec<&str> = line.split(' ').collect();
        let number = |i: usize| parts[i].parse().unwrap();
        Comment {
            span: Span::new(number(0), number(1)),
            line: number(2),
            own_line: parts[3] == "true",
            alone: parts[3] == "true",
        }
    });
    comments.collect()
}

fn analyze(source: &str, example: &Map, cops: &CopSet) -> Directives {
    let ends = example.section("ends").unwrap();
    let end = |line: u32| ends.get(&line.to_string())?.to_string().parse().ok();
    Directives::new(source, &comments(example), "x.rb", cops, &end)
}

fn ranges(directives: &Directives) -> Vec<String> {
    let mut out = Vec::new();
    for (cop, ranges) in &directives.ranges {
        if ranges.iter().all(|range| range.first == FROM_CONFIG) {
            continue;
        }
        let mut line = cop.clone();
        for range in ranges {
            let first = match range.first {
                FROM_CONFIG => "config".into(),
                first => first.to_string(),
            };
            let last = match range.last {
                TO_THE_END => "end".into(),
                last => last.to_string(),
            };
            line.push_str(&format!(" {first}..{last}"));
        }
        out.push(line);
    }
    out
}

fn found(others: &[String]) -> Vec<Found<'_>> {
    others
        .iter()
        .map(|line| {
            let parts: Vec<&str> = line.split(' ').collect();
            Found {
                cop: parts[0],
                first_line: parts[1].parse().unwrap(),
                last_line: parts[2].parse().unwrap(),
            }
        })
        .collect()
}

/// As recorded: position and length in characters, message, and edits.
fn describe(source: &str, redundant: &Redundant) -> String {
    let (start, end) = (redundant.at.start as usize, redundant.at.end as usize);
    let line_start = source[..start].rfind('\n').map_or(0, |i| i + 1);
    let mut items = vec![
        Value::Str(format!(
            "{}:{}+{}",
            source[..start].matches('\n').count() + 1,
            source[line_start..start].chars().count() + 1,
            source[start..end].chars().count()
        )),
        Value::Str(redundant.message.clone()),
    ];
    if let Some((span, text)) = redundant.fix {
        items.push(Value::Int(span.start.into()));
        items.push(Value::Int(span.end.into()));
        items.push(Value::Str(text.into()));
    }
    Value::List(items).inspect()
}

#[test]
fn directives_mean_what_they_mean_to_rubocop() {
    let sources = load(include_str!("../../tests/config/directives.yml"));
    let recorded = load(include_str!("../../tests/config/directives.expected.yml"));
    assert_eq!(sources.len(), recorded.len(), "record the directives again");
    let mut failures = String::new();
    for (name, example) in sources.iter() {
        let example = example.as_map().unwrap();
        let expected = recorded.section(name).unwrap();
        // RuboCop's positions are those of the text with plain line breaks.
        let source = example
            .get("source")
            .unwrap()
            .to_string()
            .replace("\r\n", "\n");
        let config = example.get("config").map(Value::to_string);
        let cops = cops(&config.unwrap_or_default());
        let directives = analyze(&source, expected, &cops);
        let others = lines(expected, "others");
        let offenses = found(&others);
        let judge = Judge {
            text: &source,
            cops: &cops,
            except: &[],
            is_settled: &|_| true,
            may_have_unknown_cops: cops.config.may_have_unknown_cops(),
        };
        let mut redundant: Vec<Redundant> = redundant(&directives, &offenses, &judge);
        redundant.retain(|r| {
            let line = source[..r.at.start as usize].matches('\n').count() as u32 + 1;
            !directives.suppresses(REDUNDANT_DISABLE, line, line)
        });
        redundant.sort_by_key(|r| r.at.start);
        let redundant: Vec<String> = redundant.iter().map(|r| describe(&source, r)).collect();
        for (what, ours, rubocops) in [
            ("ranges", ranges(&directives), lines(expected, "ranges")),
            (
                "opted in",
                directives.opted_in.clone(),
                lines(expected, "opted_in"),
            ),
            (
                "warnings",
                directives.warnings.clone(),
                lines(expected, "warnings"),
            ),
            ("redundant", redundant, lines(expected, "redundant")),
        ] {
            if ours != rubocops {
                failures.push_str(&format!(
                    "{name} {what}\n  RuboCop {rubocops:#?}\n  ours {ours:#?}\n"
                ));
            }
        }
        for other in &others {
            let parts: Vec<&str> = other.split(' ').collect();
            let (first, last) = (parts[1].parse().unwrap(), parts[2].parse().unwrap());
            let off = directives.suppresses(parts[0], first, last);
            if off != (parts.get(3) == Some(&"off")) {
                failures.push_str(&format!("{name}: {other} is suppressed: {off}\n"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

/// RuboCop would run the cop, and may know that the directive is needed.
#[test]
fn a_directive_for_a_cop_that_did_not_run_is_never_redundant() {
    let source = "foo # rubocop:disable Style/Not, Style/For\n\
                  foo # rubocop:disable Style\n\
                  foo # rubocop:disable all\n\
                  foo # rubocop:disable Layout\n";
    let comment = |line: u32, start: usize, end: usize| Comment {
        span: Span::new(start as u32, end as u32),
        line,
        own_line: false,
        alone: false,
    };
    let mut at = 0;
    let mut comments = Vec::new();
    for (i, line) in source.lines().enumerate() {
        comments.push(comment(i as u32 + 1, at + 4, at + line.len()));
        at += line.len() + 1;
    }
    let cops = cops("");
    let directives = Directives::new(source, &comments, "x.rb", &cops, &|_| None);
    let judge = Judge {
        text: source,
        cops: &cops,
        except: &[],
        is_settled: &|cop| cop != "Style/Not",
        may_have_unknown_cops: false,
    };
    let found = redundant(&directives, &[], &judge);
    let messages: Vec<&str> = found.iter().map(|r| r.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "Unnecessary disabling of `Layout` department.",
            "Unnecessary disabling of `Style/For`."
        ]
    );
}
