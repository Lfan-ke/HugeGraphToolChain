// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::marker::PhantomData;

use serde::{Deserialize, Serialize};

use crate::GremlinError;
use crate::model::Value;

mod sealed {
    pub trait Sealed {}
}

pub trait State: sealed::Sealed {}
pub use State as TraversalState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Out,
    In,
}

impl Direction {
    fn as_gremlin(self) -> &'static str {
        match self {
            Self::Out => "Direction.OUT",
            Self::In => "Direction.IN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    OnCreate,
    OnMatch,
    OutV,
    InV,
}

impl Merge {
    fn as_gremlin(self) -> &'static str {
        match self {
            Self::OnCreate => "Merge.onCreate",
            Self::OnMatch => "Merge.onMatch",
            Self::OutV => "Merge.outV",
            Self::InV => "Merge.inV",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    None,
    Unproductive,
}

impl Pick {
    fn as_gremlin(self) -> &'static str {
        match self {
            Self::None => "Pick.none",
            Self::Unproductive => "Pick.unproductive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DT {
    Second,
    Minute,
    Hour,
    Day,
}

impl DT {
    fn as_gremlin(self) -> &'static str {
        match self {
            Self::Second => "DT.second",
            Self::Minute => "DT.minute",
            Self::Hour => "DT.hour",
            Self::Day => "DT.day",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Element;
#[derive(Debug, Clone, Copy)]
pub struct Scalar;
#[derive(Debug, Clone, Copy)]
pub struct Path;
#[derive(Debug, Clone, Copy)]
pub struct Map;
#[derive(Debug, Clone, Copy)]
pub struct Any;

impl sealed::Sealed for Element {}
impl sealed::Sealed for Scalar {}
impl sealed::Sealed for Path {}
impl sealed::Sealed for Map {}
impl sealed::Sealed for Any {}

impl State for Element {}
impl State for Scalar {}
impl State for Path {}
impl State for Map {}
impl State for Any {}

#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Str(String),
    Val(Value),
    Pred(Predicate),
    Sub(Vec<Step>),
    Raw(String),
    Map(Vec<(Arg, Arg)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: &'static str,
    pub args: Vec<Arg>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Predicate {
    Exact(Value),
    P(P),
    TextP(TextP),
}

impl From<Value> for Predicate {
    fn from(value: Value) -> Self {
        Self::Exact(value)
    }
}

impl From<&str> for Predicate {
    fn from(value: &str) -> Self {
        Self::Exact(Value::String(value.to_owned()))
    }
}

impl From<String> for Predicate {
    fn from(value: String) -> Self {
        Self::Exact(Value::String(value))
    }
}

impl From<i32> for Predicate {
    fn from(value: i32) -> Self {
        Self::Exact(Value::Int32(value))
    }
}

impl From<i64> for Predicate {
    fn from(value: i64) -> Self {
        Self::Exact(Value::Int64(value))
    }
}

impl From<bool> for Predicate {
    fn from(value: bool) -> Self {
        Self::Exact(Value::Bool(value))
    }
}

impl From<P> for Predicate {
    fn from(value: P) -> Self {
        Self::P(value)
    }
}

impl From<TextP> for Predicate {
    fn from(value: TextP) -> Self {
        Self::TextP(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum P {
    Eq(Value),
    Neq(Value),
    Gt(Value),
    Gte(Value),
    Lt(Value),
    Lte(Value),
    Inside(Value, Value),
    Outside(Value, Value),
    Between(Value, Value),
    Within(Vec<Value>),
    Without(Vec<Value>),
}

impl P {
    pub fn eq(v: impl Into<Value>) -> Self {
        Self::Eq(v.into())
    }
    pub fn neq(v: impl Into<Value>) -> Self {
        Self::Neq(v.into())
    }
    pub fn gt(v: impl Into<Value>) -> Self {
        Self::Gt(v.into())
    }
    pub fn gte(v: impl Into<Value>) -> Self {
        Self::Gte(v.into())
    }
    pub fn lt(v: impl Into<Value>) -> Self {
        Self::Lt(v.into())
    }
    pub fn lte(v: impl Into<Value>) -> Self {
        Self::Lte(v.into())
    }
    pub fn inside(a: impl Into<Value>, b: impl Into<Value>) -> Self {
        Self::Inside(a.into(), b.into())
    }
    pub fn outside(a: impl Into<Value>, b: impl Into<Value>) -> Self {
        Self::Outside(a.into(), b.into())
    }
    pub fn between(a: impl Into<Value>, b: impl Into<Value>) -> Self {
        Self::Between(a.into(), b.into())
    }
    pub fn within(vals: impl IntoIterator<Item = Value>) -> Self {
        Self::Within(vals.into_iter().collect())
    }
    pub fn without(vals: impl IntoIterator<Item = Value>) -> Self {
        Self::Without(vals.into_iter().collect())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextP {
    Containing(String),
    NotContaining(String),
    StartingWith(String),
    EndingWith(String),
    Regex(String),
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::String(s.to_owned())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Self::Int32(n)
    }
}

impl From<i64> for Value {
    fn from(n: i64) -> Self {
        Self::Int64(n)
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Self::Double(n)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bytecode {
    pub step_instructions: Vec<(String, Vec<serde_json::Value>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Traversal<S: State> {
    is_anonymous: bool,
    steps: Vec<Step>,
    _state: PhantomData<S>,
}

pub mod g {
    use super::*;

    #[expect(non_snake_case, reason = "Matches TinkerPop g.V() API")]
    pub fn V(ids: impl IntoIterator<Item = Value>) -> Traversal<Element> {
        Traversal {
            is_anonymous: false,
            steps: vec![Step {
                name: "V",
                args: ids.into_iter().map(Arg::Val).collect(),
            }],
            _state: PhantomData,
        }
    }

    #[expect(non_snake_case, reason = "Matches TinkerPop g.E() API")]
    pub fn E(ids: impl IntoIterator<Item = Value>) -> Traversal<Element> {
        Traversal {
            is_anonymous: false,
            steps: vec![Step {
                name: "E",
                args: ids.into_iter().map(Arg::Val).collect(),
            }],
            _state: PhantomData,
        }
    }

    #[expect(non_snake_case, reason = "Matches TinkerPop g.addV() API")]
    pub fn addV(label: &str) -> Traversal<Element> {
        Traversal {
            is_anonymous: false,
            steps: vec![Step {
                name: "addV",
                args: vec![Arg::Str(label.to_owned())],
            }],
            _state: PhantomData,
        }
    }

    #[expect(non_snake_case, reason = "Matches TinkerPop g.mergeV() API")]
    pub fn mergeV(match_map: BTreeMap<String, Value>) -> MergeVertexBuilder {
        MergeVertexBuilder::new(match_map)
    }

    #[expect(non_snake_case, reason = "Matches TinkerPop g.mergeE() API")]
    pub fn mergeE(match_map: BTreeMap<String, Value>) -> MergeEdgeBuilder {
        MergeEdgeBuilder::new(match_map)
    }

    pub fn datetime(iso8601: &str) -> Traversal<Scalar> {
        Traversal {
            is_anonymous: false,
            steps: vec![Step {
                name: "datetime",
                args: vec![Arg::Val(Value::String(iso8601.to_owned()))],
            }],
            _state: PhantomData,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MergeVertexBuilder {
    match_map: BTreeMap<String, Value>,
    on_create: Option<BTreeMap<String, Value>>,
    on_match: Option<BTreeMap<String, Value>>,
}

impl MergeVertexBuilder {
    pub fn new(match_map: BTreeMap<String, Value>) -> Self {
        Self {
            match_map,
            on_create: None,
            on_match: None,
        }
    }

    pub fn on_create(mut self, props: BTreeMap<String, Value>) -> Self {
        self.on_create = Some(props);
        self
    }

    pub fn on_match(mut self, props: BTreeMap<String, Value>) -> Self {
        self.on_match = Some(props);
        self
    }

    pub fn build(self) -> Result<Traversal<Element>, GremlinError> {
        if let Some(on_create) = &self.on_create {
            check_merge_conflicts(&self.match_map, on_create)?;
        }
        let mut steps = vec![Step {
            name: "mergeV",
            args: vec![map_arg_from_strings(&self.match_map)],
        }];
        if let Some(on_create) = &self.on_create {
            steps.push(Step {
                name: "option",
                args: vec![
                    Arg::Raw(Merge::OnCreate.as_gremlin().to_owned()),
                    map_arg_from_strings(on_create),
                ],
            });
        }
        if let Some(on_match) = &self.on_match {
            steps.push(Step {
                name: "option",
                args: vec![
                    Arg::Raw(Merge::OnMatch.as_gremlin().to_owned()),
                    map_arg_from_strings(on_match),
                ],
            });
        }
        Ok(Traversal {
            is_anonymous: false,
            steps,
            _state: PhantomData,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MergeEdgeBuilder {
    match_map: BTreeMap<String, Value>,
    out_v: Option<Value>,
    in_v: Option<Value>,
    on_create: Option<BTreeMap<String, Value>>,
    on_match: Option<BTreeMap<String, Value>>,
}

impl MergeEdgeBuilder {
    pub fn new(match_map: BTreeMap<String, Value>) -> Self {
        Self {
            match_map,
            out_v: None,
            in_v: None,
            on_create: None,
            on_match: None,
        }
    }

    #[allow(clippy::wrong_self_convention)]
    pub fn from_v(mut self, out_v: impl Into<Value>) -> Self {
        self.out_v = Some(out_v.into());
        self
    }

    #[allow(clippy::wrong_self_convention)]
    pub fn to_v(mut self, in_v: impl Into<Value>) -> Self {
        self.in_v = Some(in_v.into());
        self
    }

    pub fn on_create(mut self, props: BTreeMap<String, Value>) -> Self {
        self.on_create = Some(props);
        self
    }

    pub fn on_match(mut self, props: BTreeMap<String, Value>) -> Self {
        self.on_match = Some(props);
        self
    }

    pub fn build(self) -> Result<Traversal<Element>, GremlinError> {
        let out_v = self.out_v.ok_or_else(|| {
            GremlinError::InvalidTraversal(
                "mergeE requires explicit Direction.OUT vertex via from_v()".to_owned(),
            )
        })?;
        let in_v = self.in_v.ok_or_else(|| {
            GremlinError::InvalidTraversal(
                "mergeE requires explicit Direction.IN vertex via to_v()".to_owned(),
            )
        })?;
        if let Some(on_create) = &self.on_create {
            check_merge_conflicts(&self.match_map, on_create)?;
        }

        let mut entries = vec![
            (
                Arg::Raw(Direction::Out.as_gremlin().to_owned()),
                Arg::Val(out_v),
            ),
            (
                Arg::Raw(Direction::In.as_gremlin().to_owned()),
                Arg::Val(in_v),
            ),
        ];
        for (k, v) in &self.match_map {
            entries.push((Arg::Str(k.clone()), Arg::Val(v.clone())));
        }

        let mut steps = vec![Step {
            name: "mergeE",
            args: vec![Arg::Map(entries)],
        }];
        if let Some(on_create) = &self.on_create {
            steps.push(Step {
                name: "option",
                args: vec![
                    Arg::Raw(Merge::OnCreate.as_gremlin().to_owned()),
                    map_arg_from_strings(on_create),
                ],
            });
        }
        if let Some(on_match) = &self.on_match {
            steps.push(Step {
                name: "option",
                args: vec![
                    Arg::Raw(Merge::OnMatch.as_gremlin().to_owned()),
                    map_arg_from_strings(on_match),
                ],
            });
        }
        Ok(Traversal {
            is_anonymous: false,
            steps,
            _state: PhantomData,
        })
    }
}

fn check_merge_conflicts(
    match_map: &BTreeMap<String, Value>,
    on_create: &BTreeMap<String, Value>,
) -> Result<(), GremlinError> {
    for (k, v) in on_create {
        if let Some(existing) = match_map.get(k)
            && existing != v
        {
            return Err(GremlinError::InvalidTraversal(format!(
                "merge onCreate conflicts with match key '{k}'"
            )));
        }
    }
    Ok(())
}

fn map_arg_from_strings(map: &BTreeMap<String, Value>) -> Arg {
    Arg::Map(
        map.iter()
            .map(|(k, v)| (Arg::Str(k.clone()), Arg::Val(v.clone())))
            .collect(),
    )
}

pub mod anon {
    use super::*;

    pub fn out(labels: &[&str]) -> Traversal<Element> {
        Traversal {
            is_anonymous: true,
            steps: vec![Step {
                name: "out",
                args: labels.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
            }],
            _state: PhantomData,
        }
    }

    pub fn has(key: &str, pred: impl Into<Predicate>) -> Traversal<Element> {
        Traversal {
            is_anonymous: true,
            steps: vec![Step {
                name: "has",
                args: vec![Arg::Str(key.to_owned()), Arg::Pred(pred.into())],
            }],
            _state: PhantomData,
        }
    }

    pub fn values(keys: &[&str]) -> Traversal<Scalar> {
        Traversal {
            is_anonymous: true,
            steps: vec![Step {
                name: "values",
                args: keys.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
            }],
            _state: PhantomData,
        }
    }

    pub fn datetime(iso8601: &str) -> Traversal<Scalar> {
        Traversal {
            is_anonymous: true,
            steps: vec![Step {
                name: "datetime",
                args: vec![Arg::Val(Value::String(iso8601.to_owned()))],
            }],
            _state: PhantomData,
        }
    }
}

impl<S: State> Traversal<S> {
    fn push<T: State>(mut self, name: &'static str, args: Vec<Arg>) -> Traversal<T> {
        self.steps.push(Step { name, args });
        Traversal {
            is_anonymous: self.is_anonymous,
            steps: self.steps,
            _state: PhantomData,
        }
    }

    pub fn into_any(self) -> Traversal<Any> {
        Traversal {
            is_anonymous: self.is_anonymous,
            steps: self.steps,
            _state: PhantomData,
        }
    }

    pub fn limit(self, n: i64) -> Traversal<S> {
        self.push("limit", vec![Arg::Val(Value::Int64(n))])
    }

    pub fn range(self, low: i64, high: i64) -> Traversal<S> {
        self.push(
            "range",
            vec![Arg::Val(Value::Int64(low)), Arg::Val(Value::Int64(high))],
        )
    }

    pub fn dedup(self) -> Traversal<S> {
        self.push("dedup", Vec::new())
    }

    pub fn count(self) -> Traversal<Scalar> {
        self.push("count", Vec::new())
    }

    /// TinkerPop 3.8 terminal discard step (`discard()`).
    pub fn discard(self) -> Traversal<Any> {
        self.push("discard", Vec::new())
    }

    pub fn fold(self) -> Traversal<Scalar> {
        self.push("fold", Vec::new())
    }

    pub fn aggregate(self, side_effect_key: &str) -> Traversal<S> {
        self.push("aggregate", vec![Arg::Str(side_effect_key.to_owned())])
    }

    pub fn local<T: State>(self, sub: Traversal<T>) -> Traversal<T> {
        self.push("local", vec![Arg::Sub(sub.steps)])
    }

    /// TinkerPop 3.8 `none(P)` list-filtering step (parameterless `none()` was removed in 3.8).
    pub fn none(self, pred: impl Into<Predicate>) -> Traversal<S> {
        self.push("none", vec![Arg::Pred(pred.into())])
    }

    pub fn choose<T: State>(self, condition: Traversal<T>) -> Traversal<Any> {
        self.push("choose", vec![Arg::Sub(condition.steps)])
    }

    pub fn option<T: State>(self, pick: Pick, branch: Traversal<T>) -> Traversal<Any> {
        self.push(
            "option",
            vec![
                Arg::Raw(pick.as_gremlin().to_owned()),
                Arg::Sub(branch.steps),
            ],
        )
    }

    pub fn option_value<T: State>(
        self,
        key: impl Into<Value>,
        branch: Traversal<T>,
    ) -> Traversal<Any> {
        self.push("option", vec![Arg::Val(key.into()), Arg::Sub(branch.steps)])
    }

    pub fn option_merge(self, merge: Merge, props: BTreeMap<String, Value>) -> Traversal<Element> {
        self.push(
            "option",
            vec![
                Arg::Raw(merge.as_gremlin().to_owned()),
                map_arg_from_strings(&props),
            ],
        )
    }

    pub fn date_add(self, unit: DT, amount: i64) -> Traversal<Scalar> {
        self.push(
            "dateAdd",
            vec![
                Arg::Raw(unit.as_gremlin().to_owned()),
                Arg::Val(Value::Int64(amount)),
            ],
        )
    }

    pub fn date_diff<T: State>(self, other: Traversal<T>) -> Traversal<Scalar> {
        self.push("dateDiff", vec![Arg::Sub(other.steps)])
    }

    pub fn split(self, separator: &str) -> Traversal<Scalar> {
        self.push("split", vec![Arg::Val(Value::String(separator.to_owned()))])
    }

    #[allow(clippy::wrong_self_convention)]
    pub fn as_string(self) -> Traversal<Scalar> {
        self.push("asString", Vec::new())
    }

    pub fn by(self, key: &str) -> Result<Traversal<S>, GremlinError> {
        if key.trim().is_empty() {
            return Err(GremlinError::InvalidTraversal(
                "by() property key must not be empty".to_owned(),
            ));
        }
        Ok(self.push("by", vec![Arg::Str(key.to_owned())]))
    }

    pub fn by_traversal<T: State>(self, sub: Traversal<T>) -> Traversal<S> {
        self.push("by", vec![Arg::Sub(sub.steps)])
    }

    pub fn path(self) -> Traversal<Path> {
        self.push("path", Vec::new())
    }

    pub fn to_script_with_bindings(&self) -> (String, BTreeMap<String, Value>) {
        let mut out = if self.is_anonymous {
            String::from("__")
        } else {
            String::from("g")
        };
        let mut bindings = BTreeMap::new();
        for step in &self.steps {
            let _ = write!(out, ".{}(", step.name);
            for (idx, arg) in step.args.iter().enumerate() {
                if idx > 0 {
                    out.push_str(", ");
                }
                write_arg(&mut out, arg, &mut bindings);
            }
            out.push(')');
        }
        (out, bindings)
    }

    pub fn to_bytecode(&self) -> Bytecode {
        let step_instructions = self
            .steps
            .iter()
            .map(|step| {
                let args = step
                    .args
                    .iter()
                    .map(arg_to_json)
                    .collect::<Vec<serde_json::Value>>();
                (step.name.to_owned(), args)
            })
            .collect();
        Bytecode { step_instructions }
    }
}

impl Traversal<Element> {
    pub fn has_label(self, labels: &[&str]) -> Traversal<Element> {
        self.push(
            "hasLabel",
            labels.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn has(self, key: &str, pred: impl Into<Predicate>) -> Traversal<Element> {
        self.push(
            "has",
            vec![Arg::Str(key.to_owned()), Arg::Pred(pred.into())],
        )
    }

    pub fn out(self, labels: &[&str]) -> Traversal<Element> {
        self.push(
            "out",
            labels.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn in_(self, labels: &[&str]) -> Traversal<Element> {
        self.push(
            "in",
            labels.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn both(self, labels: &[&str]) -> Traversal<Element> {
        self.push(
            "both",
            labels.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn out_e(self, labels: &[&str]) -> Traversal<Element> {
        self.push(
            "outE",
            labels.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn in_v(self) -> Traversal<Element> {
        self.push("inV", Vec::new())
    }

    pub fn out_v(self) -> Traversal<Element> {
        self.push("outV", Vec::new())
    }

    pub fn property(self, key: &str, value: impl Into<Value>) -> Traversal<Element> {
        self.push(
            "property",
            vec![Arg::Str(key.to_owned()), Arg::Val(value.into())],
        )
    }

    pub fn values(self, keys: &[&str]) -> Traversal<Scalar> {
        self.push(
            "values",
            keys.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn value_map(self, keys: &[&str]) -> Traversal<Map> {
        self.push(
            "valueMap",
            keys.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }

    pub fn element_map(self, keys: &[&str]) -> Traversal<Map> {
        self.push(
            "elementMap",
            keys.iter().map(|s| Arg::Str((*s).to_owned())).collect(),
        )
    }
}

fn bind_val(out: &mut String, val: &Value, bindings: &mut BTreeMap<String, Value>) {
    let key = format!("_p{}", bindings.len());
    bindings.insert(key.clone(), val.clone());
    out.push_str(&key);
}

fn write_arg(out: &mut String, arg: &Arg, bindings: &mut BTreeMap<String, Value>) {
    match arg {
        Arg::Str(s) => {
            let escaped = s.replace('\\', "\\\\").replace('\'', "\\'");
            let _ = write!(out, "'{escaped}'");
        }
        Arg::Val(v) => bind_val(out, v, bindings),
        Arg::Pred(pred) => match pred {
            Predicate::Exact(v) => bind_val(out, v, bindings),
            Predicate::P(p) => write_p(out, p, bindings),
            Predicate::TextP(tp) => write_text_p(out, tp, bindings),
        },
        Arg::Sub(steps) => {
            out.push_str("__");
            for step in steps {
                let _ = write!(out, ".{}(", step.name);
                for (idx, a) in step.args.iter().enumerate() {
                    if idx > 0 {
                        out.push_str(", ");
                    }
                    write_arg(out, a, bindings);
                }
                out.push(')');
            }
        }
        Arg::Raw(raw) => out.push_str(raw),
        Arg::Map(entries) => {
            out.push('[');
            for (idx, (k, v)) in entries.iter().enumerate() {
                if idx > 0 {
                    out.push_str(", ");
                }
                match k {
                    Arg::Raw(raw) => {
                        let _ = write!(out, "({raw})");
                    }
                    other => write_arg(out, other, bindings),
                }
                out.push_str(": ");
                write_arg(out, v, bindings);
            }
            out.push(']');
        }
    }
}

fn write_p(out: &mut String, p: &P, bindings: &mut BTreeMap<String, Value>) {
    match p {
        P::Eq(v) => {
            out.push_str("P.eq(");
            bind_val(out, v, bindings);
            out.push(')');
        }
        P::Neq(v) => {
            out.push_str("P.neq(");
            bind_val(out, v, bindings);
            out.push(')');
        }
        P::Gt(v) => {
            out.push_str("P.gt(");
            bind_val(out, v, bindings);
            out.push(')');
        }
        P::Gte(v) => {
            out.push_str("P.gte(");
            bind_val(out, v, bindings);
            out.push(')');
        }
        P::Lt(v) => {
            out.push_str("P.lt(");
            bind_val(out, v, bindings);
            out.push(')');
        }
        P::Lte(v) => {
            out.push_str("P.lte(");
            bind_val(out, v, bindings);
            out.push(')');
        }
        P::Inside(a, b) => {
            out.push_str("P.inside(");
            bind_val(out, a, bindings);
            out.push_str(", ");
            bind_val(out, b, bindings);
            out.push(')');
        }
        P::Outside(a, b) => {
            out.push_str("P.outside(");
            bind_val(out, a, bindings);
            out.push_str(", ");
            bind_val(out, b, bindings);
            out.push(')');
        }
        P::Between(a, b) => {
            out.push_str("P.between(");
            bind_val(out, a, bindings);
            out.push_str(", ");
            bind_val(out, b, bindings);
            out.push(')');
        }
        P::Within(vals) => {
            out.push_str("P.within([");
            for (i, v) in vals.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                bind_val(out, v, bindings);
            }
            out.push_str("])");
        }
        P::Without(vals) => {
            out.push_str("P.without([");
            for (i, v) in vals.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                bind_val(out, v, bindings);
            }
            out.push_str("])");
        }
    }
}

fn write_text_p(out: &mut String, tp: &TextP, bindings: &mut BTreeMap<String, Value>) {
    let (op, s) = match tp {
        TextP::Containing(s) => ("containing", s),
        TextP::NotContaining(s) => ("notContaining", s),
        TextP::StartingWith(s) => ("startingWith", s),
        TextP::EndingWith(s) => ("endingWith", s),
        TextP::Regex(s) => ("regex", s),
    };
    let _ = write!(out, "TextP.{op}(");
    bind_val(out, &Value::String(s.clone()), bindings);
    out.push(')');
}

fn arg_to_json(arg: &Arg) -> serde_json::Value {
    match arg {
        Arg::Str(s) => serde_json::Value::String(s.clone()),
        Arg::Val(v) => crate::graphson::encode_value(v, crate::GraphSonFormat::V3),
        Arg::Pred(p) => match p {
            Predicate::Exact(v) => crate::graphson::encode_value(v, crate::GraphSonFormat::V3),
            Predicate::P(p) => serde_json::json!({ "predicate": format!("{p:?}") }),
            Predicate::TextP(tp) => serde_json::json!({ "textPredicate": format!("{tp:?}") }),
        },
        Arg::Sub(steps) => serde_json::json!(
            steps
                .iter()
                .map(|s| (s.name, s.args.iter().map(arg_to_json).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        ),
        Arg::Raw(raw) => serde_json::Value::String(raw.clone()),
        Arg::Map(entries) => serde_json::Value::Array(
            entries
                .iter()
                .map(|(k, v)| serde_json::json!([arg_to_json(k), arg_to_json(v)]))
                .collect(),
        ),
    }
}
