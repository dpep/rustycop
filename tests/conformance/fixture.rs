//! Recorded RuboCop examples. `tests/fixtures/README.md` describes the format.

use rustycop::plugin::Value;
use rustycop::testing::Allowed;
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::path::Path;

/// One offense as `rubocop -f json` prints it: lines and columns from 1,
/// offsets from 0, all in characters.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Offense {
    pub(crate) start_line: u32,
    pub(crate) start_column: u32,
    pub(crate) last_line: u32,
    pub(crate) last_column: u32,
    pub(crate) length: u32,
    pub(crate) severity: String,
    pub(crate) message: String,
    /// By a directive.
    pub(crate) suppressed: bool,
    pub(crate) correctable: bool,
    pub(crate) correction: Option<Correction>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Correction {
    pub(crate) safe: bool,
    /// In the order RuboCop prints them.
    pub(crate) edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Edit {
    pub(crate) begin_pos: u32,
    pub(crate) end_pos: u32,
    pub(crate) replacement: String,
}

/// An offense another cop reported, as `Lint/RedundantCopDisableDirective` sees it.
#[derive(Clone, Debug)]
pub(crate) struct Prior {
    pub(crate) cop: String,
    pub(crate) first_line: u32,
    pub(crate) last_line: u32,
}

/// One source to lint with one cop.
#[derive(Clone, Debug)]
pub(crate) struct Case {
    /// `style/not_spec.rb:12`, then `.2` for the second example recorded from
    /// that line, then `/corrected` when the source is an example's fixed one.
    pub(crate) id: String,
    pub(crate) cop: String,
    pub(crate) source: Vec<u8>,
    /// Relative to the project root, `/project`. Without one, RuboCop applies
    /// neither Include nor Exclude.
    pub(crate) file: Option<String>,
    pub(crate) ruby: (u8, u8),
    /// The whole config, by cop name and `AllCops`. Merge nothing into it: an
    /// option that is absent here was absent for RuboCop too. Symbol keys are
    /// written `:name`.
    pub(crate) config: BTreeMap<String, Value>,
    /// What the other cops reported. Only `Lint/RedundantCopDisableDirective`
    /// has it, and without it that cop reports nothing.
    pub(crate) prior: Option<Vec<Prior>>,
    pub(crate) expected: Vec<Offense>,
    /// Which settings would have allowed it, for `--auto-gen-config`.
    pub(crate) allowed: Allowed,
}

impl Case {
    /// Only our examples record what directives suppress.
    pub(crate) fn records_suppressed(&self) -> bool {
        self.id.starts_with("ours/")
    }
}

/// The recorded cases of one cop.
#[derive(Clone, Debug)]
pub(crate) struct CopCases {
    pub(crate) cop: String,
    pub(crate) cases: Vec<Case>,
}

/// Every cop in the index under `dir`. An error if any file is missing, or is
/// not the one that was recorded.
pub(crate) fn load(dir: &Path) -> Result<Vec<CopCases>, String> {
    let index = read(&dir.join("index.tsv"))?;
    let index = String::from_utf8_lossy(&index);
    let shared = match dir.join("shared.json") {
        path if path.exists() => serde_json::from_slice(&read(&path)?)
            .map_err(|error| format!("{}: {error}", path.display()))?,
        _ => Map::new(),
    };
    let shared = &shared;
    let files: Vec<&str> = index.lines().collect();
    if files.is_empty() {
        return Err(format!("{}: no fixtures", dir.display()));
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let share = files.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let parts: Vec<_> = files
            .chunks(share)
            .map(|part| scope.spawn(|| part.iter().map(|row| load_cop(dir, row, shared)).collect()))
            .collect();
        let parts: Result<Vec<Vec<_>>, String> = parts
            .into_iter()
            .map(|part| part.join().expect("loading fixtures"))
            .collect();
        Ok(parts?.concat())
    })
}

fn load_cop(dir: &Path, row: &str, shared: &Map<String, Json>) -> Result<CopCases, String> {
    let [cop, examples, hash] = row.split('\t').collect::<Vec<_>>()[..] else {
        return Err(format!("index.tsv: cannot read {row:?}"));
    };
    let text = read(&dir.join(format!("{cop}.json")))?;
    if format!("{:016x}", fnv1a(&text)) != hash {
        return Err(format!(
            "{cop}.json is not what script/record.sh wrote. Expectations come from RuboCop; \
             a difference we accept belongs in known-differences.tsv"
        ));
    }
    let json: Json = serde_json::from_slice(&text).map_err(|e| format!("{cop}.json: {e}"))?;
    let found = list(&json["examples"]).len();
    if found == 0 || found.to_string() != examples {
        return Err(format!("{cop}.json has {found} examples, not {examples}"));
    }
    Ok(parse(&json, shared))
}

