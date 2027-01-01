//! What each stage of linting costs, one thread, sources already in memory.
//!
//!     cargo run --release --example bench -- [--cops FILE | --rules FILE] < PATHS
//!
//! `--cops` adds a scan by cops that do nothing. Each line of the file is a cop:
//! its name, kinds and method names, separated by tabs, and the lists by commas.
//! The kind `send` with names means calls of those names, and without, any call.
//! `--rules` adds a scan by the cops of a YAML rule file.
//!
//!     cargo run --release --example bench -- --built-in [--only COP] [YAML] < PATHS
//!
//! measures each built-in cop alone instead, with that config. Its trees are all
//! in memory first. Variable scopes are worked out once per tree, and count for
//! no cop.
//!
//!     cargo run --release --example bench -- --together [YAML] < PATHS
//!
//! measures them as a run has them: in one scan, over trees that nobody has looked at
//! yet, so that what cops share counts once. "again" leaves out the first look.
//!
//! `BENCH_RUNS=1000` repeats each scan, for a profiler to look at.
//!
//!     cargo run --release --example bench -- --patterns < PATHS
//!
//! compares common patterns with the same checks written in Rust, per callback.
//! Few nodes match, so this is the cost of finding that out.
//!
//! Compare instructions: they repeat to about 0.1%, and time does not.

use rustycop::dev::{Ast, RubyVersion, Scan, Source, built_in_scan, built_in_scans, parse_only};
use rustycop::plugin::{Cop, CopConfig, Cx, Interests, Kind, Map, Node, Pattern, RuleFile};
use std::hint::black_box;
use std::io::BufRead;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

const RUBY: RubyVersion = RubyVersion(3, 4);

struct Idle(Interests);

impl Cop for Idle {
    fn interests(&self) -> Interests {
        self.0.clone()
    }
}

/// Makes the engine work out the file's variables, which cops then share.
struct AsksForScopes;

impl Cop for AsksForScopes {
    fn interests(&self) -> Interests {
        Interests::new()
    }
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        black_box(cx.scopes().len());
    }
}

/// A cop that is made from its definition.
struct Made(Box<dyn Cop>);

impl Cop for Made {
    fn interests(&self) -> Interests {
        self.0.interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.0.on_node(node, cx);
    }
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn read_rules(path: &str) -> Vec<(String, Made)> {
    let file = RuleFile::read(&std::fs::read_to_string(path).unwrap());
    let cops = file.cops.iter().map(|cop| {
        let config = CopConfig::from_sections(cop.name(), Map::new());
        (
            cop.name().to_owned(),
            Made((cop.def().new)(&config).unwrap()),
        )
    });
    cops.collect()
}

fn read_cops(path: &str) -> Vec<(String, Made)> {
    let text = std::fs::read_to_string(path).unwrap();
    let cop = |line: &str| {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, kinds, names] = fields[..] else {
            panic!("three fields: {line}")
        };
        let list = |text: &str| -> Vec<String> {
            let words = text.split([',', ' ']).filter(|word| !word.is_empty());
            words.map(str::to_owned).collect()
        };
        let names = list(names);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut interests = Interests::new();
        for kind in list(kinds) {
            interests = match Kind::from_name(&kind).expect(&kind) {
                Kind::Send if names.is_empty() => interests.every_call(),
                Kind::Send => interests.calls(&names),
                kind => interests.kinds(&[kind]),
            };
        }
        (name.to_owned(), Made(Box::new(Idle(interests))))
    };
    text.lines().map(cop).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let cops = match args[..] {
        [] => Vec::new(),
        ["--cops", path] => read_cops(path),
        ["--rules", path] => read_rules(path),
        ["--built-in"] => return built_in("", None),
        ["--built-in", "--only", cop] => return built_in("", Some(cop)),
        ["--together"] => return together(""),
        ["--together", path] => return together(&read(path)),
        ["--patterns"] => return patterns(),
        ["--built-in", "--only", cop, path] => return built_in(&read(path), Some(cop)),
        ["--built-in", path] => return built_in(&read(path), None),
        _ => panic!(
            "usage: bench [--cops FILE | --rules FILE | --built-in [--only COP] [YAML] | --together [YAML] | --patterns] < PATHS"
        ),
    };
    let paths = std::io::stdin().lock().lines().map(Result::unwrap);
    let files: Vec<(String, Vec<u8>)> = paths
        .map(|path| (path.clone(), std::fs::read(path).unwrap()))
        .collect();
    let sources = || {
        let read = files
            .iter()
            .map(|(path, bytes)| Source::new(path, bytes.clone()));
        read.filter_map(Result::ok)
    };

