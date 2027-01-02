//! Which cops to call for which nodes.

use super::correct::Correcting;
use crate::config::{ConfigError, CopConfig, Value};
use crate::cop::{Cop, CopDef, Interests, Severity};
use crate::tree::{Kind, Node};
use rustc_hash::FxHashMap;
use std::hash::Hash;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// A cop's place in its plan.
pub(crate) type CopIndex = u16;

/// A cop built from one config, with the options the engine itself reads.
pub(crate) struct ActiveCop {
    /// The caller's number for it, to ask whether it applies to a file.
    pub(crate) id: usize,
    name: Arc<str>,
    pub(crate) cop: Box<dyn Cop>,
    options: EngineOptions,
    pub(crate) wants_tokens: bool,
    pub(crate) wants_directives: bool,
    /// It is called only for nodes that span lines.
    pub(crate) multiline: bool,
    /// Cleared once the cop turns out not to override the hook.
    pub(crate) has_start: AtomicBool,
    pub(crate) has_end: AtomicBool,
}

/// What a cop's config says about reporting, whatever the cop.
#[derive(Clone, Debug, PartialEq)]
struct EngineOptions {
    /// Beats what the cop asks for.
    severity: Option<Severity>,
    /// Offenses with a fix count as correctable.
    corrects: bool,
    /// Fixes are not shown either.
    hides_fixes: bool,
    safe: bool,
}

impl EngineOptions {
    fn read<'c>(get: impl Fn(&str) -> Option<&'c Value>) -> Self {
        let text = |key| match get(key) {
            Some(Value::Str(text) | Value::Symbol(text)) => Some(text.as_str()),
            _ => None,
        };
        let is_off = |key| matches!(get(key), Some(Value::Bool(false) | Value::Null));
        let correct = get("AutoCorrect");
        let correct_is = |value: bool| correct == Some(&Value::Bool(value));
        Self {
            severity: text("Severity").and_then(Severity::from_name),
            corrects: correct.is_none()
                || correct_is(true)
                || matches!(text("AutoCorrect"), Some("always" | "contextual")),
            hides_fixes: correct_is(false) || text("AutoCorrect") == Some("disabled"),
            safe: !is_off("Safe") && !is_off("SafeAutoCorrect"),
        }
    }
}

/// RuboCop's `DEPARTMENT_SEVERITIES`, which its versions don't agree on.
fn default_severity(cop: &str) -> Severity {
    match cop.split_once('/') {
        Some(("Lint" | "Security", _)) => Severity::Warning,
        Some(("Metrics", _)) => Severity::Refactor,
        _ => Severity::Convention,
    }
}

impl ActiveCop {
    /// # Errors
    /// When the cop rejects its config.
    pub(crate) fn new(id: usize, def: &CopDef, config: &CopConfig) -> Result<Self, ConfigError> {
        let options = EngineOptions::read(|key| config.get(key));
        Ok(Self::with_options(
            id,
            &def.name,
            (def.new)(config)?,
            options,
        ))
    }

    /// A cop with every option at its default.
    pub(crate) fn plain(name: &str, cop: impl Cop + 'static) -> Self {
        Self::with_options(0, name, Box::new(cop), EngineOptions::read(|_| None))
    }

    fn with_options(id: usize, name: &str, cop: Box<dyn Cop>, options: EngineOptions) -> Self {
        Self {
            id,
            name: name.into(),
            cop,
            options,
            wants_tokens: false,
            wants_directives: false,
            multiline: false,
            has_start: AtomicBool::new(true),
            has_end: AtomicBool::new(true),
        }
    }

    pub(crate) fn name(&self) -> &Arc<str> {
        &self.name
    }

    pub(crate) fn severity(&self, asked: Option<Severity>) -> Severity {
        let configured = self.options.severity.or(asked);
        configured.unwrap_or_else(|| default_severity(&self.name))
    }

    pub(crate) fn corrects(&self) -> bool {
        self.options.corrects
    }

    pub(crate) fn hides_fixes(&self) -> bool {
        self.options.hides_fixes
    }

