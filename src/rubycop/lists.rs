//! Arrays, sets, and what can be gone through.

use super::ir::{Given, Params};
use super::methods::{Args, Method, bounds};
use super::run::{Flow, Run};
use super::value::{Dict, List, Value};
use std::cell::RefMut;
use std::rc::Rc;

type Found<'r> = Flow<'r, Option<Value<'r>>>;

impl<'r> Run<'r, '_, '_> {
    pub(super) fn array(&self, method: Method, list: &List<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        let at = x.call.at;
        if x.call.given.is_some() || !x.keywords.is_empty() {
            let whole = Value::Array(list.clone());
            if method == Method::MapInPlace {
                let Some(Value::Array(mapped)) =
                    self.enumerable(Method::Map, &|n| list.get(n), x, whole.clone())?
                else {
                    return Ok(None);
                };
                let (old, new) = (list.to_vec(), mapped.to_vec());
                let mut is_same = old.len() == new.len();
                for (old, new) in old.iter().zip(&new) {
                    is_same = is_same && self.eql(old, new, at)?;
                }
                // So may a constant.
                if !is_same {
                    *self.change(list, x)? = new;
                }
                return Ok(Some(whole));
            }
            if method == Method::SelectInPlace {
                let Some(Value::Array(kept)) =
                    self.enumerable(Method::Select, &|n| list.get(n), x, whole.clone())?
                else {
                    return Ok(None);
                };
                if kept.len() == list.len() {
                    return Ok(Some(Value::Nil));
                }
                *self.change(list, x)? = kept.to_vec();
                return Ok(Some(whole));
            }
            if let (Method::Product, [Value::Array(other)], Some(given)) =
                (method, x.args, &x.call.given)
            {
                for a in list.to_vec() {
                    for b in other.to_vec() {
                        self.run_given(given, &[Value::array([a.clone(), b])], at, x.base)?;
                    }
                }
                return Ok(Some(whole));
            }
            if method == Method::ReverseEach {
                let values = list.to_vec();
                let back = |n| values.len().checked_sub(n + 1).and_then(|n| values.get(n));
                return self.enumerable(Method::Each, &|n| back(n).cloned(), x, whole);
            }
            return self.enumerable(method, &|n| list.get(n), x, whole);
        }
        let size = list.len();
        self.charge(size / 8, at)?;
        Ok(Some(match (method, x.args) {
            (Method::ToA, []) => Value::Array(list.clone()),
            (Method::At, [index @ Value::Int(_)]) => self
                .index(index, size)
                .and_then(|n| list.get(n))
                .unwrap_or(Value::Nil),
            (Method::At, [Value::Ints(from, to, exclusive)]) => {
                match bounds(*from, *to, *exclusive, size) {
                    Some((from, to)) => Value::list(list.to_vec()[from..to].to_vec()),
                    None => Value::Nil,
                }
            }
            (Method::At, [Value::Int(from), Value::Int(count)]) if *count >= 0 => {
                match bounds(Some(*from), None, false, size) {
                    Some((from, _)) => {
                        let rest = list.to_vec().into_iter().skip(from);
                        Value::array(rest.take(*count as usize))
                    }
                    None => Value::Nil,
                }
            }
            (Method::Last, []) => size
                .checked_sub(1)
                .and_then(|n| list.get(n))
                .unwrap_or(Value::Nil),
            (Method::Last, [Value::Int(count)]) if *count >= 0 => {
                let skip = size.saturating_sub(*count as usize);
                Value::array(list.to_vec().into_iter().skip(skip))
            }
            (Method::Plus, [Value::Array(other)]) => {
                self.allow_size((size + other.len()) * 32, at)?;
                let mut values = list.to_vec();
                values.extend(other.to_vec());
                Value::list(values)
            }
            (Method::Times, [Value::Int(times)]) if *times >= 0 => {
                let times = *times as usize;
                self.allow_size(size.saturating_mul(times).saturating_mul(32), at)?;
                Value::list(vec![list.to_vec(); times].concat())
            }
            (Method::Minus | Method::Difference, [Value::Array(other)]) => {
                let other = other.to_vec();
                let mut values = Vec::new();
                for value in list.to_vec() {
                    if !self.has(&other, &value, x)? {
                        values.push(value);
                    }
                }
                Value::list(values)
            }
            (Method::Union, [Value::Array(other)]) => {
                let mut values = list.to_vec();
                values.extend(other.to_vec());
                Value::list(self.uniq(values, x)?)
            }
            (Method::Intersection, [Value::Array(other)]) => {
                let other = other.to_vec();
                let mut values = Vec::new();
                for value in self.uniq(list.to_vec(), x)? {
                    if self.has(&other, &value, x)? {
                        values.push(value);
                    }
                }
                Value::list(values)
            }
            (Method::Intersects, [Value::Array(other)]) => {
                let other = other.to_vec();
                for value in list.to_vec() {
                    if self.has(&other, &value, x)? {
                        return Ok(Some(Value::Bool(true)));
                    }
                }
                Value::Bool(false)
            }
            (Method::Push, [value]) => {
                self.change(list, x)?.push(value.clone());
                Value::Array(list.clone())
            }
            (Method::PushAll, values) => {
                self.change(list, x)?.extend(values.iter().cloned());
                Value::Array(list.clone())
            }
            (Method::Concat, [Value::Array(other)]) => {
                let values = other.to_vec();
                self.change(list, x)?.extend(values);
                Value::Array(list.clone())
            }
            // One beyond the end adds more than that element.
            (Method::SetAt, [index @ Value::Int(_), value]) => {
                let Some(n) = self.index(index, size).filter(|n| *n < size) else {
                    return Ok(None);
                };
                self.change(list, x)?[n] = value.clone();
                value.clone()
            }
            (Method::Unshift, values) => {
                self.change(list, x)?.splice(..0, values.iter().cloned());
                Value::Array(list.clone())
            }
            (Method::Pop, []) => self.change(list, x)?.pop().unwrap_or(Value::Nil),
            (Method::Shift, []) => {
                let mut values = self.change(list, x)?;
                match values.is_empty() {
                    true => Value::Nil,
                    false => values.remove(0),
                }
            }
            (Method::Fetch, [index @ Value::Int(_)]) => {
                match self.index(index, size).and_then(|n| list.get(n)) {
                    Some(value) => value,
                    None => return Ok(None),
                }
            }
            (Method::Dig, keys) => self.dig(Value::Array(list.clone()), keys, at)?,
            (Method::Length | Method::Size, []) => Value::Int(size as i64),
            (Method::IsEmpty, []) => Value::Bool(size == 0),
            (Method::Join, separator @ ([] | [Value::Str(_)])) => {
                let separator = match separator {
                    [Value::Str(text)] => &**text,
                    _ => "",
                };
                let mut text = String::new();
                for (n, value) in list.to_vec().iter().enumerate() {
                    if n > 0 {
                        text.push_str(separator);
                    }
                    if matches!(value, Value::Array(_)) {
                        return self.escape(at, "`join` of arrays in an array");
                    }
                    text.push_str(&self.to_s(value, at)?);
                    self.allow_size(text.len(), at)?;
                }
                Value::string(text)
            }
            (Method::Compact, []) => {
                let values = list.to_vec().into_iter();
                Value::array(values.filter(|value| !matches!(value, Value::Nil)))
            }
            (Method::Reverse, []) => Value::array(list.to_vec().into_iter().rev()),
            (Method::Flatten, []) => {
                let mut values = Vec::new();
                self.flatten(list, &mut values, 0, x)?;
                Value::list(values)
            }
            _ => {
                let whole = Value::Array(list.clone());
                return self.enumerable(method, &|n| list.get(n), x, whole);
            }
        }))
    }

