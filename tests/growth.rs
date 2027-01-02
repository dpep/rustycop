//! Lints code that repeats one shape, at two sizes. A cop that compares all pairs of
//! something takes many times longer for the larger one, and with a generated file that is
//! large enough, a run doesn't end.

use rustycop::testing::built_in_cops;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How often the smaller file has its shape, and how many times that the larger one.
const SMALL: usize = 700;
const TIMES: usize = 4;
/// How much more the larger one may take. `TIMES` is ideal, and comparing all pairs takes
/// about its square.
const LIMIT: f64 = 7.0;

const CONFIG: &str = "\
plugins: [rubocop-performance, rubocop-rails, rubocop-rspec]
RSpec: {Include: ['**/*']}
AllCops: {TargetRubyVersion: 3.4, NewCops: enable, SuggestExtensions: false}
";

struct Shape {
    name: &'static str,
    before: &'static str,
    /// Once for each number, in place of each `N`.
    each: &'static str,
    /// Between two of them.
    between: &'static str,
    after: &'static str,
    /// Why RustyCop may take longer, as where RuboCop's own way has to compare all pairs.
    may_grow: Option<&'static str>,
}

const fn shape(
    name: &'static str,
    before: &'static str,
    each: &'static str,
    after: &'static str,
) -> Shape {
    Shape {
        name,
        before,
        each,
        between: "",
        after,
        may_grow: None,
    }
}

const fn list(
    name: &'static str,
    before: &'static str,
    each: &'static str,
    between: &'static str,
    after: &'static str,
) -> Shape {
    Shape {
        name,
        before,
        each,
        between,
        after,
        may_grow: None,
    }
}

impl Shape {
    const fn grows(mut self, reason: &'static str) -> Self {
        self.may_grow = Some(reason);
        self
    }
}

/// "Did you mean" for each of them.
const SIMILAR: &str = "RuboCop compares the name of an unused variable with all others";
const HOOKS: &str = "RuboCop's message for each hook has the lines of all others";
const BRANCHES: &str = "RuboCop goes through all assignments for each use";

