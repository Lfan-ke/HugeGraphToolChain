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

use crate::model::Value;

mod sealed {
    pub trait Sealed {}
}

pub trait State: sealed::Sealed {}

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
    }
}