    /// An array's values, to change them.
    fn change<'l>(
        &self,
        list: &'l List<'r>,
        x: &Args<'_, 'r>,
    ) -> Flow<'r, RefMut<'l, Vec<Value<'r>>>> {
        let List::Own(items) = list else {
            return self.escape(x.call.at, "changing a constant");
        };
        if items.frozen {
            return self.escape(x.call.at, "changing a frozen array");
        }
        if x.args.iter().any(|value| matches!(value, Value::Block(_))) {
            return self.escape(x.call.at, "a block in an array");
        }
        let values = items.values.borrow_mut();
        self.allow_size(values.len() * 32, x.call.at)?;
        Ok(values)
    }

    pub(super) fn set(&self, method: Method, list: &List<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        if x.call.given.is_none() {
            match (method, x.args) {
                (Method::Length | Method::Size, []) => {
                    return Ok(Some(Value::Int(list.len() as i64)));
                }
                (Method::IsEmpty, []) => return Ok(Some(Value::Bool(list.len() == 0))),
                (Method::ToSet, []) => return Ok(Some(Value::Set(list.clone()))),
                (Method::Push | Method::Add | Method::AddNew, [value]) => {
                    let is_new = !self.has(&list.to_vec(), value, x)?;
                    if is_new {
                        self.change(list, x)?.push(value.clone());
                    }
                    return Ok(Some(match method {
                        Method::AddNew if !is_new => Value::Nil,
                        _ => Value::Set(list.clone()),
                    }));
                }
                (Method::Plus | Method::Union, [Value::Array(other) | Value::Set(other)]) => {
                    let mut values = list.to_vec();
                    values.extend(other.to_vec());
                    let values = self.uniq(values, x)?;
                    return Ok(Some(Value::Set(List::new(values))));
                }
                (Method::Minus, [Value::Array(other) | Value::Set(other)]) => {
                    let (mut kept, other) = (Vec::new(), other.to_vec());
                    for value in list.to_vec() {
                        if !self.has(&other, &value, x)? {
                            kept.push(value);
                        }
                    }
                    return Ok(Some(Value::Set(List::new(kept))));
                }
                _ => {}
            }
        } else if !matches!(
            method,
            Method::Any | Method::All | Method::None | Method::Find | Method::Map | Method::Each
        ) {
            // `select` and friends give another set.
            return Ok(None);
        }
        let whole = Value::Set(list.clone());
        self.enumerable(method, &|n| list.get(n), x, whole)
    }

    /// See `Value::Partly`.
    pub(super) fn partly(&self, method: Method, list: &List<'r>, x: &Args<'_, 'r>) -> Found<'r> {
        if x.call.given.is_some() || !x.keywords.is_empty() {
            return Ok(None);
        }
        Ok(Some(match (method, x.args) {
            (Method::ToSet, []) => Value::Partly(list.clone()),
            (
                Method::Plus | Method::Union,
                [Value::Array(other) | Value::Set(other) | Value::Partly(other)],
            ) => {
                let mut values = list.to_vec();
                values.extend(other.to_vec());
                Value::Partly(List::new(values))
            }
            (Method::Includes, [wanted]) => match self.has(&list.to_vec(), wanted, x)? {
                true => Value::Bool(true),
                false => return Ok(None),
            },
            _ => return Ok(None),
        }))
    }

    pub(super) fn each(
        &self,
        method: Method,
        values: &Rc<[Value<'r>]>,
        x: &Args<'_, 'r>,
    ) -> Found<'r> {
        // Ruby hands these over as several values, and what a block with one
        // parameter makes of that depends on the method.
        let one = match &x.call.given {
            Some(Given::Block(block)) => match &block.params {
                Params::Each(targets) => !targets.takes_apart(),
                Params::Whole(_) => true,
            },
            Some(_) => true,
            None => false,
        };
        if one && values.iter().any(|value| matches!(value, Value::Array(_))) {
            return self.escape(x.call.at, "pairs taken as one parameter");
        }
        let whole = Value::Opaque("what an enumerator goes through");
        self.enumerable(method, &|n| values.get(n).cloned(), x, whole)
    }

    fn has(&self, list: &[Value<'r>], wanted: &Value<'r>, x: &Args<'_, 'r>) -> Flow<'r, bool> {
        self.charge(list.len() / 8, x.call.at)?;
        for value in list {
            if self.eql(value, wanted, x.call.at)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn uniq(&self, values: Vec<Value<'r>>, x: &Args<'_, 'r>) -> Flow<'r, Vec<Value<'r>>> {
        let mut seen: Vec<Value<'r>> = Vec::new();
        for value in values {
            if !self.has(&seen, &value, x)? {
                seen.push(value);
            }
        }
        Ok(seen)
    }

    fn flatten(
        &self,
        list: &List<'r>,
        into: &mut Vec<Value<'r>>,
        depth: usize,
        x: &Args<'_, 'r>,
    ) -> Flow<'r, ()> {
        if depth > 50 {
            return self.escape(x.call.at, "an array that contains itself");
        }
        self.charge(list.len(), x.call.at)?;
        for value in list.to_vec() {
            match &value {
                Value::Array(list) => self.flatten(list, into, depth + 1, x)?,
                // Ruby asks each for `to_ary`, and a method's `args` have one.
                Value::Node(node) if node.kind() == crate::tree::Kind::Args => {
                    return self.escape(x.call.at, "`flatten` of an `args` node");
                }
                _ => into.push(value),
            }
        }
        Ok(())
    }

    /// What `Enumerable` has. `whole` is what `each` gives back.
    pub(super) fn enumerable(
        &self,
        method: Method,
        get: &dyn Fn(usize) -> Option<Value<'r>>,
        x: &Args<'_, 'r>,
        whole: Value<'r>,
    ) -> Found<'r> {
        if !x.keywords.is_empty() {
            return Ok(None);
        }
        match &x.call.given {
            Some(given) => self.with_block(method, get, given, x, whole),
            None => self.without_block(method, get, x),
        }
    }

    fn without_block(
        &self,
        method: Method,
        get: &dyn Fn(usize) -> Option<Value<'r>>,
        x: &Args<'_, 'r>,
    ) -> Found<'r> {
        let at = x.call.at;
        let all = || (0..).map_while(get);
        Ok(Some(match (method, x.args) {
            (Method::First, []) => get(0).unwrap_or(Value::Nil),
            (Method::First | Method::Take, [Value::Int(count)]) if *count >= 0 => {
                Value::array(all().take(*count as usize))
            }
            (Method::Drop, [Value::Int(count)]) if *count >= 0 => {
                Value::array(all().skip(*count as usize))
            }
            (Method::ToA, []) => Value::array(all()),
            (Method::Count, []) => Value::Int(all().count() as i64),
            (Method::Includes, [wanted]) => {
                for value in all() {
                    self.charge(1, at)?;
                    if self.eq(&value, wanted, at)? {
                        return Ok(Some(Value::Bool(true)));
                    }
                }
                Value::Bool(false)
            }
            (Method::Any | Method::All | Method::None, [wanted]) => {
                let until = method != Method::All;
                for value in all() {
                    if self.case_eq(wanted, &value, at)? == until {
                        return Ok(Some(Value::Bool(method == Method::Any)));
                    }
                }
                Value::Bool(method != Method::Any)
            }
            (Method::Any | Method::All | Method::None | Method::One, []) => {
                let mut yes = 0;
                let mut no = 0;
                for value in all() {
                    match self.truthy(&value, at)? {
                        true => yes += 1,
                        false => no += 1,
                    }
                }
                Value::Bool(match method {
                    Method::Any => yes > 0,
                    Method::All => no == 0,
                    Method::None => yes == 0,
                    _ => yes == 1,
                })
            }
            (Method::Index, [wanted]) => {
                for (n, value) in all().enumerate() {
                    if self.eq(&value, wanted, at)? {
                        return Ok(Some(Value::Int(n as i64)));
                    }
                }
                Value::Nil
            }
            (Method::Uniq, []) => Value::list(self.uniq(all().collect(), x)?),
            (Method::ToSet, []) => Value::Set(List::new(self.uniq(all().collect(), x)?)),
            (Method::Each | Method::Map | Method::Select | Method::FilterMap, []) => {
                Value::Each(all().collect())
            }
            (Method::Lazy, []) => Value::Each(all().collect()),
            (Method::EachWithIndex, []) => {
                let pair = |(n, value)| Value::array([value, Value::Int(n as i64)]);
                Value::Each(all().enumerate().map(pair).collect())
            }
            (Method::ReverseEach, []) => {
                let mut values: Vec<_> = all().collect();
                values.reverse();
                Value::Each(values.into())
            }
            (Method::EachSlice | Method::EachCons, [Value::Int(_)]) => {
                let Some(groups) = groups(method, all().collect(), &x.args[0]) else {
                    return Ok(None);
                };
                Value::Groups(groups.into())
            }
            (Method::Grep | Method::GrepV, [wanted]) => {
                let mut found = Vec::new();
                for value in all() {
                    if self.case_eq(wanted, &value, at)? == (method == Method::Grep) {
                        found.push(value);
                    }
                }
                Value::list(found)
            }
            (Method::Zip, [Value::Array(other)]) => {
                let with = |(n, value)| Value::array([value, other.get(n).unwrap_or(Value::Nil)]);
                Value::array(all().enumerate().map(with))
            }
            (Method::Tally, []) => {
                let counts = Dict::new(Vec::new());
                for value in all() {
                    let count = match self.at_key(&counts, &value, at)? {
                        Value::Int(count) => count + 1,
                        _ => 1,
                    };
                    self.store(&counts, value, Value::Int(count), at)?;
                }
                Value::Hash(counts)
            }
            (Method::ToH, []) => {
                let hash = Dict::new(Vec::new());
                for value in all() {
                    let (key, value) = self.as_pair(value, at)?;
                    self.store(&hash, key, value, at)?;
                }
                Value::Hash(hash)
            }
            (Method::Sum, []) => {
                let mut sum = 0i64;
                for value in all() {
                    let Value::Int(value) = value else {
                        return Ok(None);
                    };
                    match sum.checked_add(value) {
                        Some(more) => sum = more,
                        None => return Ok(None),
                    }
                }
                Value::Int(sum)
            }
            (Method::Sort | Method::Min | Method::Max, []) => {
                let pairs = all().map(|value| (value.clone(), value)).collect();
                let Some(sorted) = sorted(pairs, false) else {
                    return Ok(None);
                };
                match method {
                    Method::Sort => Value::list(sorted),
                    Method::Min => sorted.into_iter().next().unwrap_or(Value::Nil),
                    _ => sorted.into_iter().next_back().unwrap_or(Value::Nil),
                }
            }
            _ => return Ok(None),
        }))
    }

    fn with_block(
        &self,
        method: Method,
        get: &dyn Fn(usize) -> Option<Value<'r>>,
        given: &'r Given,
        x: &Args<'_, 'r>,
        whole: Value<'r>,
    ) -> Found<'r> {
        let (at, base) = (x.call.at, x.base);
        if method == Method::EachWithObject {
            let [object] = x.args else { return Ok(None) };
            let mut n = 0;
            while let Some(value) = get(n) {
                self.run_given(given, &[value, object.clone()], at, base)?;
                n += 1;
            }
            return Ok(Some(object.clone()));
        }
        if let (Method::Inject | Method::Reduce, [] | [_]) = (method, x.args) {
            let mut all = x.args.iter().cloned().chain((0..).map_while(get));
            let mut sum = all.next().unwrap_or(Value::Nil);
            for value in all {
                sum = self.run_given(given, &[sum, value], at, base)?;
            }
            return Ok(Some(sum));
        }
        if let (Method::EachSlice | Method::EachCons, [size]) = (method, x.args) {
            let Some(groups) = groups(method, (0..).map_while(get).collect(), size) else {
                return Ok(None);
            };
            for group in groups {
                self.run_given(given, &[group], at, base)?;
            }
            return Ok(Some(whole));
        }
        if let (Method::ChunkWhile, []) = (method, x.args) {
            let mut chunks: Vec<Vec<Value<'r>>> = Vec::new();
            for value in (0..).map_while(get) {
                let chunk = chunks.last_mut();
                let last = chunk.as_ref().and_then(|chunk| chunk.last().cloned());
                let goes_on = match last {
                    Some(last) => {
                        let answer = self.run_given(given, &[last, value.clone()], at, base)?;
                        self.truthy(&answer, at)?
                    }
                    None => false,
                };
                match chunk.filter(|_| goes_on) {
                    Some(chunk) => chunk.push(value),
                    None => chunks.push(vec![value]),
                }
            }
            return Ok(Some(Value::Groups(
                chunks.into_iter().map(Value::list).collect(),
            )));
        }
        if let (Method::MapWithIndex, [] | [Value::Int(_)]) = (method, x.args) {
            let first = match x.args {
                [Value::Int(first)] => *first,
                _ => 0,
            };
            let mut mapped = Vec::new();
            for (value, n) in (0..).map_while(get).zip(first..) {
                mapped.push(self.run_given(given, &[value, Value::Int(n)], at, base)?);
            }
            return Ok(Some(Value::list(mapped)));
        }
        if let (Method::Grep, [wanted]) = (method, x.args) {
            let mut found = Vec::new();
            for value in (0..).map_while(get) {
                if self.case_eq(wanted, &value, at)? {
                    found.push(self.run_given(given, &[value], at, base)?);
                }
            }
            return Ok(Some(Value::list(found)));
        }
        if !x.args.is_empty() {
            return Ok(None);
        }
        if let Method::GroupBy | Method::ToH = method {
            let hash = Dict::new(Vec::new());
            for value in (0..).map_while(get) {
                let key = self.run_given(given, std::slice::from_ref(&value), at, base)?;
                if method == Method::ToH {
                    let (key, value) = self.as_pair(key, at)?;
                    self.store(&hash, key, value, at)?;
                } else if let Value::Array(list) = self.at_key(&hash, &key, at)? {
                    self.allow_size(list.len() * 32, at)?;
                    if let List::Own(items) = &list {
                        items.values.borrow_mut().push(value);
                    }
                } else {
                    self.store(&hash, key, Value::array([value]), at)?;
                }
            }
            return Ok(Some(Value::Hash(hash)));
        }
        let yes = |value: &Value<'r>| -> Flow<'r, bool> {
            let answer = self.run_given(given, std::slice::from_ref(value), at, base)?;
            self.truthy(&answer, at)
        };
        let mut kept: Vec<Value<'r>> = Vec::new();
        let mut others: Vec<Value<'r>> = Vec::new();
        let mut sum = Some(0i64);
        let mut n = 0;
        while let Some(value) = get(n) {
            match method {
                Method::Each => {
                    self.run_given(given, &[value], at, base)?;
                }
                Method::EachWithIndex => {
                    self.run_given(given, &[value, Value::Int(n as i64)], at, base)?;
                }
                Method::Map => kept.push(self.run_given(given, &[value], at, base)?),
                Method::FlatMap => match self.run_given(given, &[value], at, base)? {
                    Value::Array(list) => kept.extend(list.to_vec()),
                    Value::Node(node) if node.kind() == crate::tree::Kind::Args => {
                        kept.extend(node.slots().map(Value::from));
                    }
                    value => kept.push(value),
                },
                Method::FilterMap => {
                    let value = self.run_given(given, &[value], at, base)?;
                    if self.truthy(&value, at)? {
                        kept.push(value);
                    }
                }
                Method::Select | Method::Filter | Method::Count | Method::One => {
                    if yes(&value)? {
                        kept.push(value);
                    }
                }
                Method::Reject => {
                    if !yes(&value)? {
                        kept.push(value);
                    }
                }
                Method::Partition => {
                    let side = if yes(&value)? { &mut kept } else { &mut others };
                    side.push(value);
                }
                Method::Find | Method::Detect => {
                    if yes(&value)? {
                        return Ok(Some(value));
                    }
                }
                Method::Index => {
                    if yes(&value)? {
                        return Ok(Some(Value::Int(n as i64)));
                    }
                }
                Method::TakeWhile => {
                    if !yes(&value)? {
                        break;
                    }
                    kept.push(value);
                }
                Method::DropWhile => {
                    if !kept.is_empty() || !yes(&value)? {
                        kept.push(value);
                    }
                }
                Method::Uniq => {
                    let key = self.run_given(given, std::slice::from_ref(&value), at, base)?;
                    if !self.has(&others, &key, x)? {
                        others.push(key);
                        kept.push(value);
                    }
                }
                Method::Sum => match self.run_given(given, &[value], at, base)? {
                    Value::Int(value) => sum = sum.and_then(|sum| sum.checked_add(value)),
                    _ => return Ok(None),
                },
                Method::Any | Method::None => {
                    if yes(&value)? {
                        return Ok(Some(Value::Bool(method == Method::Any)));
                    }
                }
                Method::All => {
                    if !yes(&value)? {
                        return Ok(Some(Value::Bool(false)));
                    }
                }
                Method::SortBy | Method::MinBy | Method::MaxBy => {
                    let key = self.run_given(given, std::slice::from_ref(&value), at, base)?;
                    others.push(key);
                    kept.push(value);
                }
                _ => return Ok(None),
            }
            n += 1;
        }
        Ok(Some(match method {
            Method::Each | Method::EachWithIndex => whole,
            Method::Map
            | Method::FlatMap
            | Method::FilterMap
            | Method::Select
            | Method::Filter
            | Method::Reject
            | Method::DropWhile
            | Method::Uniq
            | Method::TakeWhile => Value::list(kept),
            Method::Sum => match sum {
                Some(sum) => Value::Int(sum),
                None => return Ok(None),
            },
            Method::MinBy | Method::MaxBy => {
                // Of several with the same key, the first.
                let mut best: Option<(Value<'r>, Value<'r>)> = None;
                for (key, value) in others.into_iter().zip(kept) {
                    let wins = match &best {
                        None => true,
                        Some((known, _)) => match compare(&key, known) {
                            Some(order) if method == Method::MinBy => order.is_lt(),
                            Some(order) => order.is_gt(),
                            None => return Ok(None),
                        },
                    };
                    if wins {
                        best = Some((key, value));
                    }
                }
                best.map_or(Value::Nil, |(_, value)| value)
            }
            Method::Partition => Value::array([Value::list(kept), Value::list(others)]),
            Method::Count => Value::Int(kept.len() as i64),
            Method::One => Value::Bool(kept.len() == 1),
            Method::Find | Method::Detect | Method::Index => Value::Nil,
            Method::Any => Value::Bool(false),
            Method::None | Method::All => Value::Bool(true),
            Method::SortBy => match sorted(others.into_iter().zip(kept).collect(), true) {
                Some(values) => Value::list(values),
                None => return Ok(None),
            },
            // The list was empty, so this is a method that nobody looked at.
            _ => return Ok(None),
        }))
    }
}