    /// RuboCop's `autocorrect?`.
    pub(crate) fn applies_fixes(&self, correcting: Correcting) -> bool {
        !self.options.hides_fixes && (correcting == Correcting::All || self.options.safe)
    }

    pub(crate) fn is_safe(&self) -> bool {
        self.options.safe
    }
}

/// The cops interested in one name.
#[derive(Default)]
pub(crate) struct ByName {
    sends: Vec<CopIndex>,
    csends: Vec<CopIndex>,
    /// `Kind::Block`.
    blocks: Vec<CopIndex>,
    /// `Kind::Numblock` and `Kind::Itblock`.
    implicit_blocks: Vec<CopIndex>,
    consts: Vec<CopIndex>,
}

/// The cops of one config, arranged for the scan. Shared by all files.
pub(crate) struct Plan {
    pub(crate) cops: Vec<ActiveCop>,
    pub(crate) wants_tokens: bool,
    enter: [Vec<CopIndex>; Kind::ALL.len()],
    leave: [Vec<CopIndex>; Kind::ALL.len()],
    /// The kinds of which some cop wants only the nodes that span lines.
    by_lines: [bool; Kind::ALL.len()],
    names: FxHashMap<String, u32>,
    by_name: Vec<ByName>,
    /// The places in `by_name` for names that start so and that no cop names, the longest first.
    /// Each has the place for setters after it.
    prefixes: Vec<(String, u32)>,
}

const NOT_LOOKED_UP: u32 = u32::MAX;
const NO_COP: u32 = u32::MAX - 1;
/// The place in `by_name` for setters that no cop names.
const SETTER: u32 = 0;

impl Plan {
    pub(crate) fn new(mut cops: Vec<ActiveCop>) -> Self {
        let mut plan = Self {
            cops: Vec::new(),
            wants_tokens: false,
            enter: [const { Vec::new() }; Kind::ALL.len()],
            leave: [const { Vec::new() }; Kind::ALL.len()],
            by_lines: [false; Kind::ALL.len()],
            names: FxHashMap::default(),
            by_name: vec![ByName::default()],
            prefixes: Vec::new(),
        };
        assert!(cops.len() < usize::from(CopIndex::MAX));
        let mut prefixed = Vec::new();
        for (index, cop) in cops.iter_mut().enumerate() {
            let interests = cop.cop.interests();
            plan.add(index as CopIndex, &interests);
            let prefixes = interests.call_prefixes.into_iter();
            prefixed.extend(prefixes.map(|prefix| (prefix, index as CopIndex)));
            cop.wants_tokens = interests.tokens;
            cop.wants_directives = interests.directives;
            cop.multiline = interests.multiline;
            plan.wants_tokens |= interests.tokens;
        }
        let setters = plan.by_name[SETTER as usize].sends.clone();
        // Without the cops that are called for all of the kind.
        let starting = |name: &str, kind: Kind| -> Vec<CopIndex> {
            let cops = prefixed
                .iter()
                .filter(|(prefix, _)| name.starts_with(prefix));
            let cops = cops.map(|(_, cop)| *cop);
            cops.filter(|cop| !plan.enter[kind as usize].contains(cop))
                .collect()
        };
        for (name, &index) in &plan.names {
            let cops = &mut plan.by_name[index as usize];
            merge(&mut cops.sends, &starting(name, Kind::Send));
            merge(&mut cops.csends, &starting(name, Kind::Csend));
            if is_setter(name) {
                merge(&mut cops.sends, &setters);
            }
        }
        for (prefix, _) in &prefixed {
            let index = plan.by_name.len() as u32;
            plan.prefixes.push((prefix.clone(), index));
            for others in [&[][..], &setters] {
                let mut cops = ByName::default();
                merge(&mut cops.csends, &starting(prefix, Kind::Csend));
                merge(&mut cops.sends, &starting(prefix, Kind::Send));
                merge(&mut cops.sends, others);
                plan.by_name.push(cops);
            }
        }
        let length = |(prefix, _): &(String, u32)| std::cmp::Reverse(prefix.len());
        plan.prefixes.sort_by_key(length);
        plan.cops = cops;
        plan
    }

