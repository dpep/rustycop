//! What a project calls the parts of its specs: rubocop-rspec's `RSpec::Language`, which is
//! `Language` in the config of `RSpec`.

use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Map, Node, NodeId, Value};
use std::collections::HashMap;

pub const RUNNERS: [&str; 3] = ["to", "to_not", "not_to"];

/// The names that example groups define themselves.
pub type Defined<'a> = HashMap<NodeId, Vec<&'a str>>;

#[derive(Default)]
pub struct Language {
    pub example_groups: Words,
    pub examples: Words,
    pub shared_groups: Words,
    pub includes: Words,
    pub helpers: Words,
    pub hooks: Words,
    pub subjects: Words,
    pub expectations: Words,
    pub error_matchers: Words,
}

/// The methods with one role. Each has the name of its kind in the config, as `Focused`.
#[derive(Default)]
pub struct Words {
    words: Vec<(String, &'static str)>,
    /// The bits of all words, as most names that are looked up are none of them.
    bits: u64,
}

fn bit(word: &str) -> u64 {
    let first = word.bytes().next().unwrap_or_default();
    1 << ((usize::from(first) + 7 * word.len()) % 64)
}

impl Words {
    fn of(words: Vec<(String, &'static str)>) -> Self {
        let bits = words.iter().fold(0, |bits, (word, _)| bits | bit(word));
        Self { words, bits }
    }

    fn read(language: &Map, role: &str, kinds: &[&'static str]) -> Result<Self, ConfigError> {
        let section = language.get(role).and_then(Value::as_map);
        let mut words = Vec::new();
        for &kind in kinds {
            let list = section.and_then(|section| section.get(kind));
            words.extend(strings(list, role)?.map(|word| (word, kind)));
        }
        Ok(Self::of(words))
    }

    /// A role without kinds.
    fn plain(language: &Map, role: &str) -> Result<Self, ConfigError> {
        let words = strings(language.get(role), role)?;
        Ok(Self::of(words.map(|word| (word, "")).collect()))
    }

    /// `all`.
    pub fn has(&self, name: &str) -> bool {
        self.bits & bit(name) != 0 && self.words.iter().any(|(word, _)| word == name)
    }

    /// `regular`, `focused` and so on, by their names in the config.
    pub fn has_of(&self, kinds: &[&str], name: &str) -> bool {
        let mut words = self.words.iter();
        words.any(|(word, kind)| word == name && kinds.contains(kind))
    }

    pub fn of_kind(&self, kind: &str) -> impl Iterator<Item = &str> {
        let words = self.words.iter().filter(move |(_, known)| *known == kind);
        words.map(|(word, _)| word.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(|(word, _)| word.as_str())
    }
}

fn strings<'c>(
    list: Option<&'c Value>,
    role: &str,
) -> Result<impl Iterator<Item = String> + use<'c>, ConfigError> {
    let list = list.and_then(Value::as_list);
    let list = list.ok_or_else(|| ConfigError(format!("Language has no list of {role}")))?;
    Ok(list.iter().filter_map(Value::as_str).map(str::to_owned))
}

impl Language {
    /// # Errors
    /// When a list is missing, where the Ruby fails as well.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        // Every project with the gem has one.
        let Some(language) = config.get("Language") else {
            return Ok(Self::default());
        };
        let language = language
            .as_map()
            .ok_or_else(|| ConfigError("Language is not a map".into()))?;
        let words = |role, kinds: &[&'static str]| Words::read(language, role, kinds);
        Ok(Self {
            example_groups: words("ExampleGroups", &["Regular", "Skipped", "Focused"])?,
            examples: words("Examples", &["Regular", "Focused", "Skipped", "Pending"])?,
            shared_groups: words("SharedGroups", &["Examples", "Context"])?,
            includes: words("Includes", &["Examples", "Context"])?,
            helpers: Words::plain(language, "Helpers")?,
            hooks: Words::plain(language, "Hooks")?,
            subjects: Words::plain(language, "Subjects")?,
            expectations: Words::plain(language, "Expectations")?,
            error_matchers: Words::plain(language, "ErrorMatchers")?,
        })
    }
}

/// `(send #rspec? ...)`: a call on nothing or on `RSpec`.
pub fn is_on_rspec(call: Node<'_>) -> bool {
    let on_rspec = |receiver: Node<'_>| receiver.is_global_const("RSpec");
    call.kind() == Kind::Send && call.receiver().is_none_or(on_rspec)
}

impl Language {
    /// `ALL`: whether the name has any role.
    pub fn has(&self, name: &str) -> bool {
        let roles = [
            &self.example_groups,
            &self.examples,
            &self.shared_groups,
            &self.includes,
            &self.helpers,
            &self.hooks,
            &self.subjects,
            &self.expectations,
            &self.error_matchers,
        ];
        RUNNERS.contains(&name) || roles.iter().any(|words| words.has(name))
    }

    /// The names of example groups and shared ones.
    pub fn groups(&self) -> impl Iterator<Item = &str> {
        self.example_groups.iter().chain(self.shared_groups.iter())
    }

    pub fn is_example_group(&self, node: Node<'_>) -> bool {
        self.is_group(node, |name| self.example_groups.has(name))
    }

    /// An example group or a shared one.
    pub fn is_spec_group(&self, node: Node<'_>) -> bool {
        self.is_group(node, |name| {
            self.example_groups.has(name) || self.shared_groups.has(name)
        })
    }