/// Ruby's `<=>`, where we know it.
fn compare<'r>(a: &Value<'r>, b: &Value<'r>) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Nil, Value::Nil) => Some(std::cmp::Ordering::Equal),
        (Value::Str(a), Value::Str(b)) | (Value::Sym(a), Value::Sym(b)) => Some((**a).cmp(&**b)),
        (Value::Array(a), Value::Array(b)) => {
            let (a, b) = (a.to_vec(), b.to_vec());
            for (a, b) in a.iter().zip(&b) {
                let order = compare(a, b)?;
                if order.is_ne() {
                    return Some(order);
                }
            }
            Some(a.len().cmp(&b.len()))
        }
        _ => None,
    }
}

/// What `each_slice` and `each_cons` go through.
fn groups<'r>(method: Method, values: Vec<Value<'r>>, size: &Value<'r>) -> Option<Vec<Value<'r>>> {
    let Value::Int(size @ 1..=1000) = size else {
        return None;
    };
    let size = *size as usize;
    let group = |group: &[Value<'r>]| Value::array(group.iter().cloned());
    Some(match method {
        Method::EachSlice => values.chunks(size).map(group).collect(),
        _ => values.windows(size).map(group).collect(),
    })
}

/// Sorts by the first of each pair, if they can be compared. Ruby's sort isn't
/// stable, so nobody knows the order of two with the same key.
fn sorted<'r>(mut pairs: Vec<(Value<'r>, Value<'r>)>, has_keys: bool) -> Option<Vec<Value<'r>>> {
    let comparable = |(a, _): &(Value<'r>, Value<'r>)| compare(&pairs[0].0, a).is_some();
    if !pairs.iter().all(comparable) {
        return None;
    }
    pairs.sort_by(|(a, _), (b, _)| compare(a, b).expect("checked"));
    let is_tie = |pair: &[(Value<'r>, Value<'r>)]| {
        compare(&pair[0].0, &pair[1].0).is_some_and(std::cmp::Ordering::is_eq)
    };
    if has_keys && pairs.windows(2).any(is_tie) {
        return None;
    }
    Some(pairs.into_iter().map(|(_, value)| value).collect())
}
