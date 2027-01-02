//! The cops that a project's RuboCop has loaded, where Ruby says the same of
//! their classes as their source does.
//!
//! Code can change a class from anywhere. So Ruby tells what it ended up with:
//! each module's ancestors, and where each of its methods was written.

use super::installed::{borrowed, contents, rubocops_files};
use super::ir::Refusal;
use super::read::{
    HARMLESS_MIXINS, Library, Modules, Needed, NodeClasses, constant_name, included, literal_name,
    statements,
};
use super::value::Const;
use super::{Found, RubyCop, compile, each, give_up};
use crate::tree::{Kind, Node};
use rustc_hash::FxHashMap;
use std::path::Path;

/// What Ruby says.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    /// RuboCop's.
    pub(crate) version: String,
    /// The directories of RuboCop and rubocop-ast, whose code nothing changed.
    pub(crate) sources: Vec<String>,
    /// All other files that may have something to do with cops.
    pub(crate) files: Vec<String>,
    /// Each cop's class. A class without a name has none here.
    pub(crate) classes: FxHashMap<String, Option<String>>,
    /// Classes and modules from `files`.
    pub(crate) modules: FxHashMap<String, Module>,
    /// Values that depend on the version of Ruby or of a gem: a path, the kind of list, and what is
    /// in it, as `:name` or `200`.
    pub(crate) constants: Vec<(String, Vec<String>)>,
    /// Methods that Ruby's own classes got, as `String#blank?`, and from which file.
    pub(crate) added: Vec<(String, String)>,
}

#[derive(Debug, Default)]
pub(crate) struct Module {
    /// Its `ancestors`, without those of `RuboCop::Cop::Base`.
    pub(crate) above: Vec<String>,
    /// What it was extended with.
    pub(crate) extended: Vec<String>,
    pub(crate) methods: Vec<Written>,
    /// Those of the module itself, as in `Foo.bar`.
    pub(crate) functions: Vec<Written>,
}

/// A method, and where Ruby found it.
#[derive(Debug)]
pub(crate) struct Written {
    pub(crate) name: String,
    pub(crate) file: String,
    pub(crate) line: u32,
}

/// Methods of Ruby's own classes that cops here may call, when ActiveSupport
/// has added them.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Lacks {
    /// `blank?` of anything but a string, `present?` and `presence`.
    pub(super) blank: bool,
    /// `exclude?`
    pub(super) excludes: bool,
}

/// A cop of RuboCop's that finds something else here in some versions, as these
/// parse older Ruby with the parser gem, and our tree is Prism's.
struct Difference {
    cop: &'static str,
    from: (u32, u32),
    /// The first version that is right again.
    until: (u32, u32),
    why: &'static str,
}

const DIFFERENCES: [Difference; 2] = [
    Difference {
        cop: "Style/OperatorMethodCall",
        from: (0, 0),
        until: (1, 85),
        why: "the parser gem calls the method in `a.!@ b` by another name",
    },
    Difference {
        cop: "Style/MultilineIfThen",
        from: (1, 81),
        until: (1, 89),
        why: "the parser gem has no `then` for an `elsif` without one",
    },
];

fn known_difference(cop: &str, version: &str) -> Option<&'static str> {
    let mut numbers = version.split('.').map(|n| n.parse().unwrap_or(0));
    let version = (numbers.next()?, numbers.next()?);
    let mut all = DIFFERENCES.iter();
    let is_it =
        |known: &&Difference| known.cop == cop && (known.from..known.until).contains(&version);
    all.find(is_it).map(|known| known.why)
}

