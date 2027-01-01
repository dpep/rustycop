//! Hashes.

use super::ir::Place;
use super::methods::{Args, Method};
use super::run::{Flow, Run, pair};
use super::value::{Dict, Fallback, Value};

type Found<'r> = Flow<'r, Option<Value<'r>>>;

impl<'r> Run<'r, '_, '_> {
    pub(super) fn hash(&self, method: Method, dict: &Dict<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        let at = x.call.at;
        if !x.keywords.is_empty() {
            return Ok(None);
        }
        if x.call.given.is_some() {
            return self.hash_with_block(method, dict, x);
        }
        let keys = || dict.to_vec().into_iter().map(|(key, _)| key);
        let values = || dict.to_vec().into_iter().map(|(_, value)| value);
        Ok(Some(match (method, x.args) {
            (Method::At, [key]) => self.at_key(dict, key, at)?,
            (Method::Fetch, [key]) => match self.find_key(dict, key, at)? {
                Some((_, value)) => value,
                None => return self.escape(at, "`fetch` of a key that isn't there"),
            },
            (Method::Fetch, [key, default]) => match self.find_key(dict, key, at)? {
                Some((_, value)) => value,
                None => default.clone(),
            },
            (Method::Dig, [key, rest @ ..]) => {
                let value = self.at_key(dict, key, at)?;
                self.dig(value, rest, at)?
            }
            (Method::HasKey | Method::Includes, [key]) => {
                Value::Bool(self.find_key(dict, key, at)?.is_some())
            }
            (Method::SetAt, [key, value]) => {
                self.store(dict, key.clone(), value.clone(), at)?;
                value.clone()
            }
            (Method::Delete, [key]) => match self.find_key(dict, key, at)? {
                Some((n, value)) => {
                    let Dict::Own(pairs) = dict else {
                        return self.escape(at, "changing a constant");
                    };
                    pairs.values.borrow_mut().remove(n);
                    value
                }
                None => Value::Nil,
            },
            (Method::Merge, others) => {
                let Some(merged) = copy(dict) else {
                    return self.escape(at, "`merge` of a hash with a default");
                };
                for other in others {
                    let Value::Hash(other) = other else {
                        return Ok(None);
                    };
                    for (key, value) in other.to_vec() {
                        self.store(&merged, key, value, at)?;
                    }
                }
                Value::Hash(merged)
            }
            (Method::Keys, []) => Value::array(keys()),
            (Method::Values, []) => Value::array(values()),
            (Method::ValuesAt, wanted) => {
                let found = wanted.iter().map(|key| self.at_key(dict, key, at));
                Value::list(found.collect::<Flow<'r, _>>()?)
            }
            (Method::FetchValues, wanted) => {
                let mut found = Vec::new();
                for key in wanted {
                    let Some((_, value)) = self.find_key(dict, key, at)? else {
                        return self.escape(at, "`fetch_values` of a key that isn't there");
                    };
                    found.push(value);
                }
                Value::list(found)
            }
            (Method::HasValue, [wanted]) => {
                for value in values() {
                    if self.eq(&value, wanted, at)? {
                        return Ok(Some(Value::Bool(true)));
                    }
                }
                Value::Bool(false)
            }
            (Method::Key, [wanted]) => {
                for (key, value) in dict.to_vec() {
                    if self.eq(&value, wanted, at)? {
                        return Ok(Some(key));
                    }
                }
                Value::Nil
            }
            (Method::Invert, []) => {
                let inverted = Dict::new(Vec::new());
                for (key, value) in dict.to_vec() {
                    self.store(&inverted, value, key, at)?;
                }
                Value::Hash(inverted)
            }
            (Method::EachKey, []) => Value::Each(keys().collect()),
            (Method::EachValue, []) => Value::Each(values().collect()),
            (Method::Length | Method::Size | Method::Count, []) => Value::Int(dict.len() as i64),
            (Method::IsEmpty, []) => Value::Bool(dict.len() == 0),
            (Method::ToH, []) => Value::Hash(dict.clone()),
            // What these yield depends on how many parameters the block has.
            (Method::Each | Method::EachPair | Method::Select | Method::Reject, []) => {
                return Ok(None);
            }
            (method, _) => {
                let whole = Value::Hash(dict.clone());
                return self.enumerable(method, &|n| dict.get(n).map(pair), x, whole);
            }
        }))
    }

    fn hash_with_block(&self, method: Method, dict: &Dict<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        let (at, base) = (x.call.at, x.base);
        let given = x.call.given.as_ref().expect("asked before");
        let run = |args: &[Value<'r>]| self.run_given(given, args, at, base);
        let size = dict.len();
        let all = dict.to_vec();
        let found = match (method, x.args) {
            (Method::Select | Method::Filter | Method::Reject, []) => {
                let mut kept = Vec::new();
                for (key, value) in all {
                    let answer = run(&[key.clone(), value.clone()])?;
                    if self.truthy(&answer, at)? == (method != Method::Reject) {
                        kept.push((key, value));
                    }
                }
                Value::Hash(Dict::new(kept))
            }
            (Method::EachKey, []) => {
                for (key, _) in all {
                    run(&[key])?;
                }
                Value::Hash(dict.clone())
            }
            (Method::EachValue, []) => {
                for (_, value) in all {
                    run(&[value])?;
                }
                Value::Hash(dict.clone())
            }
            (Method::TransformValues, []) => {
                let mut pairs = Vec::new();
                for (key, value) in all {
                    pairs.push((key, run(&[value])?));
                }
                Value::Hash(Dict::new(pairs))
            }
            (Method::TransformKeys, []) => {
                let hash = Dict::new(Vec::new());
                for (key, value) in all {
                    self.store(&hash, run(&[key])?, value, at)?;
                }
                Value::Hash(hash)
            }
            (Method::ToH, []) => {
                let hash = Dict::new(Vec::new());
                for (key, value) in all {
                    let (key, value) = self.as_pair(run(&[key, value])?, at)?;
                    self.store(&hash, key, value, at)?;
                }
                Value::Hash(hash)
            }
            (Method::Fetch, [key]) => match self.find_key(dict, key, at)? {
                Some((_, value)) => value,
                None => run(std::slice::from_ref(key))?,
            },
            (Method::Merge | Method::Delete, _) => return Ok(None),
            (method, _) => {
                let method = if method == Method::EachPair {
                    Method::Each
                } else {
                    method
                };
                let whole = Value::Hash(dict.clone());
                match self.enumerable(method, &|n| dict.get(n).map(pair), x, whole)? {
                    Some(value) => value,
                    None => return Ok(None),
                }
            }
        };
        if dict.len() != size {
            return self.escape(at, "a hash that changes while something goes through it");
        }
        Ok(Some(found))
    }

    /// `hash[key]`, with what it has for a key that isn't there.
    pub(super) fn at_key(&self, dict: &Dict<'r>, key: &Value<'r>, at: Place) -> Flow<'r> {
        if let Some((_, value)) = self.find_key(dict, key, at)? {
            return Ok(value);
        }
        match dict {
            Dict::Ref(_) => Ok(Value::Nil),
            Dict::Own(pairs) => match &pairs.fallback {
                Fallback::Value(value) => Ok(value.clone()),
                Fallback::Block(block) => {
                    let args = [Value::Hash(dict.clone()), key.clone()];
                    self.run_ref(*block, &args, at)
                }
            },
        }
    }

    /// Without the default.
    pub(super) fn at_key_only(
        &self,
        dict: &Dict<'r>,
        key: &Value<'r>,
        at: Place,
    ) -> Flow<'r, Option<Value<'r>>> {
        Ok(self.find_key(dict, key, at)?.map(|(_, value)| value))
    }

    /// A key's place and value.
    fn find_key(
        &self,
        dict: &Dict<'r>,
        key: &Value<'r>,
        at: Place,
    ) -> Flow<'r, Option<(usize, Value<'r>)>> {
        self.charge(dict.len() / 8, at)?;
        let mut n = 0;
        while let Some((known, value)) = dict.get(n) {
            if self.eql(&known, key, at)? {
                return Ok(Some((n, value)));
            }
            n += 1;
        }
        if let (0, Value::Opaque(_) | Value::Truth(_)) = (n, key) {
            return self.escape(at, format!("{} as a key", key.class_name()));
        }
        Ok(None)
    }

