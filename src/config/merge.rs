//! How one config layer overrides another. Follows `ConfigLoaderResolver`.

use super::value::{Map, Value};

#[derive(Clone, Copy, Default)]
pub(crate) struct MergeOptions<'a> {
    pub(crate) inherit_mode: Option<&'a Map>,
    /// A `nil` in the derived hash removes the key.
    pub(crate) unset_nil: bool,
}

/// `derived` on top of `base`, at every level. Arrays replace each other
/// unless `inherit_mode` asks for a union.
pub(crate) fn merge(base: &Map, derived: &Map, options: MergeOptions<'_>) -> Map {
    let mut result = base.clone();
    for (key, value) in derived.iter() {
        let Some(old) = base.get(key) else {
            result.insert(key, value.clone());
            continue;
        };
        let merged = if options.unset_nil && *value == Value::Null {
            result.remove(key);
            continue;
        } else if let (Value::Map(old), Value::Map(new)) = (old, value) {
            Value::Map(merge(old, new, options))
        } else if wants_union(base, derived, options.inherit_mode, key) {
            union(old, value)
        } else {
            value.clone()
        };
        result.insert(key, merged);
    }
    result
}

/// `Array(a) | Array(b)`
pub(crate) fn union(a: &Value, b: &Value) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for item in a.to_list().into_iter().chain(b.to_list()) {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    Value::List(out)
}

fn wants_union(base: &Map, derived: &Map, root: Option<&Map>, key: &str) -> bool {
    let is_list = |map: &Map| matches!(map.get(key), Some(Value::List(_)));
    if !is_list(base) && !is_list(derived) {
        return false;
    }
    for mode in [
        derived.section("inherit_mode"),
        base.section("inherit_mode"),
    ] {
        if lists(mode, "override", key) {
            return false;
        }
        if lists(mode, "merge", key) {
            return true;
        }
    }
    lists(root, "merge", key)
}

pub(crate) fn lists(mode: Option<&Map>, kind: &str, key: &str) -> bool {
    match mode.and_then(|mode| mode.get(kind)) {
        Some(Value::List(names)) => names.iter().any(|name| name.as_str() == Some(key)),
        Some(Value::Str(names)) => names.contains(key),
        _ => false,
    }
}

pub(crate) fn is_disabled(hash: &Map, section: &str) -> bool {
    hash.section(section)
        .is_some_and(|s| s.get("Enabled") == Some(&Value::Bool(false)))
}

/// A cop switched on inside a department that is switched off stays on.
pub(crate) fn override_department_setting_for_cops(base: &Map, derived: &mut Map) {
    let names: Vec<String> = derived
        .keys()
        .filter(|key| {
            key.rfind('/')
                .is_some_and(|i| is_disabled(derived, &key[..i]) || is_disabled(base, &key[..i]))
        })
        .map(str::to_string)
        .collect();
    for name in names {
        if let Some(Value::Map(cop)) = derived.get_mut(&name)
            && cop.get("Enabled").is_some_and(Value::is_truthy)
        {
            cop.insert("Enabled", Value::Str("override_department".into()));
        }
    }
}

/// Switching a department off reaches the cops its base switched on.
pub(crate) fn override_enabled_for_disabled_departments(base: &Map, derived: &mut Map) {
    let departments: Vec<&str> = derived
        .keys()
        .filter(|key| is_disabled(derived, key))
        .collect();
    let mut switched_off = Vec::new();
    for department in departments {
        for (cop, options) in base.iter() {
            let inside = cop
                .strip_prefix(department)
                .is_some_and(|rest| rest.starts_with('/'));
            if inside && options.as_map().and_then(|o| o.get("Enabled")) == Some(&Value::Bool(true))
            {
                switched_off.push(cop.to_string());
            }
        }
    }
    for cop in switched_off {
        let off = Map::from_iter([("Enabled", Value::Bool(false))]);
        match derived.get_mut(&cop) {
            Some(Value::Map(options)) => {
                if !options.contains_key("Enabled") {
                    options.insert("Enabled", Value::Bool(false));
                }
            }
            Some(_) => {}
            None => {
                derived.insert(cop, Value::Map(off));
            }
        }
    }
}

/// Each section's `Preview` settings, applied or dropped.
pub(crate) fn apply_preview(hash: &mut Map, preview: bool) {
    for (_, section) in hash.iter_mut() {
        let Value::Map(section) = section else {
            continue;
        };
        if !matches!(section.get("Preview"), Some(Value::Map(_))) {
            continue;
        }
        if let Some(Value::Map(settings)) = section.remove("Preview")
            && preview
        {
            for (key, value) in settings {
                section.insert(key, value);
            }
        }
    }
}

/// Under preview, `Exclude` lists merge unless the config says otherwise.
pub(crate) fn with_preview_exclude(mode: &Map, preview: bool) -> Map {
    let mut mode = mode.clone();
    if preview
        && !lists(Some(&mode), "override", "Exclude")
        && !lists(Some(&mode), "merge", "Exclude")
    {
        let mut merge = mode.get("merge").map(Value::to_list).unwrap_or_default();
        merge.push(Value::Str("Exclude".into()));
        mode.insert("merge", Value::List(merge));
    }
    mode
}

#[cfg(test)]
mod tests {
    use super::super::yaml::parse;
    use super::*;

    fn map(text: &str) -> Map {
        match parse(text).unwrap().root {
            Value::Map(map) => map,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nil_unsets_only_when_asked() {
        let (base, derived) = (map("a: {x: 1, y: 2}"), map("a: {x: ~}"));
        let unset = MergeOptions {
            unset_nil: true,
            ..MergeOptions::default()
        };
        assert_eq!(merge(&base, &derived, unset), map("a: {y: 2}"));
        assert_eq!(
            merge(&base, &derived, MergeOptions::default()),
            map("a: {x: ~, y: 2}")
        );
    }

    #[test]
    fn local_inherit_mode_beats_the_root() {
        let root = map("merge: [Exclude]");
        let options = MergeOptions {
            inherit_mode: Some(&root),
            unset_nil: false,
        };
        let base = map("A: {Exclude: [a]}\nB: {Exclude: [a]}");
        let derived =
            map("A: {Exclude: [b, a]}\nB: {inherit_mode: {override: [Exclude]}, Exclude: [b]}");
        let merged = merge(&base, &derived, options);
        assert_eq!(
            merged
                .section("A")
                .unwrap()
                .get("Exclude")
                .unwrap()
                .inspect(),
            r#"["a", "b"]"#
        );
        assert_eq!(
            merged
                .section("B")
                .unwrap()
                .get("Exclude")
                .unwrap()
                .inspect(),
            r#"["b"]"#
        );
    }
}