/// Reads these cops, and says what of the code they needed. `known` is what they
/// needed before, if nothing of the code has changed since.
///
/// # Errors
/// When a file can't be read, in words.
pub(crate) fn read_loaded(
    loaded: &Loaded,
    wanted: &[&str],
    known: Option<&Needed>,
) -> Result<(Vec<Found>, Option<Needed>), String> {
    let files = match known {
        Some(known) => known.files.clone(),
        None => all_files(loaded)?,
    };
    let is_rubocops = |path: &&String| {
        let mut dirs = loaded.sources.iter();
        dirs.any(|dir| Path::new(*path).starts_with(dir))
    };
    let core = files.iter().filter(is_rubocops).count();
    let files = contents(files).map_err(|error| error.to_string())?;
    let mut library = Library::read(&borrowed(&files), &[]);
    if let Some(known) = known {
        library.complete(known);
    }
    library.is_rubocop = true;
    library.core = core;
    library.replaced = loaded.modules.keys().cloned().collect();
    let has = |name: &str| loaded.added.iter().any(|(method, _)| method == name);
    library.lacks = Lacks {
        blank: !has("Object#blank?"),
        excludes: !has("Enumerable#exclude?") || !has("String#exclude?"),
    };
    let constants = loaded.constants.iter();
    let constants = constants.filter_map(|(path, value)| Some((path.clone(), constant(value)?)));
    library.constants = constants.collect();
    let modules = library.modules();
    let mut everywhere = library.broken.clone();
    everywhere.extend(changes_to_ruby(loaded));
    let nodes = NodeClasses::read(&library, &modules);
    let compiled = each(wanted, |cop| {
        let refuse = |what: String| {
            Err(vec![Refusal {
                path: "".into(),
                line: 0,
                what,
            }])
        };
        let class = loaded.classes.get(*cop).and_then(Option::as_deref);
        let bodies = class.map(|class| modules.named(class));
        match bodies {
            _ if !everywhere.is_empty() => Err(everywhere.clone()),
            _ if let Some(why) = known_difference(cop, &loaded.version) => refuse(why.into()),
            None => refuse("its class has no name".into()),
            Some([]) => refuse("its class isn't in any file".into()),
            Some([body, ..]) => compile(&library, &modules, &nodes, *body).and_then(|cop| {
                let differences = Check {
                    loaded,
                    library: &library,
                    modules: &modules,
                }
                .cop(&cop);
                match differences.is_empty() {
                    true => Ok(cop),
                    false => Err(differences),
                }
            }),
        }
    });
    let found = wanted.iter().zip(compiled);
    let found = found.map(|(cop, compiled)| Found {
        name: (*cop).to_owned(),
        cop: compiled.unwrap_or_else(give_up),
    });
    // Without a file that doesn't parse, nobody would know that it is there.
    let is_whole = library.broken.is_empty();
    let needed = is_whole.then(|| library.needed(&modules, wanted));
    Ok((found.collect(), needed))
}

/// RuboCop's own come first.
fn all_files(loaded: &Loaded) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for (i, dir) in loaded.sources.iter().enumerate() {
        let (mut cops, mut others) = (Vec::new(), Vec::new());
        rubocops_files(Path::new(dir), i == 0, &mut cops, &mut others)
            .map_err(|error| format!("{dir}: {error}"))?;
        files.extend(cops.into_iter().chain(others));
    }
    let others = loaded.files.iter().filter(|path| path.ends_with(".rb"));
    files.extend(others.cloned());
    Ok(files)
}

fn constant(value: &[String]) -> Option<Const> {
    let (kind, elements) = value.split_first()?;
    let element = |text: &String| match text.strip_prefix(':') {
        Some(name) => Some(Const::Sym(name.into())),
        None => text.parse().ok().map(Const::Int),
    };
    let elements: Vec<Const> = elements.iter().map(element).collect::<Option<_>>()?;
    Some(match &**kind {
        "array" => Const::Array(elements.into()),
        "set" => Const::Set(elements.into()),
        "hash" => {
            let (pairs, _) = elements.as_chunks();
            let pair = |[key, value]: &[Const; 2]| (key.clone(), value.clone());
            Const::Hash(pairs.iter().map(pair).collect())
        }
        _ => return None,
    })
}