    /// `hash[key] = value`
    pub(super) fn store(
        &self,
        dict: &Dict<'r>,
        key: Value<'r>,
        value: Value<'r>,
        at: Place,
    ) -> Flow<'r, ()> {
        let Dict::Own(pairs) = dict else {
            return self.escape(at, "changing a constant");
        };
        if let Value::Block(_) = value {
            return self.escape(at, "a block in a hash");
        }
        let found = self.find_key(dict, &key, at)?;
        self.allow_size(dict.len() * 64, at)?;
        let mut pairs = pairs.values.borrow_mut();
        match found {
            Some((n, _)) => pairs[n].1 = value,
            None => pairs.push((key, value)),
        }
        Ok(())
    }

    pub(super) fn dig(&self, value: Value<'r>, keys: &[Value<'r>], at: Place) -> Flow<'r> {
        let [key, rest @ ..] = keys else {
            return Ok(value);
        };
        let value = match (&value, key) {
            (Value::Nil, _) => return Ok(Value::Nil),
            (Value::Hash(dict), _) => self.at_key(dict, key, at)?,
            (Value::Array(list), Value::Int(_)) => self
                .index(key, list.len())
                .and_then(|n| list.get(n))
                .unwrap_or(Value::Nil),
            _ => return self.escape(at, format!("`dig` in {}", value.class_name())),
        };
        self.dig(value, rest, at)
    }

    /// What `to_h` takes for a key and its value.
    pub(super) fn as_pair(&self, value: Value<'r>, at: Place) -> Flow<'r, (Value<'r>, Value<'r>)> {
        if let Value::Array(list) = &value
            && let [key, value] = &list.to_vec()[..]
        {
            return Ok((key.clone(), value.clone()));
        }
        self.escape(at, format!("`to_h` of {}", value.class_name()))
    }
}

/// `None` if it has a default, which the copy would have to have too.
fn copy<'r>(dict: &Dict<'r>) -> Option<Dict<'r>> {
    if let Dict::Own(pairs) = dict
        && !matches!(pairs.fallback, Fallback::Value(Value::Nil))
    {
        return None;
    }
    Some(Dict::new(dict.to_vec()))
}
