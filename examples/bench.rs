//! What each stage of linting costs, one thread, sources already in memory.
//!
//!     cargo run --release --example bench -- [--cops FILE | --rules FILE] < PATHS
//!
//! `--cops` adds a scan by cops that do nothing. Each line of the file is a cop:
//! its name, kinds and method names, separated by tabs, and the lists by commas.
//! The kind `send` with names means calls of those names, and without, any call.
//! `--rules` adds a scan by the cops of a YAML rule file.
//!
//! Compare instructions: they repeat to about 0.1%, and time does not.

use rustycop::dev::{Ast, RubyVersion, Scan, Source, parse_only};
use rustycop::plugin::{Cop, CopConfig, Cx, Interests, Kind, Map, Node, RuleFile};
use std::hint::black_box;
use std::io::BufRead;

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
    let cops = match &args[..] {
        [] => Vec::new(),
        [flag, path] if flag == "--cops" => read_cops(path),
        [flag, path] if flag == "--rules" => read_rules(path),
        _ => panic!("usage: bench [--cops FILE | --rules FILE] < PATHS"),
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
    println!("{} callbacks", calls / RUNS);
}

const RUNS: u64 = 3;

/// The cheapest run.
fn measure(mut run: impl FnMut()) -> f64 {
    let costs = (0..RUNS).map(|_| {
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