    let mut ast = Ast::default();
    let source = measure(|| sources().for_each(|source| drop(black_box(source))));
    let parse = measure(|| {
        for source in sources() {
            black_box(parse_only(&source, RUBY));
        }
    });
    let lower = measure(|| {
        for source in sources() {
            black_box(ast.parse(source, RUBY, false)).ok();
        }
    });
    let mut nodes = 0;
    let tokens = measure(|| {
        nodes = 0;
        for source in sources() {
            black_box(ast.parse(source, RUBY, true)).ok();
            nodes += ast.len();
        }
    });
    let mut scan = |scan: &mut Scan| {
        measure(|| {
            for source in sources() {
                if ast.parse(source, RUBY, true).is_ok() {
                    black_box(scan.run(&ast));
                }
            }
        })
    };
    let empty = scan(&mut Scan::new(Vec::<(String, Idle)>::new()));
    let scopes = scan(&mut Scan::new([("Scopes".to_owned(), AsksForScopes)]));
    let count = cops.len();
    let mut idle = Scan::new(cops);
    let full = scan(&mut idle);

    let base = parse - source;
    println!("{} files, {nodes} nodes", files.len());
    println!("stage              G{UNIT}   of parse");
    for (name, cost) in [
        ("source, lines", source),
        ("parse", base),
        ("lower", lower - parse),
        ("tokens", tokens - lower),
        ("scan, no cops", empty - tokens),
        ("scopes", scopes - empty),
        (&format!("scan, {count} cops"), full - tokens),
    ] {
        println!(
            "{name:<18} {:>8.3} {:>9.1}%",
            cost / 1e9,
            100.0 * cost / base
        );
    }
    let calls: u64 = idle.calls().map(|(_, calls)| calls).sum();
    println!("{} callbacks", calls / *RUNS);
}

/// What 600 cops may cost is five times reading, parsing and lowering.
const BUDGET: f64 = 100.0 * 4.0 / 600.0;

fn built_in(yaml: &str, only: Option<&str>) {
    let paths = std::io::stdin().lock().lines().map(Result::unwrap);
    let files: Vec<(String, Vec<u8>)> = paths
        .map(|path| (path.clone(), std::fs::read(path).unwrap()))
        .collect();
    let mut ast = Ast::default();
    let base = cheapest(3, || {
        for (path, bytes) in &files {
            if let Ok(source) = Source::new(path, bytes.clone()) {
                black_box(ast.parse(source, RUBY, false)).ok();
            }
        }
    });
    let trees = trees(&files);

    let mut offenses = 0;
    let mut run = |scan: &mut Scan, runs| {
        let cost = cheapest(runs, || {
            offenses = trees.iter().map(|tree| scan.run(tree)).sum()
        });
        (cost, offenses)
    };
    let mut idle = Scan::new(Vec::<(String, Idle)>::new());
    let (empty, _) = run(&mut idle, 3);
    println!(
        "{} files. Costs are % of read + parse + lower; the budget is {BUDGET:.2}%.",
        trees.len()
    );
    println!(
        "{:<40} {:>6} {:>10} {:>10}",
        "cop", "cost", "callbacks", "offenses"
    );
    let scans = built_in_scans(yaml).unwrap().into_iter();
    for (name, mut scan) in scans.filter(|(name, _)| only.is_none_or(|only| name == only)) {
        let (cost, offenses) = run(&mut scan, *RUNS);
        let cost = 100.0 * (cost - empty) / base;
        let calls: u64 = scan.calls().map(|(_, calls)| calls).sum();
        println!(
            "{name:<40} {cost:>6.2} {:>10} {offenses:>10}",
            calls / *RUNS
        );
    }
}