#[rustfmt::skip]
const SHAPES: &[Shape] = &[
    // Data
    shape("a hash over many lines", "H = {\n", "  'keyN' => { id: N, name: \"name N\" },\n", "}.freeze\n"),
    list("a hash on one line", "H = {", "'keyN' => { id: N, name: 'nameN' }", ", ", "}.freeze\n"),
    list("a hash on one line that isn't ASCII", "H = {", "'kéyN' => { id: N, name: 'naméN' }", ", ", "}.freeze\n"),
    shape("an array over many lines", "A = [\n", "  'wN',\n", "].freeze\n"),
    list("an array on one line", "A = [", "N", ", ", "].freeze\n"),
    list("words", "A = %w[", "wN", "\n  ", "].freeze\n"),
    // Variables
    list("statements on one line", "", "aN = N", "; ", "\n").grows(SIMILAR),
    shape("locals that are read", "def m\n", "  aN = N\n  puts aN\n", "end\n"),
    shape("locals that are not read", "def m\n", "  aN = N\n", "end\n").grows(SIMILAR),
    shape("calls that are not read", "def m\n", "  aN = foo(N)\n", "end\n").grows(SIMILAR),
    shape("one local with an operator", "def m\n  a = 1\n", "  a += N\n", "  a\nend\n"),
    shape("one local in many branches", "def m\n  a = 1\n", "  if a > N\n    a = N\n  end\n", "  a\nend\n").grows(BRANCHES),
    shape("instance variables", "class A\n  def initialize\n", "    @aN = N\n", "  end\nend\n"),
    shape("aligned assignments", "", "aN   = N\n", "").grows(SIMILAR),
    // Definitions
    shape("methods", "class A\n", "  def mN(x)\n    x + N\n  end\n\n", "end\n"),
    shape("one method many times", "class A\n", "  def m(x)\n    x + N\n  end\n\n", "end\n"),
    shape("private methods", "class A\n", "  private def mN(x)\n    x + N\n  end\n\n", "end\n"),
    shape("accessors", "class A\n", "  attr_reader :aN\n", "end\n"),
    shape("aliases", "class A\n", "  alias aN bN\n", "end\n"),
    shape("constants", "module M\n", "  CN = N\n", "end\n"),
    shape("classes", "", "class AN\n  B = N\nend\n\n", ""),
    list("parameters", "def foo(", "aN", ", ", ")\n  1\nend\n"),
    shape("requires", "", "require 'aN'\n", ""),
    // Branches
    shape("when", "case x\n", "when 'aN' then foo(N)\n", "end\n"),
    shape("when with one body", "case x\n", "when 'aN'\n  foo\n", "end\n"),
    shape("in", "case x\n", "in [N, a]\n  foo(a)\n", "end\n"),
    shape("if and else", "", "if aN == N\n  b(N)\nelse\n  c\nend\n", ""),
    shape("rescue", "begin\n  a\n", "rescue EN\n  b\n", "end\n"),
    shape("mixins", "class A\n", "  include BN\n", "end\n"),
    shape("private constants", "class A\n  private\n\n", "  CN = N\n", "end\n"),
    shape("declared constants", "class A\n  private\n\n", "  CN = N\n  private_constant :CN\n", "end\n"),
    shape("negated conditions", "", "if !a\n  b(N)\nelse\n  c(N)\nend\n", ""),
    shape("dynamic finders", "", "User.find_by_name(N)\n", ""),
    shape("environments", "", "Rails.env.testN?\n", ""),
    shape("blocks with it", "", "foo.map { |it| bar(it, N) }\n", ""),
    shape("matches", "def m\n", "  foo(N) if a =~ /bN/\n", "end\n"),
    shape("matches with globals", "def m\n", "  foo($1) if a =~ /b(N)/\n", "end\n"),
    shape("literals in loops", "", "a.each { |b| [N, 2].include?(b) }\n", ""),
    shape("literals in one loop", "loop do\n", "  [N, 2].include?(b)\n", "end\n"),
    shape("splats", "case x\n", "when *AN then foo(N)\n", "end\n"),
    shape("calls of a block", "def m(&block)\n", "  block.call(N) if block_given?\n", "end\n"),
    shape("merges", "def m\n  a = {}\n", "  a.merge!(b: N)\n", "end\n"),
    list("prefixes", "", "a.start_with?('bN')", " || ", "\n"),
    // Specs
    shape("examples", "RSpec.describe Foo do\n", "  it 'does N' do\n    expect(Foo.new.aN).to eq(N)\n  end\n\n", "end\n"),
    shape("helpers", "RSpec.describe Foo do\n", "  let(:aN) { N }\n", "\n  it { a0 }\nend\n"),
    shape("groups with helpers", "RSpec.describe Foo do\n", "  context 'when N' do\n    let(:aN) { N }\n\n    it { aN }\n  end\n\n", "end\n"),
    shape("hooks", "RSpec.describe Foo do\n", "  before { foo(N) }\n", "\n  it { bar }\nend\n").grows(HOOKS),
    shape("expectations", "RSpec.describe Foo do\n  it 'works' do\n", "    expect { subject }.to change { N }\n", "  end\nend\n"),
    shape("expectations of spies", "RSpec.describe Foo do\n  it 'works' do\n", "    expect(foo).to have_received(:aN)\n", "  end\nend\n"),
    // Comments and directives
    shape("comments", "", "# comment N\n", "foo\n"),
    shape("comments after code", "", "foo(N) # comment N\n", ""),
    shape("disable on a line", "", "AN = \"x\" # rubocop:disable Style/StringLiterals\n", ""),
    shape("disable and enable", "", "# rubocop:disable Style/StringLiterals\nputs \"x\"\n# rubocop:enable Style/StringLiterals\n", ""),
    shape("disable-next", "", "# rubocop:disable-next Style/StringLiterals\nputs \"x\"\n", ""),
    shape("push", "", "# rubocop:push\n# rubocop:disable Style/StringLiterals\nputs \"x\"\n", ""),
    shape("push and pop", "", "# rubocop:push -Style/StringLiterals\nputs \"x\"\n# rubocop:pop\n", ""),
    // Text
    shape("a heredoc", "X = <<~T\n", "  line N #{x}\n", "T\n"),
    shape("heredocs", "", "xN(<<~T)\n  line N\nT\n", ""),
    list("a string with code", "x = \"", "a#{bN}", "", "\"\n"),
    list("a string over many lines", "x = ", "'abc N'", " \\\n    ", "\n"),
    shape("a regexp", "x = /\n", "  (a|b)[c-d]N # foo\n", "/x\n"),
    // Calls
    shape("blocks", "", "foo N do |x|\n  x.bar { \"{\" }\nend\n", ""),
    list("arguments", "foo(", "aN: N", ",\n    ", ")\n"),
    list("arguments out of line", "foo(", "aN: N", ",\n ", ")\n"),
    list("calls on one line", "", "puts(N);", " ", "\n"),
    // Space
    shape("blank lines", "a\n", "\n", "b\n"),
    shape("spaces after code", "", "aN \n", ""),
    shape("tabs", "", "\tfooN\n", ""),
];

impl Shape {
    fn code(&self, count: usize) -> String {
        let each: Vec<String> = (0..count)
            .map(|n| self.each.replace('N', &n.to_string()))
            .collect();
        format!("{}{}{}", self.before, each.join(self.between), self.after)
    }
}

/// A directory with our config, and with the gems in the version that our cops are written for.
/// With another one, some of the cops would be left to RuboCop.
fn project(name: &str) -> PathBuf {
    let root = PathBuf::from(format!("/tmp/rustycop-{name}-{}", std::process::id()));
    let ours = Path::new(env!("CARGO_MANIFEST_DIR"));
    for gem in ["rubocop-performance", "rubocop-rails", "rubocop-rspec"] {
        let versions = ours.join("src/versions").join(gem).with_extension("tsv");
        let versions = std::fs::read_to_string(versions).unwrap();
        let reference = versions
            .lines()
            .find_map(|it| it.strip_prefix("reference\t"));
        let (version, _) = reference.unwrap().split_once('+').unwrap();
        let full_name = format!("{gem}-{version}");
        let config = root.join("home/gems").join(&full_name).join("config");
        std::fs::create_dir_all(&config).unwrap();
        let defaults = ours.join("tests/fixtures").join(gem).join("default.yml");
        std::fs::copy(defaults, config.join("default.yml")).unwrap();
        let specs = root.join("home/specifications");
        std::fs::create_dir_all(&specs).unwrap();
        let spec = "\"default_lint_roller_plugin\" => \"Plugin\"";
        std::fs::write(specs.join(full_name + ".gemspec"), spec).unwrap();
    }
    std::fs::write(root.join(".rubocop.yml"), CONFIG).unwrap();
    root
}