/// The cases in one fixture file. `shared` are sections that each has in its config.
///
/// # Panics
/// On a malformed file: fixtures are generated, so that is a bug here.
pub(crate) fn parse(json: &Json, shared: &Map<String, Json>) -> CopCases {
    let cop = string(&json["cop"]);
    let defaults = object(&json["defaults"]);
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut cases = Vec::new();
    for example in list(&json["examples"]) {
        let mut id = string(&example["spec"]);
        let nth = seen.entry(id.clone()).or_default();
        *nth += 1;
        if *nth > 1 {
            id = format!("{id}.{nth}");
        }
        let case = case(id, &cop, defaults, shared, example);
        let corrected = example.get("corrected").map(|source_lines| Case {
            id: format!("{}/corrected", case.id),
            source: source(source_lines),
            expected: example.get("left").map(offenses).unwrap_or_default(),
            allowed: allowed(example.get("left_allows")),
            ..case.clone()
        });
        cases.push(case);
        cases.extend(corrected);
    }
    CopCases { cop, cases }
}

fn case(
    id: String,
    cop: &str,
    defaults: &Map<String, Json>,
    shared: &Map<String, Json>,
    example: &Json,
) -> Case {
    let (major, minor) = example["ruby"].as_str().unwrap().split_once('.').unwrap();
    let mut config = example.get("config").map(object).cloned();
    let config = config.get_or_insert_default();
    for (name, section) in shared {
        config.entry(name).or_insert_with(|| section.clone());
    }
    if example.get("bare").is_none() {
        let mut own = defaults.clone();
        if let Some(options) = config.get(cop) {
            own.extend(object(options).clone());
        }
        config.insert(cop.into(), own.into());
    }
    let all_cops = config.entry("AllCops").or_insert_with(|| Map::new().into());
    let all_cops = all_cops.as_object_mut().unwrap();
    all_cops
        .entry("TargetRubyVersion")
        .or_insert_with(|| format!("{major}.{minor}").parse::<f64>().unwrap().into());

    let mut expected = offenses(&example["offenses"]);
    for offense in example.get("suppressed").into_iter().flat_map(offenses) {
        expected.push(Offense {
            suppressed: true,
            ..offense
        });
    }

    Case {
        id,
        cop: cop.into(),
        source: source(&example["source"]),
        file: example.get("file").map(string),
        ruby: (major.parse().unwrap(), minor.parse().unwrap()),
        config: config.iter().map(|(k, v)| (k.clone(), value(v))).collect(),
        prior: example.get("prior").map(|prior| {
            let prior = list(prior).iter();
            prior
                .map(|offense| Prior {
                    cop: string(&offense[0]),
                    first_line: number(&offense[1]),
                    last_line: number(&offense[2]),
                })
                .collect()
        }),
        expected,
        allowed: allowed(example.get("allows")),
    }
}

fn allowed(notes: Option<&Json>) -> Allowed {
    let mut allowed = Allowed::default();
    for note in notes.into_iter().flat_map(list) {
        let fields: Vec<String> = list(note).iter().map(string).collect();
        allowed.read(&fields).expect("a note");
    }
    allowed
}

fn offenses(json: &Json) -> Vec<Offense> {
    let offense = |json: &Json| Offense {
        start_line: number(&json["at"][0]),
        start_column: number(&json["at"][1]),
        last_line: number(&json["at"][2]),
        last_column: number(&json["at"][3]),
        length: number(&json["at"][4]),
        severity: string(&json["severity"]),
        message: string(&json["message"]),
        suppressed: false,
        correctable: json["correctable"].as_bool().unwrap(),
        correction: json.get("edits").map(|edits| Correction {
            safe: json["safe"].as_bool().unwrap(),
            edits: list(edits)
                .iter()
                .map(|edit| Edit {
                    begin_pos: number(&edit[0]),
                    end_pos: number(&edit[1]),
                    replacement: replacement(&edit[2]),
                })
                .collect(),
        }),
    };
    list(json).iter().map(offense).collect()
}

/// `Lint/UselessTimes` passes its corrector an array, and so RuboCop prints one.
fn replacement(json: &Json) -> String {
    match json {
        Json::Array(parts) => parts.iter().map(string).collect(),
        text => string(text),
    }
}

/// Lines joined by newlines, or hex for a source that is not UTF-8.
fn source(json: &Json) -> Vec<u8> {
    if let Some(hex) = json.get("hex") {
        let hex = hex.as_str().unwrap();
        let byte = |at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        return (0..hex.len()).step_by(2).map(byte).collect();
    }
    let lines: Vec<&str> = list(json).iter().map(|l| l.as_str().unwrap()).collect();
    lines.join("\n").into_bytes()
}

/// `$symbol`, `$regexp` and `$float` tag what JSON has no type for.
fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(items) => Value::List(items.iter().map(value).collect()),
        Json::Object(map) => {
            let tag = |name| (map.len() == 1).then(|| map.get(name)).flatten();
            if let Some(name) = tag("$symbol") {
                Value::Symbol(string(name))
            } else if let Some(regexp) = tag("$regexp") {
                Value::Regexp(string(regexp))
            } else if let Some(float) = tag("$float") {
                Value::Float(string(float).parse().unwrap())
            } else {
                Value::Map(map.iter().map(|(k, v)| (k.clone(), value(v))).collect())
            }
        }
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    })
}

fn list(json: &Json) -> &Vec<Json> {
    json.as_array().expect("a list")
}

fn object(json: &Json) -> &Map<String, Json> {
    json.as_object().expect("a map")
}

fn string(json: &Json) -> String {
    json.as_str().expect("a string").into()
}

fn number(json: &Json) -> u32 {
    json.as_u64().expect("a number").try_into().unwrap()
}