fn together(yaml: &str) {
    let paths = std::io::stdin().lock().lines().map(Result::unwrap);
    let files: Vec<(String, Vec<u8>)> = paths
        .map(|path| (path.clone(), std::fs::read(path).unwrap()))
        .collect();
    let mut ast = Ast::default();
    let base = cheapest(3, || {
        for (path, bytes) in &files {
            if let Ok(source) = Source::new(path, bytes.clone()) {
                black_box(ast.parse(source, RUBY, false)).ok();
            }
        }
    });
    println!("{} files. % of read + parse + lower", files.len());
    println!(
        "{:<12} {:>7} {:>11} {:>10} {:>9} {:>8} {:>8}",
        "",
        "cops",
        "callbacks",
        "offenses",
        format!("G{UNIT}"),
        "cost",
        "again"
    );
    for (name, all) in [("all", true), ("not off", false)] {
        let (mut first, mut again) = (f64::INFINITY, f64::INFINITY);
        let (mut cops, mut calls, mut offenses) = (0, 0, 0);
        for _ in 0..3 {
            let fresh = trees(&files);
            // A scan keeps directives by tree, so each round needs its own.
            let mut scan = built_in_scan(yaml, all).unwrap();
            let mut run = || fresh.iter().map(|tree| scan.run(tree)).sum();
            first = first.min(cheapest(1, || offenses = run()));
            again = again.min(cheapest(*RUNS, || offenses = run()));
            cops = scan.calls().count();
            calls = scan.calls().map(|(_, calls)| calls).sum::<u64>() / (*RUNS + 1);
        }
        println!(
            "{name:<12} {cops:>7} {calls:>11} {offenses:>10} {:>9.3} {:>7.1}% {:>7.1}%",
            first / 1e9,
            100.0 * first / base,
            100.0 * again / base
        );
    }
}

fn trees(files: &[(String, Vec<u8>)]) -> Vec<Ast> {
    let tree = |(path, bytes): &(String, Vec<u8>)| {
        let mut tree = Ast::default();
        let source = Source::new(path, bytes.clone()).ok()?;
        tree.parse(source, RUBY, true).ok().map(|()| tree)
    };
    files.iter().filter_map(tree).collect()
}

/// Counts the nodes that pass a check.
struct Checks(Interests, Check, AtomicU64);