/// How much more a file with `TIMES` the `count` of shapes takes, with these arguments. Other
/// programs only ever add to the time of a run, so the least of `runs` is the nearest to its own.
fn growth(root: &Path, shape: &Shape, args: &[&str], count: usize, runs: usize) -> f64 {
    let cost = |code: String| {
        let spent = (0..runs).map(|_| {
            // `-A` has changed it.
            std::fs::write(root.join("x.rb"), &code).unwrap();
            spent(root, args)
        });
        spent.fold(f64::INFINITY, f64::min)
    };
    let nothing = cost(String::new());
    let (small, large) = (cost(shape.code(count)), cost(shape.code(count * TIMES)));
    // Costs too small to measure, next to starting, don't count as growth.
    (large - nothing) / (small - nothing).max(nothing / 10.0)
}

fn command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rustycop"));
    let always = ["--no-fallback", "--cache", "false", "-f", "quiet"];
    command
        .args(always)
        .args(args)
        .arg("x.rb")
        .current_dir(root);
    command.env_clear().env("GEM_HOME", root.join("home"));
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// The instructions of a whole run.
#[cfg(target_os = "macos")]
fn spent(root: &Path, args: &[&str]) -> f64 {
    let mut child = command(root, args).spawn().unwrap();
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    let mut ended = std::mem::MaybeUninit::<libc::siginfo_t>::zeroed();
    // SAFETY: both buffers are of the type that the call fills in. The child isn't reaped
    // before `wait`, so its id is still its own.
    let (waited, asked, usage) = unsafe {
        let pid = child.id();
        let options = libc::WEXITED | libc::WNOWAIT;
        let waited = libc::waitid(libc::P_PID, pid, ended.as_mut_ptr(), options);
        let usage_at = usage.as_mut_ptr().cast();
        let asked = libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V4, usage_at);
        (waited, asked, usage.assume_init())
    };
    assert_eq!((waited, asked), (0, 0));
    assert!(child.wait().unwrap().code().is_some_and(|code| code < 2));
    usage.ri_instructions as f64
}

/// The CPU time of a whole run.
#[cfg(not(target_os = "macos"))]
fn spent(root: &Path, args: &[&str]) -> f64 {
    let pid = command(root, args).spawn().unwrap().id() as libc::pid_t;
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    let mut status = 0;
    // SAFETY: the buffers are of the types that the call fills in, and nothing else waits
    // for the child.
    let usage = unsafe {
        assert_eq!(libc::wait4(pid, &mut status, 0, usage.as_mut_ptr()), pid);
        usage.assume_init()
    };
    assert!(libc::WIFEXITED(status) && libc::WEXITSTATUS(status) < 2);
    let micros = |time: libc::timeval| time.tv_sec as f64 * 1e6 + time.tv_usec as f64;
    micros(usage.ru_utime) + micros(usage.ru_stime)
}

#[test]
fn all_cops_take_part() {
    let root = project("growth-cops");
    std::fs::write(root.join("x.rb"), "foo\n").unwrap();
    let cops: Vec<_> = built_in_cops().into_iter().map(|cop| cop.name).collect();
    let mut command = command(&root, &["--only", &cops.join(",")]);
    let run = command.stderr(Stdio::piped()).output().unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    let said = String::from_utf8(run.stderr).unwrap();
    assert!(run.status.code().is_some_and(|code| code < 2), "{said}");
    assert!(!said.contains("only RuboCop has"), "{said}");
}

#[test]
fn work_grows_no_faster_than_the_code() {
    let root = project("growth");
    let mut wrong = Vec::new();
    for shape in SHAPES {
        for args in [&[][..], &["-A"]] {
            let mut grown = growth(&root, shape, args, SMALL, 1);
            if grown > LIMIT && shape.may_grow.is_none() {
                // Time also jumps where memory no longer fits a cache or the allocator's pools.
                // With more code only work that really grows still does.
                grown = growth(&root, shape, args, SMALL * TIMES, 5);
            }
            if std::env::var_os("SHOW").is_some() {
                println!("{grown:5.1} {} {}", shape.name, args.join(" "));
            }
            if grown > LIMIT && shape.may_grow.is_none() {
                wrong.push(format!("{} {}: {grown:.1}", shape.name, args.join(" ")));
            }
        }
    }
    std::fs::remove_dir_all(&root).unwrap();
    assert!(
        wrong.is_empty(),
        "for {TIMES} times the code, more than {LIMIT} times the work:\n{}",
        wrong.join("\n")
    );
}
