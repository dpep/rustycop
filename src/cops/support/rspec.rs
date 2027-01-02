//! What a project calls the parts of its specs: rubocop-rspec's `RSpec::Language`, which is
//! `Language` in the config of `RSpec`.

use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Map, Node, Value};

#[derive(Default)]
pub struct Language {
    pub example_groups: Words,
    pub examples: Words,
    pub shared_groups: Words,
    pub includes: Words,
    pub helpers: Words,
    pub hooks: Words,
    pub subjects: Words,
}

/// The methods with one role. Each has the name of its kind in the config, as `Focused`.
#[derive(Default)]
pub struct Words(Vec<(String, &'static str)>);

impl Words {
    fn read(language: &Map, role: &str, kinds: &[&'static str]) -> Result<Self, ConfigError> {
        let section = language.get(role).and_then(Value::as_map);
        let mut words = Vec::new();
        for &kind in kinds {
            let list = section.and_then(|section| section.get(kind));
            words.extend(strings(list, role)?.map(|word| (word, kind)));
        }
        Ok(Self(words))
    }

    /// A role without kinds.
    fn plain(language: &Map, role: &str) -> Result<Self, ConfigError> {
        let words = strings(language.get(role), role)?;
        Ok(Self(words.map(|word| (word, "")).collect()))
    }

    /// `all`.
    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(word, _)| word == name)
    }

    /// `regular`, `focused` and so on, by their names in the config.
    pub fn has_of(&self, kinds: &[&str], name: &str) -> bool {
        let mut words = self.0.iter();
        words.any(|(word, kind)| word == name && kinds.contains(kind))
    }

    pub fn of_kind(&self, kind: &str) -> impl Iterator<Item = &str> {
        let words = self.0.iter().filter(move |(_, known)| *known == kind);
        words.map(|(word, _)| word.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(word, _)| word.as_str())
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
        })
    }
}

/// `(send #rspec? ...)`: a call on nothing or on `RSpec`.
pub fn is_on_rspec(call: Node<'_>) -> bool {
    let on_rspec = |receiver: Node<'_>| receiver.is_global_const("RSpec");
    call.kind() == Kind::Send && call.receiver().is_none_or(on_rspec)
}

impl Language {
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

    /// For `Kind::Block`. The Ruby takes other blocks too.
    pub fn is_hook(&self, node: Node<'_>) -> bool {
        block_of(node).is_some_and(|name| self.hooks.has(name))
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

    /// `ExampleGroup#find_all_in_scope`: the blocks of these methods that belong to this group, and
    /// not to one in it.
    pub fn in_scope<'a>(&self, group: Node<'a>, wanted: &Words) -> Vec<Node<'a>> {
        let mut found = Vec::new();
        let mut nodes = group.descendants();
        while let Some(node) = nodes.next() {
            if node.kind() != Kind::Block {
                continue;
            }
            let name = block_of(node);
            let is_one = |words: &Words| name.is_some_and(|name| words.has(name));
            let is_wanted = is_one(wanted);
            if is_wanted {
                found.push(node);
            }
            if is_wanted
                || is_one(&self.examples)
                || is_one(&self.includes)
                || self.is_spec_group(node)
            {
                nodes.skip_children();
            }
        }
        found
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

/// `(block (send nil? name ...) ...)`
fn block_of(node: Node<'_>) -> Option<&str> {
    (node.kind() == Kind::Block).then(|| node.send_node().and_then(called))?
}