    fn add(&mut self, cop: CopIndex, interests: &Interests) {
        if interests.multiline {
            // Those that are asked for by name have one of these kinds.
            let named = Kind::CALL
                .iter()
                .chain(Kind::ANY_BLOCK)
                .chain(&[Kind::Const]);
            for &kind in interests.kinds.iter().chain(named) {
                self.by_lines[kind as usize] = true;
            }
        }
        for &kind in &interests.kinds {
            subscribe(&mut self.enter[kind as usize], cop);
        }
        for &kind in &interests.leave {
            subscribe(&mut self.leave[kind as usize], cop);
        }
        if interests.every_call {
            subscribe(&mut self.enter[Kind::Send as usize], cop);
            subscribe(&mut self.enter[Kind::Csend as usize], cop);
        } else {
            for name in interests.sends.iter().chain(&interests.calls) {
                subscribe(&mut self.name(name).sends, cop);
            }
            let has_all = interests.kinds.contains(&Kind::Csend);
            for name in interests.calls.iter().filter(|_| !has_all) {
                subscribe(&mut self.name(name).csends, cop);
            }
        }
        if interests.setters {
            subscribe(&mut self.by_name[SETTER as usize].sends, cop);
        }
        for name in interests.blocks_of.iter().chain(&interests.plain_blocks_of) {
            subscribe(&mut self.name(name).blocks, cop);
        }
        for name in &interests.blocks_of {
            subscribe(&mut self.name(name).implicit_blocks, cop);
        }
        for name in &interests.consts {
            subscribe(&mut self.name(name).consts, cop);
        }
    }

    fn name(&mut self, name: &str) -> &mut ByName {
        let next = self.by_name.len() as u32;
        let index = *self.names.entry(name.to_owned()).or_insert(next);
        if index == next {
            self.by_name.push(ByName::default());
        }
        &mut self.by_name[index as usize]
    }

    /// Where the cops for a name are in `by_name`.
    fn place(&self, name: &str) -> u32 {
        if let Some(&index) = self.names.get(name) {
            return index;
        }
        let mut prefixes = self.prefixes.iter();
        let prefix = prefixes.find(|(prefix, _)| name.starts_with(prefix));
        match (prefix, is_setter(name)) {
            (Some((_, index)), is_setter) => index + u32::from(is_setter),
            (None, true) => SETTER,
            (None, false) => NO_COP,
        }
    }

    pub(crate) fn enter(&self, kind: Kind) -> &[CopIndex] {
        &self.enter[kind as usize]
    }

    pub(crate) fn leave(&self, kind: Kind) -> &[CopIndex] {
        &self.leave[kind as usize]
    }

    /// Whether it matters that a node of this kind spans lines.
    #[inline]
    pub(crate) fn is_by_lines(&self, kind: Kind) -> bool {
        self.by_lines[kind as usize]
    }

    /// The cops that asked for this node by its name, or its call's.
    #[inline]
    pub(crate) fn by_name(&self, node: Node<'_>, names: &mut Names) -> &[CopIndex] {
        type Asked = fn(&ByName) -> &[CopIndex];
        let (named, asked): (_, Asked) = match node.kind() {
            Kind::Send => (node, |cops| &cops.sends),
            Kind::Const => (node, |cops| &cops.consts),
            Kind::Csend => (node, |cops| &cops.csends),
            Kind::Block | Kind::Numblock | Kind::Itblock => {
                match node.send_node().filter(|call| call.kind().is_call()) {
                    Some(call) if node.kind() == Kind::Block => (call, |cops| &cops.blocks),
                    Some(call) => (call, |cops| &cops.implicit_blocks),
                    None => return &[],
                }
            }
            _ => return &[],
        };
        names.look_up(self, named).map_or(&[], asked)
    }
}

/// `foo=` or `[]=`, and no comparison.
fn is_setter(name: &str) -> bool {
    let assigned = name.strip_suffix('=').and_then(|name| name.chars().last());
    assigned.is_some_and(|last| last.is_alphanumeric() || matches!(last, '_' | ']'))
}