/// Methods of Ruby's own classes that the project or a gem has changed, and that
/// we'd run as Ruby has them. ActiveSupport's do the same for what cops ask.
fn changes_to_ruby(loaded: &Loaded) -> Vec<Refusal> {
    let changes = loaded.added.iter().filter(|(method, file)| {
        let name = method.split_once('#').map_or(&**method, |(_, name)| name);
        super::methods::Method::named(name).is_some() && !file.contains("/activesupport-")
    });
    changes
        .map(|(method, file)| Refusal {
            path: file.as_str().into(),
            line: 1,
            what: format!("`{method}` is changed"),
        })
        .collect()
}

struct Check<'x, 'l> {
    loaded: &'x Loaded,
    library: &'l Library,
    modules: &'x Modules<'l>,
}

impl Check<'_, '_> {
    /// Where Ruby has something else for the cop, or for what it uses.
    fn cop(&self, cop: &RubyCop) -> Vec<Refusal> {
        let program = &cop.compiled.program;
        let mut found = Vec::new();
        for chain in &program.chains {
            let paths = chain.iter().map(|module| &*self.modules[*module].path);
            self.ancestors(&paths.collect::<Vec<_>>(), &mut found);
        }
        for &module in &program.uses {
            let path = &*self.modules[module].path;
            let mut chains = program.chains.iter();
            let is_its = |chain: &&Vec<usize>| {
                let first = chain.first();
                first.is_some_and(|first| self.modules[*first].path == path)
            };
            let chain = chains.find(is_its).map_or(&[][..], Vec::as_slice);
            self.module(path, chain, &mut found);
        }
        found
    }

    /// Whether the code is RuboCop's own, which Ruby has as it is.
    fn is_rubocops(&self, module: usize) -> bool {
        let file = &self.library.files[usize::from(self.modules[module].file)].path;
        let mut dirs = self.loaded.sources.iter();
        dirs.any(|dir| Path::new(&**file).starts_with(dir))
    }

    fn refuse(&self, path: &str, what: String, found: &mut Vec<Refusal>) {
        let module = self.modules.named(path).first();
        let at = module.map(|index| &self.modules[*index]);
        found.extend(at.map(|module| {
            let place = self.library.place(module.file, module.node);
            self.library.refusal(place, what)
        }));
    }