enum Check {
    Nothing,
    Pattern(&'static Pattern),
    Rust(fn(Node<'_>) -> bool),
}

impl Cop for Checks {
    fn interests(&self) -> Interests {
        self.0.clone()
    }

    fn on_node<'a>(&self, node: Node<'a>, _: &mut Cx<'a>) {
        let passes = match self.1 {
            Check::Nothing => false,
            Check::Pattern(pattern) => pattern.matches(node),
            Check::Rust(check) => check(node),
        };
        if passes {
            self.2.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn is_const(node: Option<Node<'_>>, name: &str) -> bool {
    node.is_some_and(|node| {
        node.kind() == Kind::Const && node.name() == Some(name) && node.namespace().is_none()
    })
}

fn is_sym(node: Option<Node<'_>>, name: &str) -> bool {
    node.is_some_and(|node| node.kind() == Kind::Sym && node.name() == Some(name))
}

/// A pattern, and the same in Rust.
type Pair = (Pattern, fn(Node<'_>) -> bool);

static COMMON: [Pair; 7] = [
    (Pattern::new("(send (const nil? :Time) :new)"), |node| {
        is_const(node.receiver(), "Time") && node.arguments().next().is_none()
    }),
    (Pattern::new("(send nil? :new ...)"), |node| {
        node.receiver().is_none()
    }),
    (
        Pattern::new("(const (const {nil? cbase} :Net) :HTTP)"),
        |node| {
            let is_top = |scope: Option<Node>| scope.is_none_or(|s| s.kind() == Kind::Cbase);
            node.name() == Some("HTTP")
                && node.namespace().is_some_and(|outer| {
                    outer.kind() == Kind::Const
                        && outer.name() == Some("Net")
                        && is_top(outer.namespace())
                })
        },
    ),
    (Pattern::new("(pair (sym :type) (sym :system))"), |node| {
        is_sym(node.child(0), "type") && is_sym(node.child(1), "system")
    }),
    (Pattern::new("(send _ :[] (sym :verify) false)"), |node| {
        let mut arguments = node.arguments();
        is_sym(arguments.next(), "verify")
            && arguments.next().is_some_and(|n| n.kind() == Kind::False)
            && arguments.next().is_none()
    }),
    (
        Pattern::new("(block (send _ :each) (args (arg _)) (send ...))"),
        |node| {
            let Some(call) = node.child(0) else {
                return false;
            };
            let is_each = call.kind() == Kind::Send
                && call.name() == Some("each")
                && call.arguments().next().is_none();
            is_each
                && node.child(1).is_some_and(|args| {
                    let mut args = args.children();
                    args.next().is_some_and(|arg| arg.kind() == Kind::Arg) && args.next().is_none()
                })
                && node.child(2).is_some_and(|body| body.kind() == Kind::Send)
        },
    ),
    (Pattern::new("(if !nil? nil? !nil?)"), |node| {
        node.place(1).is_none() && node.place(2).is_some()
    }),
];

fn patterns() {
    let paths = std::io::stdin().lock().lines().map(Result::unwrap);
    let files: Vec<(String, Vec<u8>)> = paths
        .map(|path| (path.clone(), std::fs::read(path).unwrap()))
        .collect();
    let trees = trees(&files);
    println!("{UNIT} per callback, on top of one that does nothing");
    println!(
        "{:<50} {:>9} {:>8} {:>8} {:>8}",
        "", "callbacks", "matches", "pattern", "Rust"
    );
    for (pattern, rust) in &COMMON {
        let run = |check| {
            let found = Checks(Interests::patterns(&[pattern]), check, AtomicU64::new(0));
            let found = std::sync::Arc::new(found);
            let mut scan = Scan::new([("Check".to_owned(), Shared(found.clone()))]);
            let cost = measure(|| {
                trees.iter().for_each(|tree| {
                    black_box(scan.run(tree));
                })
            });
            let calls: u64 = scan.calls().map(|(_, calls)| calls).sum();
            (cost, calls / *RUNS, found.2.load(Ordering::Relaxed) / *RUNS)
        };
        let (nothing, calls, _) = run(Check::Nothing);
        let (by_pattern, _, matches) = run(Check::Pattern(pattern));
        let (by_rust, _, same) = run(Check::Rust(*rust));
        assert_eq!(matches, same, "{pattern:?}");
        let each = |cost: f64| (cost - nothing) / calls as f64;
        println!(
            "{:<50} {calls:>9} {matches:>8} {:>8.0} {:>8.0}",
            pattern.text(),
            each(by_pattern),
            each(by_rust)
        );
    }
}

struct Shared(std::sync::Arc<Checks>);

impl Cop for Shared {
    fn interests(&self) -> Interests {
        self.0.interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.0.on_node(node, cx);
    }
}

/// How often each stage runs.
static RUNS: LazyLock<u64> = LazyLock::new(|| {
    let asked = std::env::var("BENCH_RUNS").ok();
    asked.map_or(3, |runs| runs.parse().unwrap())
});

/// The cheapest run.
fn measure(run: impl FnMut()) -> f64 {
    cheapest(*RUNS, run)
}

fn cheapest(runs: u64, mut run: impl FnMut()) -> f64 {
    let costs = (0..runs).map(|_| {
        let before = spent();
        run();
        spent() - before
    });
    costs.fold(f64::INFINITY, f64::min)
}

#[cfg(target_os = "macos")]
const UNIT: &str = "instr";

/// Instructions retired by this process.
#[cfg(target_os = "macos")]
fn spent() -> f64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer is the type that the V4 flavor fills in, and all zeros
    // is a valid value of it should the call fail.
    let usage = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            usage.as_mut_ptr().cast(),
        );
        usage.assume_init()
    };
    usage.ri_instructions as f64
}

#[cfg(not(target_os = "macos"))]
const UNIT: &str = "ns CPU";

/// CPU time of this process in nanoseconds.
#[cfg(not(target_os = "macos"))]
fn spent() -> f64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` outlives the call, which writes nothing else.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut time) };
    time.tv_sec as f64 * 1e9 + time.tv_nsec as f64
}