/// Keeps the order of the cops.
fn merge(list: &mut Vec<CopIndex>, cops: &[CopIndex]) {
    list.extend(cops);
    list.sort_unstable();
    list.dedup();
}

/// A cop that asks twice is called once.
fn subscribe(list: &mut Vec<CopIndex>, cop: CopIndex) {
    if list.last() != Some(&cop) {
        list.push(cop);
    }
}

/// For one file, which of the plan's names each of the file's names is. Hashing
/// a name once beats hashing it at every call.
#[derive(Default)]
pub(crate) struct Names(Vec<u32>);

impl Names {
    pub(crate) fn start(&mut self, count: usize) {
        self.0.clear();
        self.0.resize(count, NOT_LOOKED_UP);
    }

    fn look_up<'p>(&mut self, plan: &'p Plan, named: Node<'_>) -> Option<&'p ByName> {
        let entry = self.0.get_mut(named.name_index() as usize)?;
        if *entry == NOT_LOOKED_UP {
            *entry = named.name().map_or(NO_COP, |name| plan.place(name));
        }
        plan.by_name.get(*entry as usize)
    }
}

/// Plans by config and by the cops a file's directives switch on.
pub(crate) struct Plans<K> {
    plans: Mutex<PlanMap<K>>,
}

type PlanMap<K> = FxHashMap<(K, Vec<String>), Arc<Plan>>;

impl<K: Eq + Hash + Clone> Plans<K> {
    pub(crate) fn new() -> Self {
        Self {
            plans: Mutex::new(FxHashMap::default()),
        }
    }

    /// The plan for a config, built on first use.
    ///
    /// # Errors
    /// Those of `build`, which is then tried again the next time.
    pub(crate) fn get<E>(
        &self,
        config: &K,
        opted_in: &[String],
        build: impl FnOnce() -> Result<Vec<ActiveCop>, E>,
    ) -> Result<Arc<Plan>, E> {
        let key = (config.clone(), opted_in.to_vec());
        let mut plans = self.plans.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(plan) = plans.get(&key) {
            return Ok(plan.clone());
        }
        let plan = Arc::new(Plan::new(build()?));
        plans.insert(key, plan.clone());
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_read_as_rubocop_reads_them() {
        let read =
            |key: &str, value: Value| EngineOptions::read(|asked| (asked == key).then_some(&value));
        let text = |text: &str| Value::Str(text.into());
        assert!(EngineOptions::read(|_| None).corrects);
        assert!(read("AutoCorrect", text("contextual")).corrects);
        let off = read("AutoCorrect", Value::Bool(false));
        assert!(!off.corrects && off.hides_fixes);
        assert!(!read("SafeAutoCorrect", Value::Bool(false)).safe);
        let severity = read("Severity", text("error")).severity;
        assert_eq!(severity, Some(Severity::Error));
    }

    #[test]
    fn a_department_has_a_default_severity() {
        let of = |cop: &str| ActiveCop::plain(cop, Nothing).severity(None);
        assert_eq!(of("Lint/Void"), Severity::Warning);
        assert_eq!(of("Security/Eval"), Severity::Warning);
        assert_eq!(of("Metrics/AbcSize"), Severity::Refactor);
        assert_eq!(of("Style/Lambda"), Severity::Convention);
        let asked = ActiveCop::plain("Metrics/AbcSize", Nothing).severity(Some(Severity::Error));
        assert_eq!(asked, Severity::Error);
    }

    struct Nothing;

    impl Cop for Nothing {
        fn interests(&self) -> Interests {
            Interests::new()
        }
    }

    #[test]
    fn a_plan_is_built_once_per_config_and_opted_in_cops() {
        let plans = Plans::new();
        let built = std::cell::Cell::new(0);
        let build = || {
            built.set(built.get() + 1);
            Ok::<_, ()>(Vec::new())
        };
        let first = plans.get(&1, &[], build).unwrap();
        assert!(Arc::ptr_eq(&first, &plans.get(&1, &[], build).unwrap()));
        plans.get(&2, &[], build).unwrap();
        plans.get(&1, &["Style/A".into()], build).unwrap();
        assert_eq!(built.get(), 3);
    }
}