    /// `ours` starts with the class itself.
    fn ancestors(&self, ours: &[&str], found: &mut Vec<Refusal>) {
        let Some(class) = ours.first() else { return };
        let mut bodies = self.modules.named(class).iter();
        if bodies.any(|body| self.is_rubocops(*body)) {
            return;
        }
        let Some(ruby) = self.loaded.modules.get(*class) else {
            return self.refuse(class, format!("Ruby has no `{class}`"), found);
        };
        // `Base` has these for every cop.
        let is_harmless = |path: &str| {
            let name = path.strip_prefix("RuboCop::Cop::").unwrap_or_default();
            HARMLESS_MIXINS.contains(&name)
                || name == "Util"
                // Comes with `extend TargetRailsVersion`, which is read for what it asks.
                || name == "TargetRailsVersion::InstanceMethods"
        };
        let in_ruby = ruby.above.iter().filter(|path| !is_harmless(path));
        let here = ours.iter().filter(|path| !is_harmless(path));
        if !in_ruby.eq(here.copied()) {
            let all = ruby.above.join(", ");
            self.refuse(class, format!("Ruby has other ancestors: {all}"), found);
        }
        // `extend` may be in a mixin's hook, or in code that is elsewhere.
        for name in &ruby.extended {
            let bodies = ours.iter().flat_map(|path| self.modules.named(path));
            let mut calls = bodies.flat_map(|body| statements(self.modules[*body].node.body()));
            let is_it = |module: Node<'_>| {
                let written = constant_name(module).unwrap_or_default();
                let written = written.trim_start_matches(':');
                name == written || name.ends_with(&format!("::{written}"))
            };
            if !calls.any(|node| node.is_command("extend") && node.arguments().any(is_it)) {
                self.refuse(
                    class,
                    format!("something else extends it with `{name}`"),
                    found,
                );
            }
        }
    }

    /// Whether a mixin's `included` has put the method in the class, and nothing
    /// else there has one of that name.
    fn is_from_hook(&self, method: &Written, chain: &[usize]) -> bool {
        let paths = chain.iter().map(|module| &*self.modules[*module].path);
        let bodies = paths.flat_map(|path| self.modules.named(path));
        let (mut hooks, mut others) = (0, 0);
        for body in bodies {
            let module = &self.modules[*body];
            let file = &self.library.files[usize::from(module.file)].path;
            for node in statements(module.node.body()) {
                let first = node.arguments().next().and_then(literal_name);
                others += usize::from(
                    node.method_name() == Some(&*method.name) || first == Some(&*method.name),
                );
                let (_, matchers) = included(node).unwrap_or_default();
                hooks += matchers
                    .iter()
                    .filter(|matcher| {
                        let name = matcher.arguments().next().and_then(literal_name);
                        name == Some(&*method.name)
                            && **file == *method.file
                            && matcher.first_line() == method.line
                    })
                    .count();
            }
        }
        (hooks, others) == (1, 0)
    }

    /// Whether Ruby's methods are those in the source of a module. `chain` has
    /// the class and what it includes.
    fn module(&self, path: &str, chain: &[usize], found: &mut Vec<Refusal>) {
        let bodies = self.modules.named(path);
        if bodies.iter().any(|body| self.is_rubocops(*body)) {
            return;
        }
        let Some(ruby) = self.loaded.modules.get(path) else {
            return self.refuse(path, format!("Ruby has no `{path}`"), found);
        };
        for method in ruby.methods.iter().chain(&ruby.functions) {
            let is_in = |body: &usize| {
                let module = &self.modules[*body];
                let file = &self.library.files[usize::from(module.file)].path;
                let lines = module.node.first_line()..=module.node.last_line();
                **file == *method.file && lines.contains(&method.line)
            };
            let is_limit = || {
                let mut nodes = bodies.iter().flat_map(|body| {
                    let body = self.modules[*body].node.body();
                    statements(body)
                });
                let dirs = &self.loaded.sources;
                dirs.iter()
                    .any(|dir| Path::new(&method.file).starts_with(dir))
                    && nodes.any(|node| node.is_command("exclude_limit"))
            };
            if !bodies.iter().any(is_in) && !is_limit() && !self.is_from_hook(method, chain) {
                found.push(Refusal {
                    path: method.file.as_str().into(),
                    line: method.line,
                    what: format!("`{}` is added to `{path}`", method.name),
                });
            }
        }
        for body in bodies {
            let module = &self.modules[*body];
            for node in statements(module.node.body()) {
                let name = node.method_name().unwrap_or_default();
                let mut known = ruby.methods.iter().chain(&ruby.functions);
                if node.kind() == Kind::Def && !known.any(|method| method.name == name) {
                    let place = self.library.place(module.file, node);
                    let what = format!("Ruby has no `{name}` there");
                    found.push(self.library.refusal(place, what));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::known_difference;

    #[test]
    fn cops_that_go_wrong_in_some_versions_are_known() {
        let is_known = |cop, versions: [&str; 4]| {
            versions.map(|version| known_difference(cop, version).is_some())
        };
        assert_eq!(
            is_known(
                "Style/OperatorMethodCall",
                ["1.60.0", "1.84.2", "1.85.0", "1.93.0"]
            ),
            [true, true, false, false]
        );
        assert_eq!(
            is_known(
                "Style/MultilineIfThen",
                ["1.80.0", "1.85.0", "1.88.0", "1.89.0"]
            ),
            [false, true, true, false]
        );
        assert!(known_difference("Style/IfInsideElse", "1.85.0").is_none());
    }
}
