//! Adapted from RuboCop's `naming/file_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::module_names::defined_module;
use crate::plugin::{
    ConfigError, Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, RubyRegex, Value,
};
use std::borrow::Cow;

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/FileName", |config| {
        let list = |option| -> Vec<String> {
            let values = config.get(option).map(Value::strings);
            values.into_iter().flatten().map(str::to_owned).collect()
        };
        let snake_case = || (RubyRegex::new(r"^[\d[[:lower:]]_.?!]+$"), None);
        let (regex, written) = match config.get("Regex") {
            Some(Value::Str(source)) => (RubyRegex::new(source), Some(source.clone())),
            Some(Value::Regexp(literal)) => {
                (RubyRegex::from_literal(literal), Some(regexp_to_s(literal)))
            }
            _ => snake_case(),
        };
        Ok(FileName {
            regex: regex.map_err(|error| ConfigError(format!("Regex: {error}")))?,
            written,
            ignores_scripts: config.is_on("IgnoreExecutableScripts"),
            expects_definition: config.is_on("ExpectMatchingDefinition"),
            checks_hierarchy: config.is_on("CheckDefinitionPathHierarchy"),
            roots: list("CheckDefinitionPathHierarchyRoots"),
            acronyms: list("AllowedAcronyms"),
            config: config.clone(),
        })
    })
}

struct FileName {
    regex: RubyRegex,
    /// What the config asks for, if it isn't snake case.
    written: Option<String>,
    ignores_scripts: bool,
    expects_definition: bool,
    checks_hierarchy: bool,
    roots: Vec<String>,
    acronyms: Vec<String>,
    config: CopConfig,
}

impl Cop for FileName {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let path = cx.path();
        let name = path.rsplit('/').next().unwrap_or(path);
        let message = if !self.is_good(name) {
            if self.ignores_scripts && cx.source().text().starts_with("#!") {
                return;
            }
            match &self.written {
                Some(regex) => format!("`{name}` should match `{regex}`."),
                None => format!("The name of this source file (`{name}`) should use snake_case."),
            }
        } else if self.expects_definition {
            let by_path = self.checks_hierarchy && !self.is_defined(path, cx);
            let expected = if by_path {
                path
            } else if !self.is_defined(name, cx) {
                name
            } else {
                return;
            };
            let expected = self.modules(expected).join("::");
            format!("`{name}` should define a class or module called `{expected}`.")
        } else {
            return;
        };
        if !self.config.excludes_file(path) && !self.config.allows_camel_case_file(path) {
            cx.global_offense(message);
        }
    }
}

impl FileName {
    fn is_good(&self, name: &str) -> bool {
        let name = name.strip_prefix('.').unwrap_or(name);
        let name = match name.rfind('.') {
            Some(dot) if dot + 1 < name.len() => &name[..dot],
            _ => name,
        };
        let name = name.replacen('+', "_", 1);
        let is_snake = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.?!".contains(&b);
        let is_plain = self.written.is_none() && !name.is_empty() && name.bytes().all(is_snake);
        is_plain || self.regex.is_match(&name)
    }

    /// What a file is expected to define, outermost module first: `to_namespace`.
    fn modules(&self, path: &str) -> Vec<String> {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let is_root = |part: &&str| self.roots.iter().any(|root| root == part);
        let start = match parts.iter().rposition(is_root) {
            Some(root) => root + 1,
            None => parts.len().saturating_sub(1),
        };
        parts[start..]
            .iter()
            .map(|part| module_name(part))
            .collect()
    }

    /// `find_class_or_module`
    fn is_defined(&self, path: &str, cx: &Cx<'_>) -> bool {
        let mut around = self.modules(path);
        let Some(name) = around.pop() else {
            return false;
        };
        let nodes = cx.root().into_iter().flat_map(Node::each_node);
        let mut defined = nodes.filter_map(|node| Some((node, defined(node)?)));
        defined.any(|(node, (namespace, found))| {
            self.is_same(&name, found)
                && (around.is_empty() || self.is_inside(node, namespace, &mut around))
        })
    }

    fn is_same(&self, expected: &str, name: &str) -> bool {
        if expected == name {
            return true;
        }
        let name = self.acronyms.iter().fold(Cow::from(name), |name, acronym| {
            if name.contains(acronym.as_str()) {
                name.replace(acronym, &capitalize(acronym)).into()
            } else {
                name
            }
        });
        expected == name
    }

    /// `namespace_matches?`. What matches is gone from `expected`, for the next module in
    /// the file as well.
    fn is_inside(
        &self,
        node: Node<'_>,
        namespace: Option<Node<'_>>,
        expected: &mut Vec<String>,
    ) -> bool {
        self.take_all(namespace, expected);
        for around in node.ancestors() {
            match around.kind() {
                Kind::Sclass => return false,
                Kind::Class | Kind::Module | Kind::Casgn => {
                    if let Some((namespace, name)) = defined_module(around) {
                        self.take(name, expected);
                        self.take_all(namespace, expected);
                    }
                }
                _ => {}
            }
        }
        expected.is_empty() || *expected == ["Object"]
    }

    fn take(&self, name: &str, expected: &mut Vec<String>) {
        if expected.last().is_some_and(|last| self.is_same(last, name)) {
            expected.pop();
        }
    }

    fn take_all(&self, mut namespace: Option<Node<'_>>, expected: &mut Vec<String>) {
        while let Some(node) = namespace {
            let (around, name) = match node.kind() {
                Kind::Const => (node.namespace(), node.name()),
                Kind::Send => (node.receiver(), node.method_name()),
                // Ruby takes any node apart like a constant here.
                _ => (node.first_child(), None),
            };
            if let Some(name) = name {
                self.take(name, expected);
            }
            namespace = around;
        }
    }
}

/// The module or `Struct` that a node defines.
fn defined(node: Node<'_>) -> Option<(Option<Node<'_>>, &str)> {
    if let Some(module) = defined_module(node) {
        return Some(module);
    }
    let value = node.rhs().filter(|_| node.kind() == Kind::Casgn)?;
    let call = match value.kind() {
        Kind::Block => value.send_node()?,
        _ => value,
    };
    let is_new = call.kind() == Kind::Send && call.is_method("new");
    let on = call.receiver().filter(|_| is_new)?;
    let name = node.name().filter(|_| on.is_global_const("Struct"))?;
    Some((node.namespace(), name))
}

/// `foo_bar.rb` is for `FooBar`.
fn module_name(file: &str) -> String {
    let name = file.split('.').next().unwrap_or_default();
    name.split('_').map(capitalize).collect()
}

/// Ruby's `capitalize`.
fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    let first = chars.next().into_iter().flat_map(char::to_uppercase);
    first.chain(chars.as_str().to_lowercase().chars()).collect()
}

/// Ruby's `to_s` of a regexp literal.
fn regexp_to_s(literal: &str) -> String {
    let (source, flags) = literal.rsplit_once('/').unwrap_or((literal, ""));
    let (on, off): (Vec<char>, Vec<char>) = ['m', 'i', 'x']
        .into_iter()
        .partition(|flag| flags.contains(*flag));
    let on: String = on.into_iter().collect();
    let off: String = off.into_iter().collect();
    let minus = if off.is_empty() { "" } else { "-" };
    let source = source.strip_prefix('/').unwrap_or(source);
    format!("(?{on}{minus}{off}:{source})")
}