    fn is_group(&self, node: Node<'_>, is_one: impl Fn(&str) -> bool) -> bool {
        let call = node.kind().is_any_block().then(|| node.send_node());
        let call = call.flatten().filter(|call| is_on_rspec(*call));
        call.and_then(Node::method_name).is_some_and(is_one)
    }

    pub fn is_example(&self, node: Node<'_>) -> bool {
        block_of(node).is_some_and(|name| self.examples.has(name))
    }

    /// `inside_example?`
    pub fn is_in_example(&self, node: Node<'_>) -> bool {
        node.ancestors().any(|it| self.is_example(it))
    }

    pub fn is_hook(&self, node: Node<'_>) -> bool {
        let call = node.kind().is_any_block().then(|| node.send_node());
        let name = call.flatten().and_then(called);
        name.is_some_and(|name| self.hooks.has(name))
    }

    pub fn is_subject(&self, node: Node<'_>) -> bool {
        block_of(node).is_some_and(|name| self.subjects.has(name))
    }

    /// With a block, or with one that is passed.
    pub fn is_let(&self, node: Node<'_>) -> bool {
        let passes_block = || {
            let last = node.last_argument();
            last.is_some_and(|it| it.kind() == Kind::BlockPass) && node.arguments().count() == 2
        };
        let name = match node.kind() {
            Kind::Send if passes_block() => called(node),
            _ => block_of(node),
        };
        name.is_some_and(|name| self.helpers.has(name))
    }

    /// Where definitions stop to hold outside: a group, or a block for what is included.
    pub fn changes_scope(&self, node: Node<'_>) -> bool {
        node.kind() == Kind::Block
            && (self.is_spec_group(node)
                || block_of(node).is_some_and(|name| self.includes.has(name)))
    }

    /// `ExampleGroup#find_all_in_scope`: the blocks of these methods that belong to this group, and
    /// not to one in it.
    pub fn in_scope<'a>(&self, group: Node<'a>, wanted: &Words) -> Vec<Node<'a>> {
        let mut found = Vec::new();
        let mut inner: Option<Node<'a>> = None;
        for block in group.blocks() {
            if inner.is_some_and(|inner| inner.contains(block)) {
                continue;
            }
            let Some(call) = block.send_node() else {
                continue;
            };
            let Some(name) = call.method_name() else {
                continue;
            };
            let is_call = called(call).is_some();
            let is_wanted = is_call && wanted.has(name);
            if is_wanted {
                found.push(block);
            }
            let ends_scope = is_call && (self.examples.has(name) || self.includes.has(name))
                || (self.example_groups.has(name) || self.shared_groups.has(name))
                    && is_on_rspec(call);
            if is_wanted || ends_scope {
                inner = Some(block);
            }
        }
        found
    }

    /// The same for `is_let`, which is not about blocks alone.
    pub fn lets<'a>(&self, group: Node<'a>) -> Vec<Node<'a>> {
        let mut found = Vec::new();
        let mut nodes = group.descendants();
        while let Some(node) = nodes.next() {
            let is_let = self.is_let(node);
            if is_let {
                found.push(node);
            }
            if is_let || self.ends_scope(node) {
                nodes.skip_children();
            }
        }
        found
    }

    fn ends_scope(&self, node: Node<'_>) -> bool {
        self.changes_scope(node) || self.is_example(node)
    }

    /// The name of the subject that a call with a block defines.
    pub fn subject_name<'a>(&self, call: Node<'a>) -> Option<&'a str> {
        let name = called(call).filter(|name| self.subjects.has(name))?;
        match call.has_arguments() {
            true => only_symbol(call),
            false => Some(name),
        }
    }

    /// What calls with a block define in a group and those in it, by the closest one.
    pub fn defined<'a>(
        &self,
        top: Node<'a>,
        name_in: impl Fn(Node<'a>) -> Option<&'a str>,
    ) -> Defined<'a> {
        let mut defined = Defined::new();
        for block in top.blocks() {
            let Some(name) = block.send_node().and_then(&name_in) else {
                continue;
            };
            let blocks = block.ancestors().filter(|node| node.kind() == Kind::Block);
            let mut groups = blocks.filter(|node| self.is_example_group(*node));
            if let Some(group) = groups.next() {
                defined.entry(group.id()).or_default().push(name);
            }
        }
        defined
    }

    /// `TopLevelGroup`
    pub fn top_level_groups<'a>(&self, cx: &Cx<'a>) -> Vec<Node<'a>> {
        let mut top = cx.root();
        while let Some(body) = top.filter(|node| node.is_any(&[Kind::Module, Kind::Class])) {
            top = body.body();
        }
        let nodes = top.into_iter().flat_map(|top| match top.kind() {
            Kind::Begin => top.children().collect(),
            _ => vec![top],
        });
        nodes.filter(|node| self.is_spec_group(*node)).collect()
    }
}

/// `(send nil? name ...)`
pub fn called(node: Node<'_>) -> Option<&str> {
    let is_one = node.kind() == Kind::Send && node.receiver().is_none();
    node.method_name().filter(|_| is_one)
}

/// The argument, if it is one symbol.
pub fn only_symbol<'a>(call: Node<'a>) -> Option<&'a str> {
    let mut arguments = call.arguments();
    let symbol = arguments.next().filter(|it| it.kind() == Kind::Sym)?;
    symbol.name().filter(|_| arguments.next().is_none())
}

/// `(block (send nil? name ...) ...)`
fn block_of(node: Node<'_>) -> Option<&str> {
    (node.kind() == Kind::Block).then(|| node.send_node().and_then(called))?
}
